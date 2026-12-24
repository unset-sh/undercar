//! Which notes were edited here, why each of them changed, and who says so.
use super::*;
use crate::import::lines;

/// The unsaved notes that a session found when it began. Git keeps these per working tree.
const BEGAN: &str = "refs/worktree/undercar-began/";
/// How many seconds they are kept. A session is over by then.
const OVER: u64 = 7 * 24 * 60 * 60;
/// How much of a changed line a person sees.
const WIDTH: usize = 100;

/// One note that was edited here and not saved. A note that moved is one edit.
pub struct Edit {
    pub path: String,
    /// Files that it leaves behind, because it got a new name.
    pub(super) gone: Vec<String>,
    pub title: String,
    /// Whether it changes only with a person's yes.
    pub rule: bool,
    /// Edited before the session of this agent began, so it can be somebody else's draft.
    pub draft: bool,
    pub why: Option<String>,
    /// Whether Undercar can tell why by itself.
    pub(super) plain: bool,
    before: String,
    now: String,
}

/// A changed rule that waits for a yes, on the branch that this working tree made for it.
pub(super) struct Open {
    pub name: String,
    pub tip: String,
    /// The tree that the approved rules would have after a yes. `None` if both changed a line.
    pub tree: Option<String>,
    pub files: BTreeSet<String>,
}

/// How a person or an agent names a note.
pub(super) fn label(path: &str) -> String {
    Code::of_file(path).map_or_else(|| path.to_owned(), |c| c.to_string())
}

impl Edit {
    pub fn label(&self) -> String {
        label(&self.path)
    }

    /// The first line that went and the first that came, and how many more there are.
    pub fn preview(&self) -> String {
        let only = |a: &str, b: &str| -> Vec<String> {
            let there: BTreeSet<_> = b.lines().collect();
            let new = a.lines().filter(|l| !l.trim().is_empty());
            new.filter(|l| !there.contains(l))
                .map(str::to_owned)
                .collect()
        };
        let (went, came) = (only(&self.before, &self.now), only(&self.now, &self.before));
        let mut out = String::new();
        for (sign, all) in [('-', &went), ('+', &came)] {
            if let Some(line) = all.first() {
                let end = line.floor_char_boundary(WIDTH);
                let more = if end < line.len() { " …" } else { "" };
                let _ = writeln!(out, "       {sign} {}{more}", lines(&line[..end]));
            }
        }
        let shown = went.len().min(1) + came.len().min(1);
        match went.len() + came.len() - shown {
            0 => {}
            more => {
                let _ = writeln!(
                    out,
                    "       and {}",
                    report::count(more, "more changed line")
                );
            }
        }
        out
    }
}

/// Shows edits for someone who has to say why. `numbers` lets a person name them.
pub fn table(edits: &[Edit], numbers: bool) -> String {
    let mut out = String::new();
    for (i, edit) in edits.iter().enumerate() {
        let number = match numbers {
            true => format!("{:>3}  ", i + 1),
            false => "  ".into(),
        };
        let rule = if edit.rule { "  [rule]" } else { "" };
        let title = lines(&edit.title);
        let _ = writeln!(out, "{number}{}  {title}{rule}", lines(&edit.label()));
        match &edit.why {
            Some(why) => {
                let _ = writeln!(out, "       reason: {}", lines(why));
            }
            None => out += &edit.preview(),
        }
    }
    out
}

/// Gives each edit the reason that the words after `undercar save` hold for it: notes and then
/// their reason, again and again, and a reason without notes for all others. Edits that got none
/// have no reason afterwards.
pub fn assign(edits: &mut [Edit], words: &[String], folder: &str) -> Result<()> {
    let fail = |why: String| -> Result<()> { Err(format!("nothing was saved. {why}").into()) };
    let inside = format!("{folder}/");
    let (mut named, mut rest) = (Vec::<usize>::new(), None);
    let mut reasons = BTreeMap::<usize, String>::new();
    for word in words {
        let word = word.trim();
        let bare = word.strip_prefix("./").unwrap_or(word);
        let bare = bare.strip_prefix(&inside).unwrap_or(bare);
        let is = |e: &Edit| {
            let at = |p: &String| p == bare || name(p) == bare || label(p) == bare;
            at(&e.path) || e.gone.iter().any(at)
        };
        let found: Vec<_> = (0..edits.len()).filter(|i| is(&edits[*i])).collect();
        if !found.is_empty() {
            if found
                .iter()
                .any(|i| named.contains(i) || reasons.contains_key(i))
            {
                return fail(format!("{bare} is named twice"));
            }
            named.extend(found);
            continue;
        }
        if word.is_empty() {
            return fail("Say why the notes changed".into());
        }
        // A wrong code would otherwise become the reason of every other note.
        let path = !word.contains(char::is_whitespace)
            && (Code::parse(bare).is_some() || bare.contains('/') || bare.ends_with(".md"));
        if path {
            return fail(format!("{bare} is no note with unsaved changes"));
        }
        if !named.is_empty() {
            reasons.extend(named.drain(..).map(|i| (i, word.to_owned())));
        } else if rest.replace(word.to_owned()).is_some() {
            return fail(
                "Two reasons are for all other notes. Name the notes before one of them".into(),
            );
        }
    }
    if let Some(i) = named.first() {
        return fail(format!(
            "Say why {} changed, after its name",
            edits[*i].label()
        ));
    }
    for (i, edit) in edits.iter_mut().enumerate() {
        edit.why = match reasons.remove(&i) {
            None if edit.draft => None,
            None => rest.clone(),
            own => own,
        };
    }
    Ok(())
}

/// What a line that a person typed says: `1 3: reason` is for some, anything else for all.
pub fn answer(line: &str, count: usize) -> std::result::Result<(Vec<usize>, String), String> {
    let line = line.trim();
    if let Some((numbers, why)) = line.split_once(':')
        && numbers.chars().any(|c| c.is_ascii_digit())
        && numbers
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | ','))
    {
        let numbers = numbers.split([' ', ',']).filter(|n| !n.is_empty());
        let mut found = Vec::new();
        for raw in numbers {
            match raw.parse::<usize>() {
                Ok(n) if (1..=count).contains(&n) => found.push(n - 1),
                _ => return Err(format!("There is no {raw} in the list")),
            }
        }
        return match why.trim() {
            "" => Err("The reason is missing after the colon".into()),
            why => Ok((found, why.to_owned())),
        };
    }
    Ok(((0..count).collect(), line.to_owned()))
}

/// A text in which only what Undercar itself changes is the same: citations that follow the
/// code, and links to notes that got a new name.
fn settled(text: &str, moved: &[(String, String)]) -> String {
    let ends = |c: char| c.is_whitespace() || "()[]<>\"'`,".contains(c);
    let word = |raw: &str| {
        let (word, end) = raw.split_at(raw.trim_end_matches(ends).len());
        let digit = |l: &str| l.starts_with(|c: char| c.is_ascii_digit());
        let mut word = match word.split_once("#L") {
            Some((file, lines)) if digit(lines) => file.to_owned(),
            _ => word.to_owned(),
        };
        if let Some((start, rest)) = word.split_once("/blob/")
            && let Some((commit, file)) = rest.split_once('/')
            && commit.len() == 40
        {
            word = format!("{start}/blob/{file}");
        }
        for (old, new) in moved {
            if [old, new].iter().any(|p| name(p) == name(&word)) {
                word = name(new).to_owned();
            } else if let (Some(a), Some(b)) = (Code::of_file(old), Code::of_file(new)) {
                word = word.replace(&a.to_string(), &b.to_string());
            }
        }
        word + end
    };
    text.split_inclusive(ends).map(word).collect()
}

/// The reason of a change that Undercar can tell with certainty. It never guesses that a change
/// is small: "must" and "must not" are as close as a word and its typo.
fn plain(edit: &Edit, was: Option<&str>, moved: &[(String, String)]) -> Option<String> {
    let header = |t: &str| Header::parse(t).ok().map(|(h, _)| h);
    let body = |t: &str| {
        let at = Header::parse(t).map_or(0, |(_, at)| at);
        settled(&t[at..], moved)
    };
    let Some(was) = was else {
        let title = header(&edit.now).map_or_else(|| edit.path.clone(), |h| h.title);
        return Some(format!("New: {title}"));
    };
    // The fields without these.
    let rest = |t: &str, marks: &[&str]| {
        let end = Header::parse(t).map_or(0, |(_, at)| at);
        let lines = t[..end].lines();
        let lines: Vec<_> = lines
            .filter(|l| !marks.iter().any(|m| l.starts_with(m)))
            .collect();
        settled(&lines.join("\n"), moved)
    };
    let same = |marks: &[&str]| {
        body(&edit.before) == body(&edit.now) && rest(&edit.before, marks) == rest(&edit.now, marks)
    };
    if same(&["code:", "was:"]) {
        return Some(match was == edit.path {
            true => "Citations and links follow what they point to".into(),
            false => "A new name for the file".into(),
        });
    }
    let (old, new) = (header(&edit.before)?, header(&edit.now)?);
    if !same(&["code:", "was:", "status:", "archived:", "replaced_by:"]) {
        return None;
    }
    match (old.is_archived(), new.is_archived()) {
        (false, true) => {
            let by = new.replaced_by.map(|c| format!("replaced by {c}"));
            let why = new.archived.and_then(|a| a.reason);
            let why: Vec<_> = why.into_iter().chain(by).collect();
            (!why.is_empty()).then(|| format!("Archived: {}", why.join(", ")))
        }
        (true, false) => Some("Restored from the archive".into()),
        _ => None,
    }
}

impl Notes<'_> {
    /// The changed rules of this working tree that still wait for a yes.
    pub(super) fn open(&self) -> Result<Vec<Open>> {
        let git = self.code();
        let refs = git.run(&["for-each-ref", "--format=%(refname)", MINE])?;
        let base = git.id(RULES);
        let approved = match &base {
            Some(base) => Some(git.run(&["rev-parse", &format!("{base}^{{tree}}")])?),
            None => None,
        };
        let mut out = Vec::new();
        for name in refs.lines() {
            let Some(tip) = git.id(name) else { continue };
            let (from, tree) = match &base {
                Some(base) if git.has(&tip, base) => continue,
                Some(base) => {
                    let (tree, both) = self.merged(&tip, base)?;
                    // Someone may have merged it into one new commit.
                    if approved.as_ref() == Some(&tree) {
                        continue;
                    }
                    let from = git.run(&["merge-base", base, &tip])?;
                    (git.tree(&from)?, both.is_empty().then_some(tree))
                }
                None => (BTreeMap::new(), Some(format!("{tip}^{{tree}}"))),
            };
            let files = git.tree(&tip)?.into_iter();
            let files = files.filter(|(p, id)| from.get(p) != Some(id));
            out.push(Open {
                name: name[MINE.len()..].to_owned(),
                files: files.map(|(p, _)| p).collect(),
                tip,
                tree,
            });
        }
        Ok(out)
    }

    /// Everything that was edited here and not saved, by path.
    pub fn edits(&self) -> Result<Vec<Edit>> {
        if !mounted(self.root, self.config) {
            return Err("there is no notes folder here yet. Run undercar sync".into());
        }
        let git = self.git();
        let (saved, accepted) = (git.tree("HEAD")?, self.rules()?);
        let mut waiting = BTreeMap::new();
        for open in self.open()? {
            let tree = git.tree(&open.tip)?;
            waiting.extend(tree.into_iter().filter(|(p, _)| open.files.contains(p)));
        }
        let (gone, there): (Vec<_>, Vec<_>) = self.changed()?.into_iter().partition(|(_, g)| *g);
        let here = self.rules_on_disk(&self.files()?)?;
        let rules = self.proposed()?.into_iter();
        let rules = rules.filter(|p| waiting.get(p) != here.get(p));
        let free = there.into_iter().map(|(p, _)| p);
        let all: Vec<_> = free
            .map(|p| (p, false))
            .chain(rules.map(|p| (p, true)))
            .collect();

        let drafts = self.drafts();
        let (mut out, mut origins) = (Vec::new(), Vec::new());
        for (path, rule) in all {
            let now = self.read(&path).unwrap_or_default();
            let header = Header::parse(&now).ok().map(|(h, _)| h);
            let was = header.as_ref().map(|h| h.was.clone()).unwrap_or_default();
            let moved = |tree: &BTreeMap<String, String>| {
                let old = |p: &&String| {
                    p.ends_with(".md")
                        && Code::of_file(p).is_some_and(|c| was.contains(&c.to_string()))
                };
                let old = tree.keys().filter(old);
                old.map(|p| (p.clone(), tree[p].clone())).next_back()
            };
            let mut origin = None;
            for tree in [&waiting, &accepted, &saved] {
                if !rule && !std::ptr::eq(tree, &saved) {
                    continue;
                }
                origin = match self.kin(&path, tree)? {
                    None => moved(tree),
                    kin => kin,
                };
                if origin.is_some() {
                    break;
                }
            }
            let left = gone.iter().map(|(p, _)| p).filter(|p| {
                origin.as_ref().is_some_and(|(o, _)| o == *p)
                    || Code::of_file(p).is_some_and(|c| was.contains(&c.to_string()))
            });
            let before = origin.as_ref().and_then(|(_, id)| self.blob(id));
            out.push(Edit {
                gone: left.cloned().collect(),
                title: header.map_or_else(|| name(&path).to_owned(), |h| h.title),
                rule,
                draft: drafts.contains(&path),
                why: None,
                plain: false,
                before: String::from_utf8_lossy(&before.unwrap_or_default()).into_owned(),
                now,
                path,
            });
            origins.push(origin.map(|(p, _)| p));
        }
        let moved = out.iter().zip(&origins);
        let moved = moved.filter_map(|(e, o)| Some((o.clone()?, e.path.clone())));
        let moved: Vec<_> = moved.filter(|(old, new)| old != new).collect();
        for (edit, origin) in out.iter_mut().zip(&origins) {
            edit.why = plain(edit, origin.as_deref(), &moved);
            edit.plain = edit.why.is_some();
        }
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    /// Remembers what is unsaved when an agent begins, because that is not its work.
    pub fn begin(&self, session: &str) -> Result<()> {
        if !mounted(self.root, self.config) {
            return Ok(());
        }
        let git = self.code();
        let format = "--format=%(committerdate:unix) %(refname)";
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?;
        for line in git.run(&["for-each-ref", format, BEGAN])?.lines() {
            let (time, name) = line.split_once(' ').ok_or("expected a ref")?;
            if time.parse().unwrap_or(0) + OVER < now.as_secs() {
                git.run(&["update-ref", "-d", name])?;
            }
        }
        if let Some(tree) = self.unsaved_tree()? {
            let commit = self
                .git()
                .commit(&tree, &["HEAD"], "Unsaved when a session began")?;
            git.run(&["update-ref", &format!("{BEGAN}{}", hash(session)), &commit])?;
        }
        Ok(())
    }

    /// Notes that were unsaved when this agent began and that nobody has saved since.
    fn drafts(&self) -> BTreeSet<String> {
        let find = || self.began(&format!("{BEGAN}{}", hash(crate::log::session()?)));
        find().unwrap_or_default().into_keys().collect()
    }

    /// The files that differ in what a session found from what was saved then.
    fn began(&self, name: &str) -> Option<BTreeMap<String, Option<String>>> {
        let git = self.code();
        let at = git.id(name)?;
        let (then, before) = (git.tree(&at).ok()?, git.tree(&format!("{at}^")).ok()?);
        let edited = then.into_iter().filter(|(p, id)| before.get(p) != Some(id));
        Some(
            edited
                .map(|(p, _)| (p.clone(), before.get(&p).cloned()))
                .collect(),
        )
    }

    /// Forgets that these were drafts, because somebody chose to save them.
    pub(super) fn release(&self, paths: &[String]) -> Result<()> {
        let git = self.code();
        let names = git.run(&["for-each-ref", "--format=%(refname)", BEGAN])?;
        for session in names.lines() {
            let mut all = self.began(session).unwrap_or_default();
            all.retain(|p, _| paths.contains(p));
            if all.is_empty() {
                continue;
            }
            let tree = git.build(Some(session), |git| {
                for (path, before) in &all {
                    match before {
                        Some(id) => git.put(path, id)?,
                        None => drop(git.run(&["update-index", "--force-remove", "--", path])?),
                    }
                }
                Ok(())
            })?;
            let parent = format!("{session}^");
            let commit = git.commit(&tree, &[&parent], "Unsaved when a session began")?;
            git.run(&["update-ref", session, &commit])?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(path: &str) -> Edit {
        Edit {
            path: path.into(),
            gone: Vec::new(),
            title: String::new(),
            rule: false,
            draft: false,
            why: None,
            plain: false,
            before: String::new(),
            now: String::new(),
        }
    }

    fn assigned(words: &[&str]) -> std::result::Result<Vec<Option<String>>, String> {
        let mut edits: Vec<_> = ["110-001-a", "110-002-b", "110-003-c"]
            .map(|n| edit(&format!("00-common/XX-00-03-00-{n}.md")))
            .into();
        edits[2].draft = true;
        let words: Vec<_> = words.iter().map(ToString::to_string).collect();
        assign(&mut edits, &words, "notes").map_err(|e| e.to_string())?;
        Ok(edits.into_iter().map(|e| e.why).collect())
    }

    #[test]
    fn each_note_gets_the_reason_that_follows_it() {
        let some = |s: &str| Some(s.to_owned());
        assert_eq!(
            assigned(&["All"]).unwrap(),
            [some("All"), some("All"), None]
        );
        let both = assigned(&[
            "XX-00-03-00-110-002",
            "notes/00-common/XX-00-03-00-110-003-c.md",
            "The two",
            "The rest",
        ]);
        assert_eq!(
            both.unwrap(),
            [some("The rest"), some("The two"), some("The two")]
        );
        assert_eq!(
            assigned(&["XX-00-03-00-110-001", "Only it"]).unwrap(),
            [some("Only it"), None, None]
        );
        for (words, why) in [
            (&["XX-00-03-00-110-009", "Why"][..], "no note with unsaved"),
            (&["XX-00-03-00-110-001"], "Say why"),
            (&["One", "Two"], "Two reasons"),
            (&[" "], "Say why"),
            (
                &["XX-00-03-00-110-001", "A", "XX-00-03-00-110-001", "B"],
                "twice",
            ),
        ] {
            let error = assigned(words).unwrap_err();
            assert!(error.contains(why), "{error}");
        }
    }

    #[test]
    fn a_person_can_answer_for_some() {
        assert_eq!(answer("1, 3: Why", 3).unwrap(), (vec![0, 2], "Why".into()));
        let all = answer("Faster: 2 of 3 runs", 2).unwrap();
        assert_eq!(all, (vec![0, 1], "Faster: 2 of 3 runs".into()));
        assert!(answer("4: Why", 3).is_err() && answer("1:", 3).is_err());
    }

    #[test]
    fn only_certain_changes_explain_themselves() {
        let text = "See [x](https://github.com/o/r/blob/0123456789012345678901234567890123456789/a.rs#L1-L2) and [y](../00-common/XX-00-03-00-110-001-a.md). It must leak.";
        let old = "00-common/XX-00-03-00-110-001-a.md".to_owned();
        let moved = [(old, "archive/XX-00-03-00-110-001-b.md".to_owned())];
        let follows = text
            .replace("0123456789012345678901234567890123456789", &"a".repeat(40))
            .replace("L1-L2", "L5-L6")
            .replace(
                "../00-common/XX-00-03-00-110-001-a.md",
                "XX-00-03-00-110-001-b.md",
            );
        assert_eq!(settled(text, &moved), settled(&follows, &moved));
        for other in [
            text.replace("must", "must not"),
            text.replace("a.rs", "b.rs"),
        ] {
            assert_ne!(settled(text, &moved), settled(&other, &moved));
        }
    }
}
