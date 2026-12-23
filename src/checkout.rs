//! Commands that name, create and move notes in the current checkout.
//! They edit files, say what they changed and never touch the Git index.
use crate::{
    Result,
    codes::{self, Code, Config},
    git,
    header::Header,
    links::{decode, join},
    report,
    snapshot::Snapshot,
};
use pulldown_cmark::{Event, Parser, Tag};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
};

pub struct Checkout {
    root: PathBuf,
    pub config: Config,
    /// Tracked and new files, without the ones Git ignores.
    files: BTreeSet<String>,
}

struct Note {
    path: String,
    header: Header,
}

fn list(root: &Path) -> Result<BTreeSet<String>> {
    let root_arg = root.to_str().ok_or("expected a UTF-8 path")?;
    let args = ["ls-files", "-z", "-co", "--exclude-standard"];
    let out = git(&[&["-C", root_arg][..], &args].concat())?;
    let names = out.split_terminator('\0').map(str::to_owned);
    // The index still lists a file that was deleted but not committed.
    Ok(names.filter(|p| root.join(p).is_file()).collect())
}

fn name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Links to a fixed commit keep the names that existed there.
fn in_pinned_link(text: &str, at: usize) -> bool {
    let edge = |c: char| c.is_whitespace() || matches!(c, '(' | '<' | '"' | '\'' | '`');
    let word = text[..at].rsplit(edge).next().unwrap_or_default();
    word.starts_with("http")
        && ["/blob/", "/tree/", "/raw/", "/commit/"]
            .iter()
            .any(|mark| {
                word.split_once(mark).is_some_and(|(_, rest)| {
                    rest.bytes().take_while(u8::is_ascii_hexdigit).count() >= 7
                })
            })
}

/// Recorded data describes past runs, so names inside it stay as they were.
fn is_data(path: &str) -> bool {
    matches!(
        path.rsplit_once('.'),
        Some((_, "csv" | "json" | "jsonl" | "lock"))
    )
}

fn rename(text: &str, from: &Code, to: &Code) -> (String, usize) {
    let (mut out, mut end, mut count) = (String::new(), 0, 0);
    for (at, code) in codes::find(text) {
        let line = text[..at].rsplit('\n').next().unwrap_or_default();
        if code != *from || line.starts_with("was:") || in_pinned_link(text, at) {
            continue;
        }
        out += &text[end..at];
        out += &to.to_string();
        end = at + Code::LEN;
        count += 1;
    }
    (out + &text[end..], count)
}

/// The relative link from a folder to a path.
fn relative(folder: &str, path: &str) -> String {
    let from: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    let to: Vec<&str> = path.split('/').collect();
    let same = from.iter().zip(&to).take_while(|(a, b)| a == b).count();
    "../".repeat(from.len() - same) + &to[same..].join("/")
}

fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Replaces `from` where it is a whole path or link target.
fn swap(text: &str, before: &str, from: &str, to: &str) -> String {
    let (mut out, mut end) = (String::new(), 0);
    let find = format!("{before}{from}");
    for (at, _) in text.match_indices(&find) {
        let part = |c: char| c.is_alphanumeric() || matches!(c, '/' | '.' | '-' | '_');
        let mut next = text[at + find.len()..].chars();
        // A dot can end a sentence. Anything longer is another file.
        let longer = match next.next() {
            Some('.') => next.next().is_some_and(char::is_alphanumeric),
            c => c.is_some_and(part),
        };
        let inside = before.is_empty() && text[..at].ends_with(part);
        if at < end || inside || longer {
            continue;
        }
        out += &text[end..at];
        out += before;
        out += to;
        end = at + find.len();
    }
    out + &text[end..]
}

/// Keeps links working when files change folder. `moved` maps old places to new ones.
fn relink(text: &str, path: &str, moved: &BTreeMap<String, String>) -> String {
    let (from, to) = (
        folder_of(path),
        moved.get(path).map_or(path, String::as_str),
    );
    let to = folder_of(to);
    let mut out = text.to_owned();
    if path.ends_with(".md") {
        let mut targets = BTreeSet::new();
        for event in Parser::new_ext(text, pulldown_cmark::Options::all()) {
            if let Event::Start(Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. }) = event {
                let file = dest_url.split(['#', '?']).next().unwrap_or_default();
                if !file.is_empty() && !file.contains(':') && !file.starts_with('/') {
                    targets.insert(file.to_owned());
                }
            }
        }
        for target in targets {
            let Some(leads) = join(path, &decode(&target)) else {
                continue;
            };
            let now = moved.get(&leads).unwrap_or(&leads);
            if (from, now) == (to, &leads) {
                continue;
            }
            let link = relative(to, now).replace('%', "%25").replace(' ', "%20");
            for before in ["](", "](<", "]: ", "]: <"] {
                out = swap(&out, before, &target, &link);
            }
        }
    }
    // Commands and scripts name files from the root.
    for (old, new) in moved.iter().filter(|(old, new)| old != new) {
        out = swap(&out, "", old, new);
    }
    out
}

/// A short file name for a title, without the words that say nothing about its subject.
fn topic(title: &str) -> String {
    const SMALL: &str = " a an and are as at be been by can do does each for from has have how i in is it \
         its may must my of on one or should that the then there these this to was we what when \
         where which who why will with ";
    let lower = title.to_lowercase();
    let words = lower.split(|c: char| !c.is_alphanumeric());
    let all: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    let mut kept = all.clone();
    kept.retain(|w| !SMALL.contains(&format!(" {w} ")));
    let from = if kept.is_empty() { all } else { kept };
    from.into_iter().take(5).collect::<Vec<_>>().join("-")
}

impl Checkout {
    pub fn open() -> Result<Self> {
        let root = PathBuf::from(git(&["rev-parse", "--show-toplevel"])?.trim_end_matches('\n'));
        let raw = fs::read_to_string(root.join(".undercar.toml"))
            .map_err(|e| format!("cannot read .undercar.toml in {}: {e}", root.display()))?;
        Ok(Self {
            config: Config::parse(&raw)?,
            files: list(&root)?,
            root,
        })
    }

    fn read(&self, path: &str) -> Option<String> {
        fs::read_to_string(self.root.join(path)).ok()
    }

    /// Splits the notes from files that look like notes but cannot be read as one.
    fn notes(&self) -> (Vec<Note>, Vec<String>) {
        let (mut notes, mut broken) = (Vec::new(), Vec::new());
        for path in self.files.iter().filter(|p| p.ends_with(".md")) {
            let Some(text) = self.read(path) else {
                continue;
            };
            let declared = text.strip_prefix("---\n").is_some_and(|rest| {
                let mut header = rest.lines().take_while(|l| *l != "---");
                header.any(|l| l.starts_with("ata:"))
            });
            if !declared && Code::of_file(path).is_none() {
                continue;
            }
            match Header::parse(&text) {
                Ok((header, _)) => notes.push(Note {
                    path: path.clone(),
                    header,
                }),
                Err(e) => broken.push(format!("{path}: {e}")),
            }
        }
        (notes, broken)
    }

    /// One above the highest number ever used in Git or in another worktree.
    fn next(&self, component: &str, kind: &'static str) -> Result<Code> {
        let mut paths: Vec<String> = self.files.iter().cloned().collect();
        let history = ["log", "--all", "--no-renames", "--diff-filter=A"];
        let history = git(&[&history[..], &["--format=", "--name-only", "-z"]].concat())?;
        paths.extend(history.split('\0').map(|p| p.trim().to_owned()));
        let trees = git(&["worktree", "list", "--porcelain", "-z"])?;
        for tree in trees
            .split('\0')
            .filter_map(|l| l.strip_prefix("worktree "))
        {
            if Path::new(tree).is_dir() && Path::new(tree) != self.root {
                // A bare main repository has no files to list.
                paths.extend(list(Path::new(tree)).unwrap_or_default());
            }
        }
        if git(&["rev-parse", "--is-shallow-repository"])?.trim() == "true" {
            eprintln!(
                "warning: this clone has no full history, so a deleted note's number could return"
            );
        }
        let mut code = Code {
            product: self.config.product.clone(),
            component: component.into(),
            kind,
            number: 0,
        };
        let used = paths.iter().filter_map(|p| Code::of_file(p));
        let was = self.notes().0.into_iter().flat_map(|n| n.header.was);
        let used = used.chain(was.filter_map(|c| Code::parse(&c)));
        let highest = used
            .filter(|c| c.series() == code.series())
            .map(|c| c.number)
            .max();
        code.number = highest.unwrap_or(0) + 1;
        if code.number > 999 {
            return Err(format!("{} has no numbers left", code.series()).into());
        }
        Ok(code)
    }

    fn target(&self, component: &str, kind: &str) -> Result<&'static str> {
        match self.config.components.get(component) {
            None => Err(format!(
                "unknown component {component:?}. Pick one from {}, or add it to .undercar.toml",
                self.config.codes_path()
            )
            .into()),
            Some(c) if c.status.as_deref() == Some("retired") => {
                Err(format!("component {component} is retired").into())
            }
            Some(_) => codes::type_number(kind).ok_or_else(|| {
                let list = self.config.codes_path();
                format!("unknown type {kind:?}. Use a number or name from {list}").into()
            }),
        }
    }

    fn folder(&self, component: &str) -> Result<String> {
        let folder = self.config.folder(component);
        folder.ok_or_else(|| format!("no folder for component {component}").into())
    }

    /// Pins lines to a commit. The checkout must show the same text as `HEAD` there.
    fn cite(&self, files: &Snapshot, raw: &str) -> Result<(String, String, usize, usize)> {
        let wrong = || format!("expected --cite PATH:START-END or PATH#function, got {raw:?}");
        let named = raw
            .rsplit_once('#')
            .and_then(|(path, name)| Some((path, self.read(path)?, name)));
        let found;
        let raw = match named {
            Some((path, text, name)) => {
                let ((start, end), _) = report::function(path, &text, name)?;
                found = format!("{path}:{start}-{end}");
                &found
            }
            None => raw,
        };
        let (path, range) = raw.rsplit_once(':').ok_or_else(wrong)?;
        let (start, end) = range.split_once('-').unwrap_or((range, range));
        let (start, end): (usize, usize) = (
            start.parse().map_err(|_| wrong())?,
            end.parse().map_err(|_| wrong())?,
        );
        if !self.files.contains(path) {
            return Err(format!("no file {path:?} in this checkout").into());
        }
        let committed = git(&["cat-file", "blob", &format!("HEAD:{path}")]).map_err(|e| match e
            .to_string()
        {
            old if old.contains("too old") => old,
            _ => format!("{path} is not committed yet, so it cannot be cited"),
        })?;
        let lines = |text: &str| -> Vec<String> {
            let lines = text.lines().skip(start.max(1) - 1);
            lines
                .take((end + 1).saturating_sub(start))
                .map(str::to_owned)
                .collect()
        };
        let cited = lines(&committed);
        if start == 0 || start > end || cited.len() != end - start + 1 {
            return Err(format!("{path} has no lines {start}-{end} at HEAD").into());
        }
        if self.read(path).map(|now| lines(&now)).as_ref() != Some(&cited) {
            return Err(format!(
                "{path}:{start}-{end} differs from HEAD. Commit it before citing it"
            )
            .into());
        }
        let cited: Vec<_> = cited.iter().map(String::as_str).collect();
        let commit = files.commit_with(path, (start, end), &cited);
        let commit = commit.ok_or_else(|| format!("cannot read {path} at HEAD"))?;
        Ok((commit, path.to_owned(), start, end))
    }

    /// Whether the repository has ast-grep rules of its own.
    pub fn has_rules(&self) -> bool {
        self.files.contains("sgconfig.yml")
    }

    /// Creates a proposed note and returns its code and path.
    pub fn create(
        &self,
        component: &str,
        kind: &str,
        title: &str,
        related: &[&str],
        cites: &[&str],
    ) -> Result<(Code, String)> {
        let kind = self.target(component, kind)?;
        let title = title.trim();
        let topic = topic(title);
        if topic.is_empty() || title.chars().any(char::is_control) {
            return Err("expected a title on one line".into());
        }
        let known: BTreeSet<_> = self.notes().0.into_iter().map(|n| n.header.ata).collect();
        if let Some(missing) = related.iter().find(|c| !known.contains(**c)) {
            return Err(format!("no note has the code {missing:?}").into());
        }
        let mut refs = String::new();
        if !cites.is_empty() {
            let files = Snapshot::worktree()?;
            refs += "code_refs:\n";
            for (i, raw) in cites.iter().enumerate() {
                let (commit, path, start, end) = self.cite(&files, raw)?;
                refs += &format!(
                    "  - id: S{}\n    repository: {}\n    revision: \"{}\"\n    path: {}\n    lines: [{start}, {end}]\n",
                    i + 1,
                    self.config.name,
                    commit,
                    serde_json::to_string(&path)?
                );
            }
        }
        if !related.is_empty() {
            refs = format!("related: [{}]\n{refs}", related.join(", "));
        }
        let code = self.next(component, kind)?;
        let template = codes::TYPES.iter().find(|t| t.number == kind);
        // The first two paragraphs name the template and explain it to people.
        let body = template
            .and_then(|t| t.template.splitn(3, "\n\n").nth(2))
            .unwrap_or("Write the answer first.\n");
        let text = format!(
            "---\nid: {}\nata: {code}\ntitle: {}\nstatus: proposed\nscope: {}\n{refs}---\n\n# {title}\n\n{body}",
            uuid::Uuid::now_v7(),
            // A JSON string is a quoted YAML scalar, so punctuation is safe.
            serde_json::to_string(title)?,
            self.config.name,
        );
        Header::parse(&text)?;
        let path = format!("{}/{code}-{topic}.md", self.folder(component)?);
        let file = self.root.join(&path);
        fs::create_dir_all(file.parent().ok_or("expected a notes directory")?)?;
        fs::File::create_new(file)?.write_all(text.as_bytes())?;
        Ok((code, path))
    }

    /// Gives a note a new code, renames its files and updates every mention. Returns a report.
    pub fn relocate(&self, from: &str, component: &str, kind: Option<&str>) -> Result<String> {
        let old = Code::parse(from).ok_or_else(|| format!("{from:?} is not a code"))?;
        let notes = self.notes().0;
        let mut found = notes.iter().filter(|n| n.header.ata == from);
        let note = found
            .next()
            .ok_or_else(|| format!("no note has the code {from}"))?;
        if found.next().is_some() {
            return Err(format!("two notes have the code {from}, so its links are unclear").into());
        }
        let kind = self.target(component, kind.unwrap_or(old.kind))?;
        if old.component == component && old.kind == kind {
            return Err(format!("{from} is already there").into());
        }
        let new = self.next(component, kind)?;
        let folder = self.folder(component)?;
        let mut renames = Vec::new();
        for path in &self.files {
            if Code::of_file(path).as_ref() == Some(&old) {
                let to = format!("{folder}/{new}{}", &name(path)[Code::LEN..]);
                if self.root.join(&to).exists() {
                    return Err(format!("{to} already exists").into());
                }
                renames.push((path, to));
            }
        }
        // Mentions get the new code first, so links are followed by the new names.
        let places = renames.iter().map(|(path, to)| {
            let folder = &path[..path.len() - name(path).len()];
            (format!("{folder}{}", name(to)), to.clone())
        });
        let moved: BTreeMap<String, String> = places.collect();
        let mut report = format!("{old} is now {new}\n");
        // Work everything out before the first write.
        let mut edits: BTreeMap<&str, String> = BTreeMap::new();
        for path in &self.files {
            let Some(text) = self.read(path) else {
                continue;
            };
            let (mut changed, count) = rename(&text, &old, &new);
            if !is_data(path) {
                let mine = renames.iter().find(|(from, _)| *from == path);
                let mine = mine.map(|(from, to)| {
                    let folder = &from[..from.len() - name(from).len()];
                    format!("{folder}{}", name(to))
                });
                changed = relink(&changed, mine.as_ref().unwrap_or(path), &moved);
            }
            if *path == note.path {
                let was: Vec<_> = note.header.was.iter().map(String::as_str).collect();
                let was = format!("was: [{}]", [&was[..], &[from]].concat().join(", "));
                let mut open = true;
                let lines = changed.split_inclusive('\n').enumerate();
                changed = lines.fold(String::new(), |mut out, (i, line)| {
                    open &= i == 0 || line.trim_end() != "---";
                    if !(open && line.starts_with("was:")) {
                        out += line;
                    }
                    if open && line.starts_with("ata:") {
                        out += &format!("{was}\n");
                    }
                    out
                });
                let (header, _) = Header::parse(&changed)?;
                if header.ata != new.to_string() || !header.was.iter().any(|c| c == from) {
                    return Err("could not edit the note's header".into());
                }
            } else if changed == text || (is_data(path) && count == 0) {
                continue;
            } else if is_data(path) {
                report += &format!("kept     {path}: {count} in recorded data\n");
                continue;
            }
            report += &format!("updated  {path}: {count}\n");
            edits.insert(path, changed);
        }
        for (path, to) in &renames {
            report += &format!("renamed  {path} to {to}\n");
        }
        for (path, text) in edits {
            fs::write(self.root.join(path), text)?;
        }
        fs::create_dir_all(self.root.join(folder))?;
        for (path, to) in renames {
            fs::rename(self.root.join(path), self.root.join(to))?;
        }
        Ok(report)
    }

    /// Rewrites the status line of a note, and drops an earlier `archived` line.
    fn set_status(&self, code: &str, lines: impl Fn(&Header) -> Result<String>) -> Result<String> {
        let notes = self.notes().0;
        let found: Vec<_> = notes.iter().filter(|n| n.header.ata == code).collect();
        let note = match found[..] {
            [note] => note,
            [] => return Err(format!("no note has the code {code}").into()),
            _ => return Err(format!("two notes have the code {code}").into()),
        };
        let new = lines(&note.header)?;
        let text = self.read(&note.path).ok_or("cannot read the note")?;
        let mut open = true;
        let mut out = String::new();
        for (i, line) in text.split_inclusive('\n').enumerate() {
            open &= i == 0 || line.trim_end() != "---";
            match open {
                true if line.starts_with("status:") => out += &new,
                true if line.starts_with("archived:") => {}
                _ => out += line,
            }
        }
        let (header, _) = Header::parse(&out)?;
        if !new.starts_with(&format!("status: {}\n", header.status)) {
            return Err(format!("cannot edit the header of {}", note.path).into());
        }
        fs::write(self.root.join(&note.path), out)?;
        Ok(format!(
            "{code} is now {}, in {}\n",
            header.status, note.path
        ))
    }

    /// `list` leaves a historical note out, and says that it did. Links to it keep working.
    pub fn archive(&self, code: &str, reason: Option<&str>) -> Result<String> {
        self.set_status(code, |header| {
            let from = header.status.as_str();
            if !matches!(from, "current" | "proposed") {
                return Err(format!("{code} is already {from}").into());
            }
            let reason = match reason {
                // A JSON string is a quoted YAML scalar, so punctuation is safe.
                Some(why) => format!(", reason: {}", serde_json::to_string(why.trim())?),
                None => String::new(),
            };
            Ok(format!(
                "status: historical\narchived: {{from: {from}{reason}}}\n"
            ))
        })
    }

    pub fn restore(&self, code: &str) -> Result<String> {
        self.set_status(code, |header| match &header.archived {
            Some(a) if header.status == "historical" => Ok(format!("status: {}\n", a.from)),
            _ => Err(format!(
                "{code} was not put away with undercar archive. Change its status by hand"
            )
            .into()),
        })
    }

    /// The title and first sentences of a note that waits for a person's yes.
    pub fn waiting(&self, code: &str) -> Result<String> {
        let notes = self.notes().0;
        let note = notes.iter().find(|n| n.header.ata == code);
        let note = note.ok_or_else(|| format!("no note has the code {code}"))?;
        let (h, path) = (&note.header, &note.path);
        if h.status != "proposed" {
            return Err(format!("{code} is {}, so it waits for no approval", h.status).into());
        }
        let lead = report::lead(&self.read(path).unwrap_or_default(), 2 * report::LEAD);
        let lead = lead.unwrap_or_default();
        Ok(format!("{code} {}\n  {path}\n\n{lead}\n", h.title))
    }

    pub fn approve(&self, code: &str) -> Result<String> {
        self.waiting(code)?;
        self.set_status(code, |_| Ok("status: current\n".into()))
    }

    /// Writes the list of topics if the settings have changed. Returns its path then.
    pub fn update_codes(&self) -> Result<Option<String>> {
        let at = self.config.codes_path();
        let list = self.config.list();
        if self.read(&at).as_ref() == Some(&list) {
            return Ok(None);
        }
        let path = self.root.join(&at);
        fs::create_dir_all(path.parent().ok_or("expected a notes directory")?)?;
        fs::write(path, list)?;
        Ok(Some(at))
    }
}
