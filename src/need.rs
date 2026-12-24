//! Records of the need behind the work. `scope` in a header says whether a text is for an
//! organization, a repository or a branch. A branch has at most one record: a task whose scope
//! names it, for whoever goes on with the work.
use crate::{
    codes::Code,
    guides::below_title,
    header::Header,
    links::Source,
    others::{Left, Others, plain},
    snapshot::Snapshot,
};
use std::{
    fmt::Write,
    time::{SystemTime, UNIX_EPOCH},
};

/// What `undercar new --branch` fills in.
pub(crate) const TEMPLATE: &str = include_str!("templates/need.txt");
/// The type of a branch record, a task.
pub(crate) const KIND: &str = "120";
/// What an agent gets of a record without asking.
const MAX: usize = 1_000;

/// `acme` is an organization, `acme/shop` a repository and `acme/shop@fix/login` a branch of it.
/// A host can stand before them. Whether a place is an organization or a repository shows only
/// beside a repository, because some hosts have groups inside groups.
pub(crate) struct Scope<'a> {
    place: &'a str,
    pub branch: Option<&'a str>,
}

/// The place without its host, which has a dot.
fn bare(place: &str) -> &str {
    match place.split_once('/') {
        Some((host, path)) if host.contains('.') => path,
        _ => place,
    }
}

impl<'a> Scope<'a> {
    pub fn parse(text: &'a str) -> Result<Self, String> {
        let (place, branch) = match text.split_once('@') {
            Some((place, branch)) => (place, Some(branch)),
            None => (text, None),
        };
        let word = |w: &str| !w.is_empty() && !w.contains(|c: char| c.is_whitespace() || c == ':');
        if !place.split('/').all(word) || !branch.is_none_or(word) {
            return Err(format!(
                "scope {text:?} must look like OWNER, OWNER/NAME or OWNER/NAME@BRANCH"
            ));
        }
        Ok(Self { place, branch })
    }

    /// Whether it means the repository with this name or address. `None` if it means an
    /// organization that the repository belongs to.
    fn repository(&self, name: &str) -> Option<bool> {
        let (place, name) = (self.place.to_lowercase(), name.to_lowercase());
        // One of the two can leave out the host, but two hosts are two places.
        let pairs = [
            (&*place, &*name),
            (&*place, bare(&name)),
            (bare(&place), &*name),
        ];
        if pairs.iter().any(|(place, name)| place == name) {
            return Some(true);
        }
        let inside = |(place, name): &(&str, &str)| {
            let rest = name.strip_prefix(place);
            rest.is_some_and(|r| r.starts_with('/'))
        };
        (!pairs.iter().any(inside)).then_some(false)
    }

    /// Whether a text with this scope counts in the repository with this address, as in
    /// `github.com/acme/shop`.
    pub fn holds(&self, address: &str) -> bool {
        self.branch.is_none() && self.repository(address) != Some(false)
    }
}

/// What is wrong with the scope of a shared file in this repository. An organization is told apart
/// because its record is private, and this repository can be public.
pub(crate) fn misplaced(scope: &str, repository: &str) -> Option<String> {
    let place = match Scope::parse(scope) {
        Ok(place) => place,
        Err(why) => return Some(why),
    };
    match place.repository(repository) {
        Some(true) => None,
        Some(false) => Some(format!(
            "scope {scope:?} is another repository than {repository}"
        )),
        None => Some(format!(
            "scope {scope:?} is a whole organization, and others may read this repository. Keep it as a guide of your own, see undercar guide"
        )),
    }
}

/// The branch that is checked out, unless it is the main one.
fn branch(files: &Snapshot) -> Option<String> {
    let head = files.repository().head_name().ok()??;
    let name = head.shorten().to_string();
    let main = Others::new(files.root()).map(|o| o.main_name().to_owned());
    let main = main.iter().map(String::as_str).chain(["main", "master"]);
    (!main.into_iter().any(|m| m == name)).then_some(name)
}

/// The records of branches, with their paths and headers.
fn records(files: &Snapshot) -> impl Iterator<Item = (&str, &str, Header)> {
    files.texts().filter_map(|(path, text)| {
        Code::of_file(path).filter(|c| c.kind == KIND)?;
        let (h, _) = Header::parse(text).ok()?;
        (!h.is_archived() && h.scope.is_some()).then_some((path, text, h))
    })
}

/// The record of a branch of this repository: its path and what it says. The newest counts, if
/// two agents made one at the same time.
fn record<'a>(files: &'a Snapshot, branch: &str) -> Option<(&'a str, String)> {
    let mine = records(files).filter(|(_, _, h)| {
        let scope = h.scope.as_deref().and_then(|s| Scope::parse(s).ok());
        scope.is_some_and(|s| s.branch == Some(branch) && s.repository(&files.name) == Some(true))
    });
    let (path, text, h) = mine.max_by_key(|(_, _, h)| h.id)?;
    let (_, yaml) = Header::parse(text).ok()?;
    let body = below_title(text[yaml..].trim_start_matches("---"));
    let body = body.split("\n## ").next().unwrap_or_default().trim();
    let mut out = String::new();
    if h.status == "proposed" {
        out += "(Suggested, not confirmed by a person.)\n";
    }
    let end = body.floor_char_boundary(MAX);
    out += &body[..end];
    if end < body.len() {
        let _ = write!(out, "\n[The rest: undercar read {}]", h.code);
    }
    Some((path, out))
}

/// The need behind the branch that is checked out, with the path of its record.
pub(crate) fn here(files: &Snapshot) -> Option<(&str, String)> {
    record(files, &branch(files)?)
}

/// What an agent hears that goes on with the work of a branch: the record, or how to write one.
/// `late` if this agent has worked on it for long already. Otherwise only commits show that
/// somebody did.
pub(crate) fn told(files: &Snapshot, late: bool) -> Option<(String, Option<String>)> {
    // Without Undercar, a repository has nowhere to keep a record.
    files.config.as_ref()?;
    let branch = branch(files)?;
    if let Some((path, text)) = record(files, &branch) {
        let out = format!(
            "The need behind this branch ({path}):\n{text}\nIf the person changes the direction, correct it there and add what changed and why. Before the merge, take the need over into the pull request, and delete the file.\n"
        );
        return Some((out, Some(path.to_owned())));
    }
    let begun = || {
        let others = Others::new(files.root());
        others.is_some_and(|o| !o.has("HEAD"))
    };
    // Without a name for the repository, no scope can name its branch.
    if !(late || begun()) || !plain(&branch) || Scope::parse(&files.name).is_err() {
        return None;
    }
    let out = "This branch has no record of the need behind it. If the work goes on after this session, write one for the next agent: `undercar new 00-00-00 task \"Why ...?\" --branch`. Write in general words, because others can read it.\n";
    Some((out.to_owned(), None))
}

/// Whether a note was made today. Its id holds the time.
fn young(h: &Header) -> bool {
    let now = SystemTime::now().duration_since(UNIX_EPOCH);
    let made = h.id.get_timestamp().map_or(0, |t| t.to_unix().0);
    now.is_ok_and(|n| n.as_secs().saturating_sub(made) < 24 * 60 * 60)
}

/// Records whose branch is gone or merged, with what to do about them.
pub(crate) fn left(files: &Snapshot) -> Vec<String> {
    let mut found = records(files).peekable();
    if found.peek().is_none() {
        return Vec::new();
    }
    // Where not all branches were fetched, one that is missing says nothing.
    let Some(others) = Others::new(files.root()) else {
        return Vec::new();
    };
    let found = found.filter_map(|(path, _, h)| {
        let scope = Scope::parse(h.scope.as_deref()?).ok()?;
        let what = match others.state(scope.branch?)? {
            // Whoever wrote it may not have pushed the branch yet.
            Left::Gone if young(&h) => return None,
            Left::Gone => "is not known here any more",
            Left::Merged => "is merged",
        };
        Some(format!(
            "{path}: its branch {} {what}. If the work is over, keep a reason that lasts in a decision, and delete this file",
            scope.branch?
        ))
    });
    found.collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scope_tells_an_organization_from_a_repository_and_a_host() {
        for (scope, name, want) in [
            ("acme", "github.com/acme/shop", None),
            ("Acme", "acme/shop", None),
            ("acme", "acme/acme", None),
            ("github.com/acme", "github.com/acme/shop", None),
            ("acme/group", "gitlab.com/acme/group/shop", None),
            ("acme/shop", "github.com/acme/shop", Some(true)),
            ("github.com/acme/shop", "acme/shop", Some(true)),
            ("gitlab.com/acme/shop", "github.com/acme/shop", Some(false)),
            ("gitlab.com/acme", "github.com/acme/shop", Some(false)),
            ("shop", "acme/shop", Some(false)),
            ("acme", "github.com/evil/acme/shop", Some(false)),
            ("acm", "github.com/acme/shop", Some(false)),
            ("acme/sho", "acme/shop", Some(false)),
        ] {
            let found = Scope::parse(scope).unwrap().repository(name);
            assert_eq!(found, want, "{scope} {name}");
        }
        let branch = Scope::parse("acme/shop@fix/a@b").unwrap();
        assert_eq!(branch.branch, Some("fix/a@b"));
        // The text of a branch is a note, which a guide can't stand for.
        assert!(!branch.holds("github.com/acme/shop"));
        for wrong in ["", "acme/", "/shop", "a b", "acme/shop@", "https://a.b/c"] {
            assert!(Scope::parse(wrong).is_err(), "{wrong}");
        }
    }
}
