//! Takes a task where everyone sees it at once, so that two agents never work on the same one.
use super::*;
use crate::{checkout::set, need::Scope, tasks::is_task};
use uuid::Uuid;

/// Who can see that a task was taken.
pub enum Seen {
    Everyone,
    /// All worktrees of this clone, because the repository has no origin.
    Clone,
    /// Only this folder, and why.
    Here(String),
}

/// How a claim changes the text of a task.
pub struct Claim<'a> {
    pub code: &'a Code,
    /// Another note can have got the same number.
    pub id: Uuid,
    /// Fails if the task cannot start. The flag says whether the text is the one that others have,
    /// which also tells who works on it. Asked again after each fetch.
    pub check: &'a dyn Fn(&str, bool) -> Result<()>,
    pub edit: &'a dyn Fn(&str) -> Result<String>,
    pub why: &'a str,
}

struct Task {
    path: String,
    text: String,
    scope: Option<String>,
}

impl Notes<'_> {
    /// Shares a claim on a task, and nothing else of its note. Needs a `sync` just before. The
    /// server takes only one push that builds on the newest commit, so of two agents one is
    /// refused. Then this looks at who was first. The note here changes only if the task is free.
    /// Returns its path in the folder.
    pub fn claim(&self, claim: &Claim, limit: Duration) -> Result<(Seen, String)> {
        let _alone = self.alone(limit)?;
        let (git, code) = (self.git(), claim.code);
        let shared = self.code().run(&["config", "remote.origin.url"]).is_ok();
        let everyone = || match shared {
            true => Seen::Everyone,
            false => Seen::Clone,
        };
        for _ in 0..TRIES {
            let target = git.id(FREE).ok_or("no notes branch")?;
            if git.id("HEAD").is_some_and(|h| git.has(&h, &target)) {
                // An edit can be in the way. It stays, and so does the older commit.
                let _ = self.show(&target);
            }
            // Read each time, because what the others did just came into the folder.
            let (path, mine) = self.here(claim)?;
            if self.config.needs_yes(&path) {
                for text in self.versions(code)? {
                    if Header::parse(&text).is_ok_and(|(h, _)| h.id == claim.id) {
                        (claim.check)(&text, true)?;
                    }
                }
                (claim.check)(&mine, false)?;
                self.write(&path, (claim.edit)(&mine)?.as_bytes())?;
                let why = format!(
                    "here a changed task needs a person's yes. undercar save {code} asks for it"
                );
                return Ok((Seen::Here(why), path));
            }
            let Some((at, old)) = self.theirs(claim, &target)? else {
                (claim.check)(&mine, false)?;
                self.write(&path, (claim.edit)(&mine)?.as_bytes())?;
                let why =
                    format!("the task itself is not saved yet. undercar save {code} shares both");
                return Ok((Seen::Here(why), path));
            };
            (claim.check)(&old, true)?;
            (claim.check)(&mine, false)?;
            let (new, here) = ((claim.edit)(&old)?, (claim.edit)(&mine)?);
            if let Some(what) = private(&new) {
                return Err(
                    format!("nothing was changed. {path} looks as if it holds {what}").into(),
                );
            }
            if new == old {
                self.write(&path, here.as_bytes())?;
                return Ok((everyone(), path));
            }
            if !self.send {
                let why = KEPT.split_once("because ").map_or(KEPT, |(_, why)| why);
                return self.claim_here(path, &here, claim, why.into());
            }
            let failed = trouble_file(self.root).is_some_and(|f| f.exists());
            if shared && failed {
                let why = later("the notes could not be fetched", code);
                return self.claim_here(path, &here, claim, why);
            }
            let blob = self.store(new.as_bytes())?;
            let tree = git.build(Some(&target), |git| git.put(&at, &blob))?;
            let commit = match git.commit(&tree, &[&target], claim.why) {
                Ok(commit) => commit,
                // Git may not know who makes the commit. The person's work can begin all the same.
                Err(e) => {
                    self.write(&path, here.as_bytes())?;
                    return Ok((Seen::Here(uncommitted(&*e, code)), path));
                }
            };
            if shared {
                let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
                if let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit)) {
                    if e.late() && self.fetch(limit).is_ok_and(|w| w.is_none()) {
                        continue;
                    }
                    let why = format!("the server refused it or did not answer: {}", e.reason());
                    return self.claim_here(path, &here, claim, later(&why, code));
                }
            }
            if git.run(&["update-ref", FREE, &commit, &target]).is_err() {
                // Where nothing could be locked, another call can have moved it.
                continue;
            }
            self.write(&path, here.as_bytes())?;
            if git.id("HEAD").as_ref() == Some(&target) {
                // Only this note differs, so no edit has to be joined with anything.
                git.run(&["reset", "--quiet", &commit])?;
            }
            return Ok((everyone(), path));
        }
        Err("others kept saving at the same time, so the task was not taken. Try again".into())
    }

    /// The task in this folder. Someone else can have given its file another name.
    fn here(&self, claim: &Claim) -> Result<(String, String)> {
        let files = self.files()?.into_iter();
        let mut found = files.filter_map(|path| {
            Code::of_file(&path).filter(|c| c == claim.code)?;
            let text = self.read(&path)?;
            let same = Header::parse(&text).is_ok_and(|(h, _)| h.id == claim.id);
            same.then_some((path, text))
        });
        let first = found.next();
        match found.next() {
            Some(_) => Err(format!("two notes have the code {}", claim.code).into()),
            None => Ok(first.ok_or("the task is not in this folder any more")?),
        }
    }

    /// The task as others have it, with its path.
    fn theirs(&self, claim: &Claim, target: &str) -> Result<Option<(String, String)>> {
        for (at, blob) in self.git().tree(target)? {
            if Code::of_file(&at).as_ref() != Some(claim.code) {
                continue;
            }
            let text = self.blob(&blob).and_then(|t| String::from_utf8(t).ok());
            let header = text.as_deref().map(Header::parse);
            match (text, header) {
                (Some(text), Some(Ok((h, _)))) if h.id == claim.id => {
                    return Ok(Some((at, text)));
                }
                (_, Some(Ok(_))) => {}
                _ => {
                    return Err(format!(
                        "others have a version of {at} whose header cannot be read, so nobody can tell who has the task. Nothing was changed. Repair that note and save it first"
                    )
                    .into());
                }
            }
        }
        Ok(None)
    }

    /// The texts of a note that others can see, also of a change that waits for a yes.
    fn versions(&self, code: &Code) -> Result<Vec<String>> {
        let git = self.code();
        let waiting = git.run(&["for-each-ref", "--format=%(refname)", WAITING])?;
        let mut out = Vec::new();
        for name in [FREE, RULES].into_iter().chain(waiting.lines()) {
            let Some(id) = git.id(name) else { continue };
            let tree = git.tree(&id)?.into_iter();
            let same = tree.filter(|(p, _)| Code::of_file(p).as_ref() == Some(code));
            out.extend(same.filter_map(|(_, blob)| String::from_utf8(self.blob(&blob)?).ok()));
        }
        Ok(out)
    }

    /// Who has a task, as far as this clone was told before it fetches again.
    pub fn holders(&self, code: &Code) -> Result<Vec<String>> {
        let texts = self.versions(code)?.into_iter();
        Ok(texts
            .filter_map(|t| Header::parse(&t).ok()?.0.scope)
            .collect())
    }

    /// Takes a task on this machine. As a commit of its own, the next sync shares it.
    fn claim_here(
        &self,
        path: String,
        text: &str,
        claim: &Claim,
        mut reason: String,
    ) -> Result<(Seen, String)> {
        let clean = !self.changed()?.contains_key(&path);
        self.write(&path, text.as_bytes())?;
        // Other edits of the note are not for sharing yet, and `save` takes all of them together.
        if clean {
            let paths = std::slice::from_ref(&path);
            match self.record(claim.why, paths, &BTreeMap::new()) {
                Ok(()) => self.hold()?,
                Err(e) => reason = uncommitted(&*e, claim.code),
            }
        }
        Ok((Seen::Here(reason), path))
    }

    /// The tasks of a commit, by what stays the same if one gets another name.
    fn tasks(&self, commit: &str) -> Result<BTreeMap<Uuid, Task>> {
        let all = self.git().tree(commit)?.into_iter();
        let all = all.filter(|(p, _)| is_task(p)).filter_map(|(path, blob)| {
            let text = String::from_utf8(self.blob(&blob)?).ok()?;
            let (h, _) = Header::parse(&text).ok()?;
            let scope = h.scope;
            Some((h.id, Task { path, text, scope }))
        });
        Ok(all.collect())
    }

    /// Gives up a task that was taken here while the server did not answer, if someone else shared
    /// a claim on it first. Otherwise nobody would hear of it, and the two claims would be a
    /// conflict in the note. Returns whether there was one.
    pub(super) fn give_way(&self, out: &mut String) -> Result<bool> {
        let git = self.git();
        let (Some(head), Some(target)) = (git.id("HEAD"), git.id(FREE)) else {
            return Ok(false);
        };
        if git.has(&head, &target) {
            return Ok(false);
        }
        let base = git.run(&["merge-base", &head, &target])?;
        let (before, theirs) = (self.tasks(&base)?, self.tasks(&target)?);
        let mut lost = Vec::new();
        for (id, task) in self.tasks(&head)? {
            let before = before.get(&id).and_then(|t| t.scope.as_ref());
            let now = theirs.get(&id).and_then(|t| t.scope.clone());
            let Some((mine, now)) = task.scope.clone().zip(now) else {
                continue;
            };
            if mine != now && Some(&mine) != before && Some(&now) != before {
                lost.push((task, mine, now));
            }
        }
        if lost.is_empty() {
            return Ok(false);
        }
        let mut words = Vec::new();
        let mut blobs = Vec::new();
        for (task, _, now) in &lost {
            let text = set(&task.text, "scope", &serde_json::to_string(now)?);
            blobs.push((&task.path, self.store(text.as_bytes())?));
            words.push(label(&task.path));
        }
        let tree = git.build(Some(&head), |git| {
            blobs.iter().try_for_each(|(path, id)| git.put(path, id))
        })?;
        let why = format!("Leave {} to who was first", words.join(", "));
        let commit = git.commit(&tree, &[&head], &why)?;
        for (task, mine, now) in &lost {
            // An edit of the note that nobody saved stays.
            if let Some(text) = self.read(&task.path)
                && Header::parse(&text).is_ok_and(|(h, _)| h.scope.as_ref() == Some(mine))
            {
                let text = set(&text, "scope", &serde_json::to_string(now)?);
                self.write(&task.path, text.as_bytes())?;
            }
            let branch = Scope::parse(now).ok().and_then(|s| s.branch);
            let _ = writeln!(
                out,
                "{} was taken here while the server did not answer, and the branch {} shared its claim first. So that branch has the task now. Before you go on with it, tell the person you work for",
                label(&task.path),
                crate::tasks::name(branch.unwrap_or(now))
            );
        }
        git.run(&["reset", "--quiet", &commit])?;
        Ok(true)
    }
}

fn later(why: &str, code: &Code) -> String {
    format!(
        "{why}. The next undercar sync or session shares it, or undercar save {code} if the note has other edits"
    )
}

fn uncommitted(e: &dyn std::error::Error, code: &Code) -> String {
    format!("Git could not commit it: {e}. Once that is repaired, undercar save {code} shares it")
}

/// When each task was given to the branch that has it, in seconds and in words, by code. As far as
/// the shared notes tell. A new name of the file is no new claim.
pub fn taken(root: &Path, config: &Config) -> BTreeMap<String, (u64, String)> {
    let mut out = BTreeMap::new();
    if config.branch.is_none() {
        return out;
    }
    let git = Git {
        folder: root,
        index: None,
    };
    let args = [
        "log",
        "--format=%x1e%at%x1f%ar",
        "--name-only",
        "--find-renames=20%",
        "-G^scope:",
        FREE,
        "--",
        ":(glob)**/*-120-*.md",
    ];
    let all = git.run(&args).unwrap_or_default();
    for commit in all.split('\x1e').skip(1) {
        let mut lines = commit.lines();
        let head = lines.next().and_then(|l| l.split_once('\x1f'));
        let Some((Ok(time), ago)) = head.map(|(time, ago)| (time.parse(), ago)) else {
            continue;
        };
        for code in lines.filter_map(|l| Code::of_file(l.trim_matches('"'))) {
            // The newest comes first.
            let claim = out.entry(code.to_string());
            claim.or_insert_with(|| (time, ago.to_owned()));
        }
    }
    out
}
