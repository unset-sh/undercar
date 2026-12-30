//! Takes a task where everyone sees it at once, so that two agents never work on the same one.
use super::*;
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
    /// Fails if somebody else has the task or if it cannot start. Asked again after each fetch.
    pub check: &'a dyn Fn(&str) -> Result<()>,
    pub edit: &'a dyn Fn(&str) -> Result<String>,
    pub why: &'a str,
}

impl Notes<'_> {
    /// Shares a claim on the task with this identity, and nothing else of the note. `path` is the
    /// one in this folder, as of a `sync` just before. The server takes only one push that builds
    /// on the newest commit, so of two agents one is refused. Then this looks at who was first.
    /// The folder changes only if the task is free.
    pub fn claim(&self, path: &str, id: Uuid, claim: &Claim, limit: Duration) -> Result<Seen> {
        let _alone = self.alone(limit)?;
        let git = self.git();
        let code = Code::of_file(path).ok_or("expected the path of a note")?;
        let mine = self.read(path).ok_or("cannot read the note")?;
        let shared = self.code().run(&["config", "remote.origin.url"]).is_ok();
        for _ in 0..TRIES {
            let target = git.id(FREE).ok_or("no notes branch")?;
            if git.id("HEAD").is_some_and(|h| git.has(&h, &target)) {
                // An edit can be in the way. It stays, and so does the older commit.
                let _ = self.show(&target);
            }
            let there = git.tree(&target)?.into_iter().find_map(|(at, blob)| {
                Code::of_file(&at).filter(|c| *c == code)?;
                let text = String::from_utf8(self.blob(&blob)?).ok()?;
                // Another note can have got the same number.
                let same = Header::parse(&text).is_ok_and(|(h, _)| h.id == id);
                same.then_some((at, text))
            });
            let Some((at, old)) = there else {
                (claim.check)(&mine)?;
                self.write(path, (claim.edit)(&mine)?.as_bytes())?;
                return Ok(Seen::Here(format!(
                    "the task itself is not saved yet. undercar save {code} shares both"
                )));
            };
            (claim.check)(&old)?;
            let (new, here) = ((claim.edit)(&old)?, (claim.edit)(&mine)?);
            if let Some(what) = private(&new) {
                return Err(
                    format!("nothing was changed. {path} looks as if it holds {what}").into(),
                );
            }
            if new == old {
                self.write(path, here.as_bytes())?;
                return Ok(match shared {
                    true => Seen::Everyone,
                    false => Seen::Clone,
                });
            }
            if !self.send {
                return self.claim_here(path, &here, claim.why, KEPT.into());
            }
            let failed = trouble_file(self.root).is_some_and(|f| f.exists());
            if shared && failed {
                let why = "the notes could not be fetched";
                return self.claim_here(path, &here, claim.why, later(why, &code));
            }
            let blob = self.store(new.as_bytes())?;
            let tree = git.build(Some(&target), |git| git.put(&at, &blob))?;
            let commit = git.commit(&tree, &[&target], claim.why)?;
            if shared {
                let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
                if let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit)) {
                    if e.late() && self.fetch(limit).is_ok_and(|w| w.is_none()) {
                        continue;
                    }
                    let why = format!("the server refused it or did not answer: {}", e.reason());
                    return self.claim_here(path, &here, claim.why, later(&why, &code));
                }
            }
            if git.run(&["update-ref", FREE, &commit, &target]).is_err() {
                // Where nothing could be locked, another call can have moved it.
                continue;
            }
            self.write(path, here.as_bytes())?;
            if git.id("HEAD").as_ref() == Some(&target) {
                // Only this note differs, so no edit has to be joined with anything.
                git.run(&["reset", "--quiet", &commit])?;
            }
            return Ok(match shared {
                true => Seen::Everyone,
                false => Seen::Clone,
            });
        }
        Err("others kept saving at the same time, so the task was not taken. Try again".into())
    }

    /// Takes a task on this machine. As a commit of its own, the next sync shares it.
    fn claim_here(&self, path: &str, text: &str, why: &str, reason: String) -> Result<Seen> {
        let clean = !self.changed()?.contains_key(path);
        self.write(path, text.as_bytes())?;
        // Other edits of the note are not for sharing yet, and `save` takes all of them together.
        if clean {
            self.record(why, &[path.to_owned()], &BTreeMap::new())?;
            self.hold()?;
        }
        Ok(Seen::Here(reason))
    }
}

fn later(why: &str, code: &Code) -> String {
    format!(
        "{why}. The next undercar sync or session shares it, or undercar save {code} if the note has other edits"
    )
}

/// When a task was given to the branch in `scope`, in seconds and in words, as far as the shared
/// notes tell.
pub fn since(root: &Path, config: &Config, path: &str, scope: &str) -> Option<(u64, String)> {
    config.branch.as_ref()?;
    let path = path.strip_prefix(&format!("{}/", config.notes))?;
    let git = Git {
        folder: root,
        index: None,
    };
    let args = [
        "log",
        "-1",
        "--format=%ct %cr",
        "-S",
        scope,
        FREE,
        "--",
        path,
    ];
    let out = git.run(&args).ok()?;
    let (time, ago) = out.split_once(' ')?;
    Some((time.parse().ok()?, ago.to_owned()))
}
