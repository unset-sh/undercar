//! Records of the need behind the work. `scope` in a header says whether a text is for an
//! organization, a repository or a branch. A branch has at most one record: a task whose scope
//! names it, for whoever goes on with the work.
use crate::{
    branch,
    codes::{Code, Config},
    guides::below_title,
    header::Header,
    links::Source,
    others::{Left, Others, plain},
    plan,
    snapshot::{self, Snapshot},
};
use std::{
    collections::BTreeSet,
    fmt::Write,
    fs,
    path::Path,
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
        let (place, address) = (self.place.to_lowercase(), address.to_lowercase());
        // An address always begins with its host, also one without a dot, such as a name from the
        // SSH settings. That name is no organization.
        let (host, path) = address.split_once('/').unwrap_or_default();
        let named = place.split('/').next();
        let named = named.is_some_and(|h| h.contains(['.', ':']));
        let name = match host {
            _ if named => &*address,
            // Azure puts its version before the owner.
            "ssh.dev.azure.com" => path.strip_prefix("v3/").unwrap_or(path),
            _ => path,
        };
        let rest = name.strip_prefix(&*place);
        self.branch.is_none() && rest.is_some_and(|r| r.is_empty() || r.starts_with('/'))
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

/// The main branch, as far as this copy tells.
pub(crate) fn main_branch(root: &Path) -> Option<String> {
    if let Some(others) = Others::new(root) {
        return Some(others.main_name().to_owned());
    }
    let repo = snapshot::open(root).ok()?;
    let find = |name: &str| repo.try_find_reference(name).ok().flatten();
    const CLONED: &str = "refs/remotes/origin/";
    let head = find(&format!("{CLONED}HEAD"))
        .and_then(|r| Some(r.target().try_name()?.as_bstr().to_string()));
    if let Some(name) = head.as_deref().and_then(|h| h.strip_prefix(CLONED)) {
        return Some(name.to_owned());
    }
    let there = |name: &&&str| {
        ["refs/heads/", CLONED]
            .iter()
            .any(|p| find(&format!("{p}{name}")).is_some())
    };
    ["main", "master"].iter().find(there).map(|n| (*n).into())
}

/// The branch that is checked out.
pub(crate) fn branch(files: &Snapshot) -> Option<String> {
    let head = files.repository().head_name().ok()??;
    Some(head.shorten().to_string())
}

/// The records of branches, with their paths and headers.
fn records(files: &Snapshot) -> impl Iterator<Item = (&str, &str, Header)> {
    files.texts().filter_map(|(path, text)| {
        Code::of_file(path).filter(|c| c.kind == KIND)?;
        let (h, _) = Header::parse(text).ok()?;
        (!h.is_archived() && h.scope.is_some()).then_some((path, text, h))
    })
}

struct Record<'a> {
    path: &'a str,
    code: String,
    text: String,
}

/// The record of a branch of this repository. The newest counts, if two agents made one at the
/// same time.
fn record<'a>(files: &'a Snapshot, branch: &str) -> Option<Record<'a>> {
    let mine = records(files).filter(|(_, _, h)| names(h, &files.name, branch));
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
    Some(Record {
        path,
        code: h.code,
        text: out,
    })
}

/// Whether a header is that of the record of this branch.
pub(crate) fn names(h: &Header, repository: &str, branch: &str) -> bool {
    !h.is_archived() && is_about(h, repository, branch)
}

fn is_about(h: &Header, repository: &str, branch: &str) -> bool {
    let scope = h.scope.as_deref().and_then(|s| Scope::parse(s).ok());
    scope.is_some_and(|s| s.branch == Some(branch) && s.repository(repository) == Some(true))
}

/// The path of the record of the branch that is checked out. Reads only the files of branch
/// records, because the hook asks this at every call.
pub(crate) fn waiting(root: &Path) -> Option<String> {
    let config = Config::parse(&fs::read_to_string(root.join(".undercar.toml")).ok()?).ok()?;
    if !config.task || !config.file_open {
        return None;
    }
    let mut found = Vec::new();
    let folders = config.components.keys().filter_map(|c| config.folder(c));
    for folder in folders.collect::<BTreeSet<_>>() {
        for file in fs::read_dir(root.join(&folder)).into_iter().flatten() {
            let path = format!("{folder}/{}", file.ok()?.file_name().to_string_lossy());
            if Code::of_file(&path).is_some_and(|c| c.kind == KIND) {
                let text = fs::read_to_string(root.join(&path)).unwrap_or_default();
                let header = Header::parse(&text).ok().map(|(h, _)| h);
                found.extend(header.filter(|h| h.scope.is_some()).map(|h| (h, path)));
            }
        }
    }
    if found.is_empty() {
        return None;
    }
    let head = snapshot::open(root).ok()?.head_name().ok()??;
    let branch = head.shorten().to_string();
    let mine = found
        .into_iter()
        .filter(|(h, _)| names(h, &config.name, &branch));
    mine.max_by_key(|(h, _)| h.id).map(|(_, path)| path)
}

/// The need behind the branch that is checked out, with the path of its record.
pub(crate) fn here(files: &Snapshot) -> Option<(&str, String)> {
    let found = record(files, &branch(files)?)?;
    Some((found.path, found.text))
}

/// The need behind the branch that is checked out, for an agent that goes on with it, and the path
/// of its record.
pub(crate) fn told(files: &Snapshot) -> Option<(String, String)> {
    // Without Undercar, a repository has nowhere to keep a record.
    files.config.as_ref()?;
    let Record { path, code, text } = record(files, &branch(files)?)?;
    let proof = match files.text(path).is_some_and(plan::listed) {
        true => "",
        false => " --proof \"WHAT SHOWS IT\"",
    };
    let out = format!(
        "The need behind this branch ({path}):\n{text}\nIf the person changes the direction, correct it there and add what changed and why. Before the merge, take the need over into the pull request, then run undercar task done {code}{proof}.\n"
    );
    Some((out, path.to_owned()))
}

/// How to write the record that this branch lacks, and the name of the branch. `late` if this agent
/// has worked on it for long already. Otherwise only commits show that somebody did.
pub(crate) fn missing(files: &Snapshot, late: bool) -> Option<(String, String)> {
    files.config.as_ref()?;
    let branch = branch(files)?;
    // Without a name for the repository, no scope can name its branch.
    if !plain(&branch) || Scope::parse(&files.name).is_err() {
        return None;
    }
    // One that was put away before the merge is no reason to ask again.
    let mut all = files
        .texts()
        .filter(|(path, _)| Code::of_file(path).is_some_and(|c| c.kind == KIND));
    if all.any(|(_, t)| Header::parse(t).is_ok_and(|(h, _)| is_about(&h, &files.name, &branch))) {
        return None;
    }
    // Where nothing tells the main branch, this can be it.
    let main = main_branch(files.root())?;
    if [&main, "main", "master"].contains(&branch.as_str()) {
        return None;
    }
    let begun = || Others::new(files.root()).is_some_and(|o| !o.has("HEAD"));
    if !(late || begun()) {
        return None;
    }
    let out = "This branch has no record of the need behind it. If the work goes on after this session, write one for the next agent: `undercar new 00-00-00 task \"Why ...?\" --branch`. Write in general words, because others can read it.\n";
    Some((out.to_owned(), branch))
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
    let config = files.config.as_ref();
    let taken = config.map(|c| branch::taken(files.root(), c));
    let taken = taken.unwrap_or_default();
    let found = found.filter_map(|(path, _, h)| {
        let scope = Scope::parse(h.scope.as_deref()?).ok()?;
        let what = match others.state(scope.branch?, taken.get(&h.code).map(|t| t.0))? {
            // Whoever wrote it may not have pushed the branch yet.
            Left::Gone if young(&h) => return None,
            Left::Gone => "is not here",
            Left::Merged => "is merged",
        };
        Some(format!(
            "{path}: its branch {} {what}. If the work is over, keep a reason that lasts in a decision, then run undercar task done {}. If it was given up, run undercar archive {1}",
            scope.branch?, h.code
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
        for (scope, address, want) in [
            ("acme", "github-work/acme/shop", true),
            ("Acme/shop", "localhost:3000/acme/shop", true),
            ("example.com/scm/acme", "example.com/scm/acme/shop", true),
            ("acme", "github.com/scm/acme", false),
            ("acme", "github.com/v3/acme", false),
            ("acme", "acme/other/shop", false),
            ("acme", "ssh.dev.azure.com/v3/acme/app/shop", true),
            (
                "example.com/gitlab/acme",
                "example.com/gitlab/acme/shop",
                true,
            ),
            ("gitlab.com/acme", "github.com/acme/shop", false),
            ("acme", "github.com/other/acme", false),
            ("acm", "gitea/acme/shop", false),
        ] {
            assert_eq!(
                Scope::parse(scope).unwrap().holds(address),
                want,
                "{scope} {address}"
            );
        }
        for wrong in ["", "acme/", "/shop", "a b", "acme/shop@", "https://a.b/c"] {
            assert!(Scope::parse(wrong).is_err(), "{wrong}");
        }
    }
}
