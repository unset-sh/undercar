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
    pub code: &'a Code,
    /// Another note can have got the same number.
    pub id: Uuid,
    /// Fails if the task cannot start. The flag says whether the text is the one that others have,
    /// which also tells who works on it. Asked again after each fetch.
    pub check: &'a dyn Fn(&str, bool) -> Result<()>,
    pub edit: &'a dyn Fn(&str) -> Result<String>,
    pub why: &'a str,
}

impl Notes<'_> {
    /// Shares a claim on a task, and nothing else of its note. Needs a `sync` just before. The
    /// server takes only one push that builds on the newest commit, so of two agents one is
    /// refused. Then this looks at who was first. The note here changes only if the task is free.
    /// Without the server nobody can tell whether it is, and then nothing changes either: a claim
    /// that waited here would later meet the one of somebody else. Returns the path in the folder.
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
                self.write(&path, here.as_bytes())?;
                return Ok((Seen::Here(why.into()), path));
            }
            // One that was overwritten refuses the push below.
            let failed = trouble(self.root).is_some_and(|why| !overwritten(&why));
            if shared && failed {
                return Err(unknown("the notes could not be fetched"));
            }
            let blob = self.store(new.as_bytes())?;
            let tree = git.build(Some(&target), |git| git.put(&at, &blob))?;
            let commit = git.commit(&tree, &[&target], claim.why);
            let commit = commit.map_err(|e| {
                format!("the task was not taken, and nothing was changed. Git cannot commit: {e}")
            })?;
            if shared {
                let to = format!("{commit}:refs/heads/{}/notes", self.prefix);
                if let Err(e) = git.bytes(&["push", "--quiet", "origin", &to], Some(limit)) {
                    if e.late() && self.fetch(limit).is_ok_and(|w| w.is_none()) {
                        continue;
                    }
                    let why = format!("the server refused it or did not answer: {}", e.reason());
                    return Err(unknown(&why));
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
}

fn unknown(why: &str) -> Box<dyn std::error::Error> {
    format!("the task was not taken, because {why}. So someone else can have it, and nothing was changed. Run this again once the server answers. If you begin before that, tell the person you work for").into()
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
