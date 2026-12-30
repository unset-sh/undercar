//! Notes about code that is not merged yet. Each one waits as a file of its own in `waiting/` of
//! the notes folder, so it is saved, sent and joined like any other file there. The note itself
//! stays as it is for everyone, until the main branch has the code.
use super::*;
use crate::{
    checkout::rename,
    others::{self, Others},
    snapshot,
};

/// Where notes wait, one folder for each branch of the code.
const PLACE: &str = "waiting/";
/// Before the name of the note, because a file that starts with a code is a note.
const NEXT: &str = "next-";
/// The line in the message of a commit that shares a text.
const WAITED: &str = "Waited for the code of ";
/// What stands in place of a base for a note that nobody has yet.
const NEW: &str = "new";

/// The text of a note for the time after a merge.
#[derive(Clone, Debug)]
pub struct Later {
    /// The file that holds it.
    pub place: String,
    pub branch: String,
    /// The newest commit of the branch when it was written.
    code: String,
    /// The note that it is for. Somebody can have moved it since.
    pub(super) note: String,
    /// The text of the note that it was written from, or `new`.
    base: String,
    text: String,
    /// When it began to wait. It tells a correction from another text for the same note.
    since: String,
    /// Whether it waits for the branch that is checked out.
    pub own: bool,
}

/// The code of a note, also of one whose text waits.
pub fn code_of(path: &str) -> Option<Code> {
    let name = name(path);
    Code::of_file(name.strip_prefix(NEXT).unwrap_or(name))
}

/// What is wrong with a file that should hold a text that waits.
pub(super) fn broken(path: &str, text: &str) -> Option<&'static str> {
    if !path.starts_with(PLACE) {
        return None;
    }
    match Later::parse(path, text) {
        None => Some(
            "the first lines have to be Waits for:, Code:, Note:, Base: and Since:, then an empty line and the note",
        ),
        Some(later) if later.about().is_none() => Some("the header of its note cannot be read"),
        Some(_) => None,
    }
}

impl Later {
    fn parse(place: &str, raw: &str) -> Option<Self> {
        let raw = raw.replace("\r\n", "\n");
        let (head, text) = raw.split_once("\n\n")?;
        let field = |key: &str| {
            let value = head.lines().find_map(|l| l.strip_prefix(key))?.trim();
            (!value.is_empty()).then(|| value.to_owned())
        };
        Some(Self {
            place: place.to_owned(),
            branch: field("Waits for:")?,
            code: field("Code:")?,
            note: field("Note:")?,
            base: field("Base:")?,
            text: text.to_owned(),
            since: field("Since:")?,
            own: false,
        })
    }

    fn write(&self) -> String {
        format!(
            "Waits for: {}\nCode: {}\nNote: {}\nBase: {}\nSince: {}\n\n{}",
            self.branch, self.code, self.note, self.base, self.since, self.text
        )
    }

    /// Which note it is for.
    pub fn about(&self) -> Option<uuid::Uuid> {
        Header::parse(&self.text).ok().map(|(h, _)| h.id)
    }

    pub fn code(&self) -> String {
        label(&self.note)
    }

    /// Whether nobody has the note yet.
    pub fn is_new(&self) -> bool {
        self.base == NEW
    }

    pub fn is_about(&self, path: &str) -> bool {
        let header = Header::parse(&self.text);
        header.is_ok_and(|(h, _)| h.files.iter().any(|f| f == path))
    }
}

/// Takes what waits out of the files of a checkout, because it is not true there yet. Returns also
/// how many files cannot be read.
pub fn take(
    files: &mut BTreeMap<String, snapshot::File>,
    notes: &str,
    branch: impl FnOnce() -> Option<String>,
) -> (Vec<Later>, usize) {
    let inside = format!("{notes}/{PLACE}");
    let (mut all, mut bad) = (Vec::new(), 0);
    files.retain(|path, file| {
        let waits = path.starts_with(&inside);
        if waits {
            let text = file.text.as_deref().unwrap_or_default();
            match Later::parse(path, text) {
                Some(later) => all.push(later),
                None => bad += 1,
            }
        }
        !waits
    });
    if !all.is_empty() {
        let own = branch();
        for later in &mut all {
            later.own = Some(&later.branch) == own.as_ref();
        }
    }
    (all, bad)
}

/// The folder for a branch, whose name can hold characters that no file can.
fn folder(branch: &str) -> String {
    let fine = |c: char| c.is_ascii_alphanumeric() || "._-".contains(c);
    let plain: String = branch
        .chars()
        .map(|c| if fine(c) { c } else { '-' })
        .collect();
    // Some disks tell no `A` from `a`, and Git takes no `.git`.
    let same = plain == branch
        && !plain.starts_with(['.', '-'])
        && !plain.ends_with('.')
        && !plain.contains(|c: char| c.is_ascii_uppercase());
    match same {
        true => format!("{PLACE}{branch}/"),
        false => format!(
            "{PLACE}{}-{}/",
            plain.trim_matches(['.', '-']),
            short(branch)
        ),
    }
}

/// Tells two names apart, in the same way on every machine.
fn short(branch: &str) -> String {
    let kind = gix::hash::Kind::Sha1;
    let id = gix::objs::compute_hash(kind, gix::object::Kind::Blob, branch.as_bytes());
    id.map_or_else(|_| String::new(), |id| id.to_hex_with_len(6).to_string())
}

/// The command that shares what waits for a branch now. An agent may run it as it stands here.
fn command(branch: &str) -> String {
    match others::plain(branch) && !branch.contains(' ') {
        true => format!("undercar save --merged={branch}"),
        false => "undercar save --merged with the name of the branch".into(),
    }
}

/// What to do with texts that wait.
#[derive(Clone, Copy)]
enum Ask<'a> {
    /// Share the ones whose code the main branch has.
    Merged,
    /// Share the ones for this branch.
    Branch(&'a str),
    /// Take out the ones for this branch, or of this note or file.
    Drop(&'a str),
}

/// Why a text cannot take its place by itself.
enum Stop {
    /// Someone changed the same lines. Both texts, and what the note is now.
    Both {
        text: String,
        base: String,
    },
    Other(String),
}

/// A text whose code is merged and that needs somebody to look at it.
pub(super) struct Open {
    later: Later,
    /// What is wrong with it. `None` if it only has to be joined with a newer one.
    why: Option<String>,
}

impl Open {
    fn says(&self) -> String {
        format!(
            "{} waited for the code of {}, but {}",
            self.later.code(),
            self.later.branch,
            self.why
                .as_deref()
                .unwrap_or("someone changed the same lines since")
        )
    }
}

impl Notes<'_> {
    /// Sends earlier changes of these notes that are saved only here. Others could not join a text
    /// that was written from one that they never get. The edits come back on top. Returns why not.
    fn send_first(&self, paths: &[String], limit: Duration) -> Result<Option<String>> {
        let git = self.git();
        let (head, target) = (git.id("HEAD"), git.id(FREE));
        let (head, target) = (head.ok_or("no commit")?, target.ok_or("no notes branch")?);
        if git.has(&head, &target) {
            return Ok(None);
        }
        let (saved, shared) = (git.tree(&head)?, git.tree(&target)?);
        let first = paths.iter().find(|p| saved.get(*p) != shared.get(*p));
        let Some(first) = first.filter(|p| saved.contains_key(*p)) else {
            return Ok(None);
        };
        let mut aside = Vec::new();
        for path in paths {
            let old = saved.get(path).and_then(|id| self.blob(id));
            if let (Some(old), Some(text)) = (old, self.read(path)) {
                aside.push((path, old, text));
            }
        }
        for (path, old, _) in &aside {
            self.write(path, old)?;
        }
        let sent = self.deliver(&head, &target, limit);
        let good = matches!(sent, Ok(None));
        for (path, old, text) in aside {
            let now = self.read(path).filter(|now| good && now.as_bytes() != old);
            let text = match now {
                // Two versions of a line are refused later, and stay in the file until then.
                Some(now) => self.both(&old, now.as_bytes(), text.as_bytes())?.0,
                None => text,
            };
            self.write(path, text.as_bytes())?;
        }
        Ok(sent?.map(|why| {
            format!(
                "An earlier change of {} is saved only on this machine and has to be sent first, but {why}",
                label(first)
            )
        }))
    }

    /// What waits in a commit of the notes.
    pub(super) fn later(&self, tree: &BTreeMap<String, String>) -> Vec<Later> {
        let files = tree.iter().filter(|(p, _)| p.starts_with(PLACE));
        let read = |(path, id): (&String, &String)| {
            Later::parse(path, &String::from_utf8(self.blob(id)?).ok()?)
        };
        files.filter_map(read).collect()
    }

    /// Keeps the new texts of these notes where they wait, and puts the notes themselves back.
    /// Rules among them go to a person as always, and nobody sees them before the yes.
    pub fn wait(&self, edits: Vec<Edit>, limit: Duration) -> Result<Report> {
        let fail =
            |why: String| -> Result<Report> { Err(format!("nothing was saved. {why}").into()) };
        if !mounted(self.root, self.config) {
            return Err("there is no notes folder here yet. Run undercar sync".into());
        }
        let Some(others) = Others::new(self.root) else {
            return fail("The main branch is not known here, so nobody could tell when the code is merged. Leave out --wait".into());
        };
        let (branch, code) = (others.own_branch(), self.code().id("HEAD"));
        let Some(code) = code.filter(|_| !branch.is_empty()) else {
            return fail(
                "No branch is checked out here, so there is no code to wait for. Leave out --wait"
                    .into(),
            );
        };
        if others.landed(&code) {
            return fail(format!(
                "The main branch has every commit of {branch}, so there is nothing to wait for. Commit the code first, or leave out --wait"
            ));
        }
        for why in edits.iter().filter_map(|e| e.why.as_ref()) {
            if let Some(what) = private(why) {
                return fail(format!("The reason looks as if it holds {what}"));
            }
        }
        // A rule in the same call must not stop it halfway.
        let rules = edits.iter().filter(|e| e.rule && e.why.is_some());
        self.refuse(&rules.map(|e| e.path.clone()).collect::<Vec<_>>())?;
        let mut edits = edits;
        let chosen = |e: &&Edit| !e.rule && e.why.is_some() && !e.path.starts_with(PLACE);
        let (mut moved, mut said) = (BTreeMap::new(), String::new());
        {
            let _alone = self.alone(limit)?;
            self.keep()?;
            // Someone can have written a text for the same note and branch. Without the server
            // that shows later, and then both are joined.
            let _ = self.fetch(limit);
            let git = self.git();
            let own = edits.iter().filter(chosen).filter(|e| e.gone.is_empty());
            let own: Vec<_> = own.map(|e| e.path.clone()).collect();
            if let Some(why) = self.send_first(&own, limit)? {
                return fail(why);
            }
            let saved = git.tree("HEAD")?;
            let shared = match git.id(FREE) {
                Some(id) => git.tree(&id)?,
                None => BTreeMap::new(),
            };
            let new = edits.iter().filter(chosen).map(|e| e.path.clone());
            let new: Vec<_> = new.filter(|p| !saved.contains_key(p)).collect();
            for (old, new) in self.renumber(&new, &self.taken()?, &mut said)? {
                for edit in edits.iter_mut().filter(|e| e.path == old) {
                    edit.path.clone_from(&new);
                }
            }
            let chosen: Vec<_> = edits.iter().filter(chosen).collect();
            let paths: Vec<_> = chosen.iter().map(|e| e.path.clone()).collect();
            self.refuse(&paths)?;
            let mut all = Vec::new();
            for edit in &chosen {
                if let Some(old) = edit.gone.first() {
                    return fail(format!(
                        "{} got a new name or type, and only a text can wait. Give it the name {old} again, and change that once the code is merged",
                        edit.label()
                    ));
                }
                let text = self.read(&edit.path).ok_or("cannot read a note")?;
                if Header::parse(&text).is_err() {
                    return fail(format!("{} is no note, and only notes can wait", edit.path));
                }
                let place = format!("{}{NEXT}{}.txt", folder(&branch), name(&edit.path));
                if self.folder.join(&place).exists() || shared.contains_key(&place) {
                    let here = match self.folder.join(&place).exists() {
                        true => "",
                        false => "Run undercar sync notes to get it. ",
                    };
                    return fail(format!(
                        "A text of {} already waits for {branch}. {here}Put your change into {}/{place}, take it out of the note, and run undercar save \"WHY\"",
                        edit.label(),
                        self.config.notes
                    ));
                }
                let base = saved.get(&edit.path).cloned();
                let later = Later {
                    place,
                    branch: branch.clone(),
                    code: code.clone(),
                    note: edit.path.clone(),
                    base: base.unwrap_or_else(|| NEW.into()),
                    text,
                    since: jiff::Timestamp::now().to_string(),
                    own: true,
                };
                all.push((later, edit.why.clone()));
            }
            for (later, why) in all {
                self.write(&later.place, later.write().as_bytes())?;
                match self.blob(&later.base) {
                    Some(old) if later.base != NEW => self.write(&later.note, &old)?,
                    _ => fs::remove_file(self.folder.join(&later.note))?,
                }
                moved.insert(later.place, why);
            }
            self.release(&paths)?;
        }
        let mut now = self.edits()?;
        for edit in &mut now {
            edit.why = match moved.get(&edit.path) {
                Some(why) => why.clone(),
                None => {
                    let old = edits.iter().find(|e| e.path == edit.path);
                    old.and_then(|e| e.why.clone())
                }
            };
        }
        let mut done = self.save(&now, limit)?;
        done.text.insert_str(0, &said);
        if !moved.is_empty() {
            let _ = writeln!(
                done.text,
                "These texts wait for the code of {branch}. Everyone is shown the notes as they were, until an undercar sync or session after the merge puts the new texts in their place. To change one before that, edit its file in {}/{} and run undercar save \"WHY\"",
                self.config.notes,
                folder(&branch)
            );
        }
        Ok(done)
    }

    /// Puts what waited in its place, if the main branch has its code or somebody says that it is
    /// merged. Only moves the shared branch, so no edit in a folder is touched. Returns what
    /// somebody has to look at.
    fn arrive(&self, ask: Ask, limit: Duration, out: &mut String) -> Result<Vec<Open>> {
        let git = self.code();
        let shared = git.run(&["config", "remote.origin.url"]).is_ok();
        let mut others = None;
        for _ in 0..TRIES {
            let target = git.id(FREE).ok_or("no notes branch")?;
            let mut all = self.later(&git.tree(&target)?);
            if all.is_empty() || !self.send {
                return Ok(Vec::new());
            }
            let edited = match ask {
                Ask::Drop(_) => self.changed()?,
                _ => BTreeMap::new(),
            };
            let others = others.get_or_insert_with(|| Others::new(self.root));
            all.retain(|later| match ask {
                Ask::Merged => others.as_ref().is_some_and(|o| o.landed(&later.code)),
                Ask::Branch(branch) => later.branch == branch,
                Ask::Drop(what) => {
                    let what = what.strip_prefix("./").unwrap_or(what);
                    let place = format!("{}/{}", self.config.notes, later.place);
                    [&later.branch, &later.code(), &later.place, &place]
                        .iter()
                        .any(|n| *n == what)
                }
            });
            if let Some(later) = all.iter().find(|l| edited.contains_key(&l.place)) {
                return Err(format!(
                    "nothing was dropped. {}/{} has edits that are not saved. Undo or save them first",
                    self.config.notes, later.place
                )
                .into());
            }
            let (mut tip, mut open, mut said) = (target.clone(), Vec::new(), String::new());
            if !matches!(ask, Ask::Drop(_)) {
                self.number(&mut all, &git.tree(&target)?, &mut said)?;
            }
            for later in all {
                let remove = |git: &Git<'_>| -> Result<()> {
                    git.run(&["update-index", "--force-remove", "--", &later.place])?;
                    Ok(())
                };
                let from = format!("which waited for the code of {}", later.branch);
                if let Ask::Drop(_) = ask {
                    let next = git.build(Some(&tip), |git| remove(git))?;
                    let what = format!("the text of {}, {from}", later.code());
                    tip = git.commit(&next, &[&tip], &format!("Drop {what}"))?;
                    let _ = writeln!(
                        said,
                        "Dropped {what}. git show {}:{} still prints it",
                        &target[..7],
                        later.place
                    );
                    continue;
                }
                let tree = git.tree(&tip)?;
                let (path, text) = match self.settle(&later, &tree, &target) {
                    Ok(found) => found,
                    Err(Stop::Both { text, base }) => {
                        let later = Later {
                            base,
                            text,
                            ..later
                        };
                        open.push(Open { later, why: None });
                        continue;
                    }
                    Err(Stop::Other(why)) => {
                        let why = Some(why);
                        open.push(Open { later, why });
                        continue;
                    }
                };
                let why = git.run(&["log", "-1", "--format=%s", &target, "--", &later.place])?;
                let blob = self.store(text.as_bytes())?;
                let next = git.build(Some(&tip), |git| {
                    git.put(&path, &blob)?;
                    remove(git)
                })?;
                let message = format!("{why}\n\n{WAITED}{}", later.branch);
                tip = git.commit(&next, &[&tip], &message)?;
                let _ = writeln!(said, "Shared {}, {from}", label(&path));
            }
            if tip != target {
                if shared {
                    let to = format!("{tip}:refs/heads/{}/notes", self.prefix);
                    if let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit)) {
                        if e.late() && self.fetch(limit).is_ok_and(|w| w.is_none()) {
                            continue;
                        }
                        return Err(format!(
                            "what waited for merged code stays where it is, because the server refused it or did not answer: {}. The next undercar sync or session tries again",
                            e.reason()
                        )
                        .into());
                    }
                }
                if git.run(&["update-ref", FREE, &tip, &target]).is_err() {
                    // Where nothing could be locked, another call can have moved it.
                    continue;
                }
            }
            *out += &said;
            return Ok(open);
        }
        Err("others kept saving at the same time, so what waited for merged code stays where it is. The next undercar sync or session tries again".into())
    }

    /// Where a text goes and what stands there then, together with what others changed meanwhile.
    fn settle(
        &self,
        later: &Later,
        tree: &BTreeMap<String, String>,
        target: &str,
    ) -> std::result::Result<(String, String), Stop> {
        let stop = |why: &str| Stop::Other(why.to_owned());
        let fail = |e: Box<dyn std::error::Error>| Stop::Other(e.to_string());
        let id = later
            .about()
            .ok_or_else(|| stop("its header cannot be read"))?;
        let read = |blob: &String| String::from_utf8(self.blob(blob)?).ok();
        let same = |blob: &String| {
            let text = read(blob)?;
            let own = Header::parse(&text).ok()?.0.id == id;
            own.then_some((blob.clone(), text))
        };
        let note = |p: &String| p.ends_with(".md") && Code::of_file(p).is_some();
        // Nearly always it is where it was.
        let there = tree.get(&later.note).and_then(same);
        let there = match there {
            Some((blob, text)) => Some((later.note.clone(), blob, text)),
            None => tree.iter().filter(|(p, _)| note(p)).find_map(|(p, b)| {
                let (blob, text) = same(b)?;
                Some((p.clone(), blob, text))
            }),
        };
        let (path, text) = match there {
            Some((path, blob, now)) if blob == later.base || now == later.text => {
                (path, later.text.clone())
            }
            Some((path, blob, now)) => {
                let base = match self.shared_before(later, target) {
                    Some(text) => text.into_bytes(),
                    None => self.blob(&later.base).unwrap_or_default(),
                };
                let (text, clean) = self
                    .both(&base, now.as_bytes(), later.text.as_bytes())
                    .map_err(fail)?;
                if !clean {
                    return Err(Stop::Both { text, base: blob });
                }
                (path, text)
            }
            None if later.is_new() => (later.note.clone(), later.text.clone()),
            None => {
                return Err(stop(
                    "the note was moved to a type that needs a person's yes. Put the text there",
                ));
            }
        };
        let header = Header::parse(&text).map(|(h, _)| h);
        let header = header.map_err(|e| Stop::Other(format!("its header cannot be read: {e}")))?;
        if Code::of_file(&path).is_none_or(|c| c.to_string() != header.code) {
            return Err(stop("its code is not the one of its file"));
        }
        if self.config.needs_yes(&path) {
            return Err(stop("a note of this type needs a person's yes"));
        }
        if text.contains('\0') || marked(&text) {
            return Err(stop("it still holds two versions"));
        }
        if let Some(what) = private(&text) {
            return Err(Stop::Other(format!("it looks as if it holds {what}")));
        }
        Ok((path, text))
    }

    /// Joins two texts that come from one. Says also whether no line has two versions.
    fn both(&self, base: &[u8], now: &[u8], new: &[u8]) -> Result<(String, bool)> {
        const FILE: &str = "note.md";
        let git = self.code();
        let commit = |text: &[u8], parents: &[&str]| -> Result<String> {
            let blob = self.store(text)?;
            let tree = git.build(None, |git| git.put(FILE, &blob))?;
            git.commit(&tree, parents, "A version of a note")
        };
        let base = commit(base, &[])?;
        let (now, new) = (commit(now, &[&base])?, commit(new, &[&base])?);
        let (tree, two) = self.merged(&new, &now)?;
        let blob = git.tree(&tree)?.remove(FILE).ok_or("expected a note")?;
        let text = String::from_utf8(self.blob(&blob).ok_or("cannot read a note")?)?;
        Ok((text, two.is_empty()))
    }

    /// The text that was shared from this file before, if somebody changed the file later or without
    /// knowing it. What they changed is only the difference to that text.
    fn shared_before(&self, later: &Later, target: &str) -> Option<String> {
        let git = self.code();
        let sent = format!("--grep=^{WAITED}");
        let gone = [
            "log",
            "-1",
            "--format=%H",
            "--diff-filter=D",
            &sent,
            target,
            "--",
        ];
        let gone = git.run(&[&gone[..], &[&later.place]].concat()).ok()?;
        let tree = git.tree(&format!("{gone}^")).ok()?;
        let text = String::from_utf8(self.blob(tree.get(&later.place)?)?).ok()?;
        let old = Later::parse(&later.place, &text)?;
        (old.since == later.since).then_some(old.text)
    }

    /// Gives new notes the next number if someone else took theirs meanwhile. The other texts for
    /// the same branch can name them.
    fn number(
        &self,
        all: &mut [Later],
        tree: &BTreeMap<String, String>,
        out: &mut String,
    ) -> Result<()> {
        if !all.iter().any(Later::is_new) {
            return Ok(());
        }
        let mut taken = self.placed()?;
        taken.extend(tree.clone());
        let ids = |p: &str, blob: &String| {
            let text = String::from_utf8(self.blob(blob)?).ok()?;
            let id = Header::parse(&text).ok()?.0.id;
            Some((Code::of_file(p)?, id))
        };
        let notes = taken.iter().filter(|(p, _)| Code::of_file(p).is_some());
        let mut used: Vec<_> = notes.filter_map(|(p, b)| ids(p, b)).collect();
        let waiting = self.later(&taken).into_iter().filter(Later::is_new);
        let waiting: Vec<_> = waiting.filter_map(|l| Code::of_file(&l.note)).collect();
        for i in 0..all.len() {
            let (Some(id), Some(old)) = (all[i].about(), Code::of_file(&all[i].note)) else {
                continue;
            };
            if !all[i].is_new() || used.iter().any(|(_, u)| *u == id) {
                continue;
            }
            if !used.iter().any(|(c, _)| *c == old) {
                used.push((old, id));
                continue;
            }
            let codes = used.iter().map(|(c, _)| c).chain(&waiting);
            let same = codes.filter(|c| c.series() == old.series());
            let mut code = old.clone();
            code.number = same.map(|c| c.number).max().unwrap_or(0) + 1;
            if code.number > 999 {
                return Err(format!("{} has no numbers left", code.series()).into());
            }
            let file = name(&all[i].note).to_owned();
            let to = format!("{code}{}", &file[Code::LEN..]);
            let branch = all[i].branch.clone();
            for later in all.iter_mut().filter(|l| l.branch == branch) {
                later.text = rename(&later.text, &old, &code).0.replace(&file, &to);
            }
            all[i].note = all[i].note.replace(&file, &to);
            let _ = writeln!(
                out,
                "{old} was taken in the meantime, so this note is now {code}. Code that is already committed may still name the old one"
            );
            used.push((code, id));
        }
        Ok(())
    }

    /// Whether a text that waits holds no two versions, because the other side only took it out.
    pub(super) fn is_plain_wait(&self, path: &str) -> bool {
        path.starts_with(PLACE) && self.read(path).is_some_and(|t| !marked(&t))
    }

    /// Writes into changed texts which commit they are about now, because work went on since.
    pub(super) fn renew(&self, paths: &[String]) -> Result<()> {
        let mut own = None;
        for path in paths.iter().filter(|p| p.starts_with(PLACE)) {
            let git = self.code();
            let own = own.get_or_insert_with(|| {
                let branch = git.run(&["branch", "--show-current"]).unwrap_or_default();
                (branch, git.id("HEAD"))
            });
            let raw = self.read(path).unwrap_or_default();
            if let (Some(mut later), Some(code)) = (Later::parse(path, &raw), &own.1)
                && later.branch == own.0
                && later.code != *code
            {
                later.code.clone_from(code);
                self.write(path, later.write().as_bytes())?;
            }
        }
        Ok(())
    }

    /// Gets the main branch if a text waits for it, because nothing else fetches it here. A
    /// failure only means that the text waits a little longer.
    pub(super) fn fetch_main(&self, limit: Duration) {
        let git = self.code();
        let tree = git.id(FREE).and_then(|id| git.tree(&id).ok());
        let all = self.later(&tree.unwrap_or_default());
        if all.is_empty() || git.run(&["config", "remote.origin.url"]).is_err() {
            return;
        }
        let Some(others) = Others::new(self.root) else {
            return;
        };
        if all.iter().any(|l| !others.landed(&l.code)) {
            let from = format!("+refs/heads/{}:{}", others.main(), others::NEWEST);
            let args = ["fetch", "--quiet", "--no-tags", "--no-write-fetch-head"];
            let _ = git.bytes(&[&args[..], &["origin", &from]].concat(), Some(limit));
        }
    }

    /// Takes out texts that nobody needs any more, by their branch, note or file.
    pub fn drop_later(&self, what: &str, limit: Duration) -> Result<Report> {
        let _alone = self.ready(limit)?;
        let mut out = String::new();
        self.arrive(Ask::Drop(what), limit, &mut out)?;
        if out.is_empty() {
            return Err(
                format!("nothing that waits belongs to {what}. undercar status lists it").into(),
            );
        }
        self.show_beside(&self.git().id(FREE).ok_or("no notes branch")?, &mut out)?;
        Ok(Report {
            text: out,
            good: true,
            lessons: Vec::new(),
            saved: Vec::new(),
        })
    }

    /// Gets the newest notes and makes sure that nothing here gets lost when they are shown.
    fn ready(&self, limit: Duration) -> Result<Option<fs::File>> {
        if !mounted(self.root, self.config) {
            return Err("there is no notes folder here yet. Run undercar sync".into());
        }
        if !self.send {
            return Err("nothing was changed, because sending notes is off here".into());
        }
        let alone = self.alone(limit)?;
        self.keep()?;
        if let Some(warning) = self.fetch(limit)? {
            return Err(format!("nothing was changed. {warning}").into());
        }
        let git = self.git();
        let (head, target) = (git.id("HEAD"), git.id(FREE));
        let (head, target) = (head.ok_or("no commit")?, target.ok_or("no notes branch")?);
        match git.has(&head, &target) {
            true => Ok(alone),
            false => Err("nothing was changed, because some notes are saved only on this machine. Run undercar save first".into()),
        }
    }

    /// Shares what waits for a branch, because somebody says that its code is merged. A text that
    /// does not fit any more stays, with both versions in its file.
    pub fn merged_now(&self, branch: &str, limit: Duration) -> Result<Report> {
        let _alone = self.ready(limit)?;
        let git = self.git();
        let target = git.id(FREE).ok_or("no notes branch")?;
        let inside = folder(branch);
        if let Some(path) = self.changed()?.keys().find(|p| p.starts_with(&inside)) {
            return Err(format!(
                "nothing was shared. {}/{path} has edits that are not saved. Run undercar save \"WHY\" first",
                self.config.notes
            )
            .into());
        }
        let all = self.later(&git.tree(&target)?);
        if !all.iter().any(|l| l.branch == branch) {
            let all: BTreeSet<_> = all.into_iter().map(|l| l.branch).collect();
            let all = match all.is_empty() {
                true => "None wait for any".to_owned(),
                false => format!(
                    "Notes wait for {}",
                    few(&all.into_iter().collect::<Vec<_>>())
                ),
            };
            return Err(format!("no notes wait for {branch}. {all}").into());
        }
        let mut out = String::new();
        let open = self.arrive(Ask::Branch(branch), limit, &mut out)?;
        self.show_beside(&git.id(FREE).ok_or("no notes branch")?, &mut out)?;
        for each in &open {
            let later = &each.later;
            let _ = write!(out, "{}. ", each.says());
            let file = format!("{}/{}", self.config.notes, later.place);
            let again = command(branch);
            let _ = match each.why.is_none() {
                true => {
                    self.write(&later.place, later.write().as_bytes())?;
                    writeln!(
                        out,
                        "Both versions are now in {file}, between <<<<<<< and >>>>>>>. Write one text from them, run undercar save \"WHY\", then {again}"
                    )
                }
                false => writeln!(
                    out,
                    "Repair {file}, run undercar save \"WHY\", then {again}. If nobody needs it any more, run undercar save --drop {file}"
                ),
            };
        }
        Ok(Report {
            text: out,
            good: open.is_empty(),
            lessons: Vec::new(),
            saved: Vec::new(),
        })
    }

    /// The same without being asked. Says in `out` what somebody has to do, and returns whether
    /// there is nothing.
    pub(super) fn arrive_by_itself(&self, limit: Duration, out: &mut String) -> bool {
        match self.arrive(Ask::Merged, limit, out) {
            Ok(open) => {
                for each in &open {
                    let run = command(&each.later.branch);
                    let _ = writeln!(out, "{}. {run} says what to do", each.says());
                }
                open.is_empty()
            }
            Err(e) => {
                let _ = writeln!(out, "{e}");
                false
            }
        }
    }

    /// What waits, one line for each branch.
    pub(super) fn waits(&self) -> Vec<String> {
        let git = self.code();
        let mut out = BTreeMap::<String, Vec<String>>::new();
        // Also what is saved only here.
        let heads = [git.id(FREE), self.git().id("HEAD")];
        let trees = heads.iter().flatten().filter_map(|id| git.tree(id).ok());
        let all: BTreeMap<_, _> = trees
            .flatten()
            .filter(|(p, _)| p.starts_with(PLACE))
            .collect();
        for later in self.later(&all) {
            out.entry(later.branch.clone())
                .or_default()
                .push(later.code());
        }
        let line = |(branch, notes): (String, Vec<String>)| {
            format!(
                "new texts wait in {}/{} until the main branch has the code of {branch}: {}. After a squash or rebase nobody can tell, and {} shares them",
                self.config.notes,
                folder(&branch),
                few(&notes),
                command(&branch)
            )
        };
        out.into_iter().map(line).collect()
    }
}
