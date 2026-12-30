//! Commands that name, create and move notes in the current checkout.
//! They edit files, say what they changed and never touch the Git index. Only `start` also tells
//! others, because two agents could take the same task otherwise.
use crate::{
    Result,
    branch::{self, Claim, Notes, Seen},
    codes::{self, Code, Config},
    git,
    header::{Header, declared},
    links::{decode, join, matching},
    log,
    need::{self, Scope},
    others::{Left, Others},
    report, sync, tasks,
};
use pulldown_cmark::{Event, Parser, Tag};
use std::{
    cell::RefCell,
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Write,
    path::{Path, PathBuf},
    time::Duration,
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

fn one<'a>(notes: &'a [Note], code: &str) -> Result<&'a Note> {
    let found: Vec<_> = notes.iter().filter(|n| n.header.code == code).collect();
    match found[..] {
        [note] => Ok(note),
        [] => Err(format!("no note has the code {code}").into()),
        _ => Err(format!("two notes have the code {code}").into()),
    }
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

pub(crate) fn rename(text: &str, from: &Code, to: &Code) -> (String, usize) {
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

/// The most words that a file name has after its code.
const WORDS: usize = 4;

/// The chosen words of a file name.
fn chosen(name: &str) -> Result<String> {
    let lower = name.to_lowercase();
    let words = lower.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).collect();
    match words.len() {
        1..=WORDS => Ok(words.join("-")),
        _ => Err(format!("expected a name of at most {WORDS} words, not {name:?}").into()),
    }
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
    from.into_iter().take(WORDS).collect::<Vec<_>>().join("-")
}

/// What `undercar new` was asked for.
#[derive(Default)]
pub struct New<'a> {
    pub component: &'a str,
    pub kind: &'a str,
    pub title: &'a str,
    /// The words of the file name. Without them, the title gives them.
    pub name: Option<&'a str>,
    pub files: Vec<&'a str>,
    pub based_on: Vec<&'a str>,
    /// Empty for whoever runs this.
    pub by: Vec<&'a str>,
    /// Whether it holds the need behind the branch that is checked out.
    pub branch: bool,
    /// What has to be true at the end of a task.
    pub done_when: Vec<&'a str>,
    /// The link of an issue that has more about a task.
    pub issue: Option<&'a str>,
}

/// Puts these fields and the title into a template. A field that the template lacks comes last.
fn fill(template: &str, title: &str, fields: &[(&str, String)]) -> Option<String> {
    let text = fields
        .iter()
        .fold(template.to_owned(), |text, (name, value)| {
            set(&text, name, value)
        });
    let (head, body) = text.strip_prefix("---\n")?.split_once("\n---\n")?;
    let body = body.trim_start();
    // The heading of a template is empty.
    let body = body.strip_prefix('#').and_then(|b| b.split_once('\n'));
    let body = body.filter(|(rest, _)| rest.trim().is_empty())?.1;
    Some(format!("---\n{head}\n---\n\n# {title}\n{body}"))
}

/// Whether a line of a header goes on with the field above it, such as an item of its list.
fn goes_on(line: &str) -> bool {
    let named = line.split_once(':').is_some_and(|(name, _)| {
        let name = name.trim_matches(['"', '\'']);
        !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '_')
    });
    !named && !line.starts_with('#')
}

/// Gives a field of a header one line with this value, in place of all that it had.
fn set(text: &str, name: &str, value: &str) -> String {
    let end = match text.split_inclusive('\n').next() {
        Some(first) if first.ends_with("\r\n") => "\r\n",
        _ => "\n",
    };
    let line = format!("{name}: {value}{end}");
    let own = |l: &str| {
        l.split_once(':')
            .is_some_and(|(n, _)| n.trim_matches(['"', '\'']) == name)
    };
    let (mut out, mut open, mut inside, mut there) = (String::new(), true, false, false);
    for (i, old) in text.split_inclusive('\n').enumerate() {
        if open && i > 0 && old.trim_end() == "---" {
            open = false;
            if !there {
                out += &line;
            }
        }
        if open && own(old) {
            (inside, there) = (true, true);
            out += &line;
            continue;
        }
        inside &= open && goes_on(old);
        if !inside {
            out += old;
        }
    }
    out
}

/// A template without its questions and with this list, so that nobody has to edit the task that
/// is made from it. What else a repository wrote into its own template stays. `fields` are those
/// that get a value later.
fn complete(template: &str, fields: &[(&str, String)], list: &str) -> Option<String> {
    let (head, body) = template.strip_prefix("---\n")?.split_once("\n---\n")?;
    let head: Vec<_> = head
        .lines()
        .map(|l| match l.split_once(" #") {
            Some((before, _)) if !before.contains(['"', '\'']) => before,
            _ => l,
        })
        .collect();
    let mut out = String::from("---\n");
    for (i, line) in head.iter().enumerate() {
        let empty = line.strip_suffix(':').or(line.strip_suffix(": []"));
        let more = head.get(i + 1).is_some_and(|l| goes_on(l));
        if more || empty.is_none_or(|name| fields.iter().any(|(f, _)| *f == name)) {
            out += &format!("{line}\n");
        }
    }
    out += "---\n";
    let (mut rest, mut text) = (body, String::new());
    while let Some((before, comment)) = rest.split_once("<!--") {
        text += before;
        // Marks the line, so that an item of which nothing is left can go.
        text.push('\0');
        rest = comment.split_once("-->")?.1;
    }
    text += rest;
    let (mut placed, mut after) = (false, false);
    for line in text.lines() {
        let left = line.replace('\0', "");
        let bare = left.trim().trim_start_matches(['-', '*']).trim();
        if line.contains('\0') && matches!(bare, "" | "[ ]") {
            continue;
        }
        let empty = left.trim().is_empty();
        if after && empty {
            continue;
        }
        // Other items of the template belong to the same list.
        if after && !left.starts_with(['-', '*']) {
            out.push('\n');
        }
        after = false;
        // Two empty lines in a row are left where a question stood between them.
        if !(empty && out.ends_with("\n\n")) {
            out += &format!("{left}\n");
        }
        if !placed && left.trim() == "**Done when:**" {
            (placed, after) = (true, true);
            out += &format!("\n{list}");
        }
    }
    let out = out.trim_end();
    Some(match placed {
        true => format!("{out}\n"),
        false => format!("{out}\n\n**Done when:**\n\n{list}"),
    })
}

impl Checkout {
    pub fn open() -> Result<Self> {
        let root = PathBuf::from(git(&["rev-parse", "--show-toplevel"])?.trim_end_matches('\n'));
        let raw = fs::read_to_string(root.join(".undercar.toml"))
            .map_err(|e| format!("cannot read .undercar.toml in {}: {e}", root.display()))?;
        let config = Config::parse(&raw)?;
        let mut files = list(&root)?;
        if config.branch.is_some() {
            if !crate::branch::mounted(&root, &config) {
                return Err("the notes are not here yet. Run undercar sync".into());
            }
            let inside = format!("{}/", config.notes);
            let notes = list(&root.join(&config.notes))?;
            files.retain(|p| !p.starts_with(&inside));
            files.extend(notes.into_iter().map(|p| format!("{inside}{p}")));
        }
        Ok(Self {
            config,
            files,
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
            if self.config.is_template(path) {
                continue;
            }
            let Some(text) = self.read(path) else {
                continue;
            };
            if !declared(&text) && Code::of_file(path).is_none() {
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
        let used = paths.iter().filter_map(|p| branch::code_of(p));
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
            Some(_) => {
                let number = codes::type_number(kind).ok_or_else(|| {
                    let list = self.config.codes_path();
                    format!("unknown type {kind:?}. Use a number or name from {list}")
                })?;
                match codes::retired(number) {
                    Some(why) => Err(why.into()),
                    None => Ok(number),
                }
            }
        }
    }

    fn folder(&self, component: &str) -> Result<String> {
        let folder = self.config.folder(component);
        folder.ok_or_else(|| format!("no folder for component {component}").into())
    }

    /// Checks a place for `files`: a path, a folder, a pattern or `PATH#function`.
    fn place(&self, raw: &str) -> Result<()> {
        if let Some((path, name)) = raw.rsplit_once('#') {
            let text = self.read(path).ok_or_else(|| format!("no file {path:?}"))?;
            report::function(path, &text, name)?;
        } else if matching(raw, self.files.iter().map(String::as_str)).is_empty() {
            return Err(format!("no file {raw:?} in this checkout").into());
        }
        Ok(())
    }

    /// Whether the repository has ast-grep rules of its own.
    pub fn has_rules(&self) -> bool {
        self.files.contains("sgconfig.yml")
    }

    /// Creates a note from the template of its type and returns its code and path.
    pub fn create(&self, note: &New) -> Result<(Code, String)> {
        let kind = self.target(note.component, note.kind)?;
        let title = note.title.trim();
        let topic = match note.name {
            Some(name) => chosen(name)?,
            None => topic(title),
        };
        if topic.is_empty() || title.chars().any(char::is_control) {
            return Err("expected a title on one line".into());
        }
        let known: BTreeSet<_> = self.notes().0.into_iter().map(|n| n.header.code).collect();
        if let Some(missing) = note.based_on.iter().find(|c| !known.contains(**c)) {
            return Err(format!("no note has the code {missing:?}").into());
        }
        for file in &note.files {
            self.place(file)?;
        }
        let mut by = note.by.clone();
        let person;
        if by.is_empty() {
            person = match log::session() {
                Some(_) => "agent".to_owned(),
                // Git, too, takes the variable before the setting.
                None => std::env::var("GIT_AUTHOR_NAME")
                    .or_else(|_| git(&["config", "user.name"]))
                    .map_err(|_| "Git does not know your name. Add --by NAME")?,
            };
            by.push(person.trim());
        }
        let code = self.next(note.component, kind)?;
        let own = codes::TYPES.iter().find(|t| t.number == kind);
        let own = own.ok_or("this type has no template")?;
        let path = self.config.template_path(own);
        let template = self.read(&path);
        let mut template = template.as_deref().unwrap_or(own.template);
        // A JSON value is also YAML, so punctuation is safe.
        let mut fields = vec![
            ("id", uuid::Uuid::now_v7().to_string()),
            ("code", code.to_string()),
            ("title", serde_json::to_string(title)?),
            (
                "by",
                match by[..] {
                    [one] => serde_json::to_string(one)?,
                    _ => serde_json::to_string(&by)?,
                },
            ),
        ];
        if !note.files.is_empty() {
            fields.push(("files", serde_json::to_string(&note.files)?));
        }
        if !note.based_on.is_empty() {
            fields.push(("based_on", format!("[{}]", note.based_on.join(", "))));
        }
        if note.branch {
            if kind != need::KIND {
                return Err("only a task can be about a branch".into());
            }
            fields.push(("scope", serde_json::to_string(&self.scope("")?)?));
            template = need::TEMPLATE;
        }
        let mut list = String::new();
        if kind == need::KIND {
            // What a person asked for may start.
            if by.iter().any(|b| *b != "agent") {
                fields.push(("status", "current".into()));
            }
            if let Some(issue) = note.issue {
                fields.push(("issue", serde_json::to_string(issue.trim())?));
            }
            for one in &note.done_when {
                let one = one.trim();
                if one.is_empty() || one.chars().any(char::is_control) {
                    return Err("each --done-when takes one line".into());
                }
                list += &format!("- [ ] {one}\n");
            }
        } else if note.issue.is_some() || !note.done_when.is_empty() {
            return Err("only a task takes --done-when and --issue".into());
        }
        let filled = match (list.is_empty(), note.branch) {
            (true, _) => fill(template, title, &fields),
            // Its other questions wait for an answer.
            (_, true) => fill(template, title, &fields)
                .map(|t| format!("{}\n\n**Done when:**\n\n{list}", t.trim_end())),
            _ => complete(template, &fields, &list).and_then(|t| fill(&t, title, &fields)),
        };
        let text = filled
            .filter(|t| Header::parse(t).is_ok_and(|(h, _)| h.code == code.to_string()))
            .ok_or_else(|| {
                format!("{path} is no template that a note can be made from. Undercar's own comes back if you delete it and run undercar upgrade")
            })?;
        let path = format!("{}/{code}-{topic}.md", self.folder(note.component)?);
        let file = self.root.join(&path);
        fs::create_dir_all(file.parent().ok_or("expected a notes directory")?)?;
        fs::File::create_new(file)?.write_all(text.as_bytes())?;
        Ok((code, path))
    }

    /// The scope that names the branch that is checked out. A branch has one task, not counting the
    /// one with the code `own`.
    fn scope(&self, own: &str) -> Result<String> {
        let branch = git(&["branch", "--show-current"])?;
        let branch = branch.trim();
        if branch.is_empty() {
            return Err("no branch is checked out".into());
        }
        let main = need::main_branch(&self.root);
        if main.as_deref() == Some(branch) {
            return Err(format!("{branch} is the main branch, and a record is for the work on another one. A text for the whole repository is a guide").into());
        }
        let scope = format!("{}@{branch}", self.config.name);
        Scope::parse(&scope)?;
        let notes = self.notes().0;
        let mut notes = notes.iter().filter(|n| n.header.code != own);
        match notes.find(|n| need::names(&n.header, &self.config.name, branch)) {
            Some(old) => Err(format!("{} is the record of this branch already", old.path).into()),
            None => Ok(scope),
        }
    }

    /// The branches that have a task, as far as was known here before anything is fetched. A
    /// person who said that a task was given up can only have meant one of them.
    pub fn holders(&self, code: &str) -> Result<Vec<String>> {
        if self.config.branch.is_some() {
            let Some(code) = Code::parse(code) else {
                return Ok(Vec::new());
            };
            return Notes::new(&self.root, &self.config)?.holders(&code);
        }
        let notes = self.notes().0.into_iter();
        let notes = notes.filter(|n| n.header.code == code);
        Ok(notes.filter_map(|n| n.header.scope).collect())
    }

    /// Writes down that a task is worked on here, and tells the others at once if the notes have a
    /// branch of their own. `by` is a person who said that it may start. The task may be taken
    /// from those in `given_up`.
    pub fn start(
        &self,
        code: &str,
        by: Option<&str>,
        given_up: &[String],
        limit: Duration,
    ) -> Result<String> {
        let notes = self.notes().0;
        let note = one(&notes, code)?;
        let parsed = Code::parse(code).filter(|c| c.kind == need::KIND);
        let parsed = parsed.ok_or_else(|| format!("{code} is no task"))?;
        if by == Some("agent") {
            return Err("only a person can say that a suggested task may start".into());
        }
        let scope = self.scope(code)?;
        let from = RefCell::new(BTreeSet::new());
        let check = |text: &str, shared: bool| -> Result<()> {
            let (h, _) = Header::parse(text)?;
            if h.is_archived() {
                return Err(
                    format!("{code} is put away. undercar restore {code} brings it back").into(),
                );
            }
            if h.status == "proposed" && by.is_none() {
                return Err(format!("{code} is only a suggestion so far. If a person said yes to it, add --by with their name, or owner").into());
            }
            let Some(old) = h.scope.as_deref().filter(|s| *s != scope && shared) else {
                return Ok(());
            };
            let branch = Scope::parse(old)?.branch.unwrap_or(old);
            if given_up.iter().any(|g| g == old) {
                from.borrow_mut().insert(tasks::name(branch));
                return Ok(());
            }
            let others = Others::new(&self.root);
            let taken = branch::taken(&self.root, &self.config);
            // One that is not here may be new and not pushed yet.
            match tasks::branch_state(others.as_ref(), branch, taken.get(code)) {
                (Some(Left::Merged), _) => Ok(()),
                (_, state) => Err(format!("{code} is worked on at the branch {}, {state}. Nothing was changed. Take other work, or ask the person you work for whether that was given up. undercar task start --help says how to take it over then", tasks::name(branch)).into()),
            }
        };
        let edit = |text: &str| self.claimed(text, &note.path, &scope, by);
        let (seen, path) = match self.config.branch {
            Some(_) => {
                let claim = Claim {
                    code: &parsed,
                    id: note.header.id,
                    check: &check,
                    edit: &edit,
                    why: &format!("Start {code}"),
                };
                let notes = Notes::new(&self.root, &self.config)?;
                let (seen, path) = notes.claim(&claim, limit)?;
                let seen = match seen {
                    Seen::Everyone => ". Others can see it\n".into(),
                    Seen::Clone => {
                        ". Every folder of this repository on this machine can see it\n".into()
                    }
                    Seen::Here(why) => format!(
                        "\nTaken on this machine only, and others can't see it yet: {why}\n"
                    ),
                };
                (seen, format!("{}/{path}", self.config.notes))
            }
            None => {
                let text = self.read(&note.path).ok_or("cannot read the note")?;
                check(&text, true)?;
                fs::write(self.root.join(&note.path), edit(&text)?)?;
                let seen = ". Others see it once you commit and push that\n";
                (seen.into(), note.path.clone())
            }
        };
        let from: Vec<_> = from.take().into_iter().collect();
        let from = match from.is_empty() {
            true => String::new(),
            false => format!(", taken from the branch {}", from.join(" and ")),
        };
        Ok(format!(
            "{code} is worked on here now, in {path}{from}{seen}"
        ))
    }

    /// The text of a task that the branch in `scope` has, and that a person agreed to.
    fn claimed(&self, old: &str, path: &str, scope: &str, by: Option<&str>) -> Result<String> {
        let (h, _) = Header::parse(old)?;
        let mut all = h.by();
        let mut text = match h.scope.as_deref() == Some(scope) {
            true => old.to_owned(),
            false => set(old, "scope", &serde_json::to_string(scope)?),
        };
        if let Some(by) = by {
            if !all.contains(&by) {
                all.push(by);
                text = set(&text, "by", &serde_json::to_string(&all)?);
            }
            if h.status != "current" {
                text = set(&text, "status", "current");
            }
        }
        let good = |(new, _): (Header, usize)| {
            // Whatever way the header was written, nothing else may be lost.
            new.scope.as_deref() == Some(scope)
                && new.by() == all
                && (new.id, &new.code, &new.title) == (h.id, &h.code, &h.title)
                && (&new.files, &new.based_on, &new.issue) == (&h.files, &h.based_on, &h.issue)
        };
        if !Header::parse(&text).is_ok_and(good) {
            return Err(format!(
                "cannot edit the header of {path}. Set scope: {scope:?} in it by hand, and status: current with the person under by if they said yes"
            )
            .into());
        }
        Ok(text)
    }

    /// Brings the newest notes before a command that depends on what others did. Returns what is
    /// wrong, if something is.
    pub fn refresh(&self, limit: Duration) -> Result<Option<String>> {
        if self.config.branch.is_none() {
            return Ok(None);
        }
        match sync::mode(&self.root, Some(&self.config), "notes") {
            Ok(sync::Mode::Off) => return Ok(None),
            Ok(_) => {}
            Err(e) => return Ok(Some(format!("The notes were not fetched, because {e}\n"))),
        }
        let done = Notes::new(&self.root, &self.config)?.sync(limit)?;
        Ok((!done.good).then_some(done.text))
    }

    /// Puts a task away as done at a commit, with what showed it.
    pub(crate) fn done(&self, code: &str, commit: &str, why: &str) -> Result<String> {
        self.set_status(code, |header| {
            Ok(format!(
                "status: archived\narchived: {{from: {}, done: {}, reason: {}}}\n",
                header.status,
                serde_json::to_string(commit)?,
                serde_json::to_string(why)?
            ))
        })
    }

    /// Gives a note a new code, renames its files and updates every mention. Returns a report.
    pub fn relocate(&self, from: &str, component: &str, kind: Option<&str>) -> Result<String> {
        let old = Code::parse(from).ok_or_else(|| format!("{from:?} is not a code"))?;
        let notes = self.notes().0;
        let mut found = notes.iter().filter(|n| n.header.code == from);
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
        let folder = match note.header.is_archived() {
            true => self.config.archive(),
            false => self.folder(component)?,
        };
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
                    if open && (line.starts_with("code:") || line.starts_with("ata:")) {
                        out += &format!("{was}\n");
                    }
                    out
                });
                let (header, _) = Header::parse(&changed)?;
                if header.code != new.to_string() || !header.was.iter().any(|c| c == from) {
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

    /// Rewrites the status line of a note, and drops the lines that `archive` added. Archived notes
    /// have a folder of their own. Only the note itself changes, because links to it follow its
    /// code, and a rule that links to it would need a person's yes for each edit.
    fn set_status(&self, code: &str, lines: impl Fn(&Header) -> Result<String>) -> Result<String> {
        let notes = self.notes().0;
        let note = one(&notes, code)?;
        let new = lines(&note.header)?;
        let text = self.read(&note.path).ok_or("cannot read the note")?;
        let mut open = true;
        let mut out = String::new();
        for (i, line) in text.split_inclusive('\n').enumerate() {
            open &= i == 0 || line.trim_end() != "---";
            match open {
                true if line.starts_with("status:") => out += &new,
                true if line.starts_with("archived:") || line.starts_with("replaced_by:") => {}
                _ => out += line,
            }
        }
        let (header, _) = Header::parse(&out)?;
        if !new.starts_with(&format!("status: {}\n", header.status)) {
            return Err(format!("cannot edit the header of {}", note.path).into());
        }
        let own = Code::parse(code).ok_or_else(|| format!("{code:?} is not a code"))?;
        let folder = match header.is_archived() {
            true => self.config.archive(),
            false => self.folder(&own.component)?,
        };
        let inside = format!("{}/", self.config.notes);
        let files = self.files.iter().filter(|p| p.starts_with(&inside));
        let files = files.filter(|p| Code::of_file(p).as_ref() == Some(&own));
        let moved = files.map(|p| (p.clone(), format!("{folder}/{}", name(p))));
        let moved: BTreeMap<_, _> = moved.filter(|(from, to)| from != to).collect();
        if let Some(to) = moved.values().find(|to| self.root.join(to).exists()) {
            return Err(format!("{to} already exists").into());
        }
        fs::write(self.root.join(&note.path), relink(&out, &note.path, &moved))?;
        fs::create_dir_all(self.root.join(folder))?;
        for (from, to) in &moved {
            fs::rename(self.root.join(from), self.root.join(to))?;
            // Fails, as it should, while the folder holds something else.
            let _ = fs::remove_dir(self.root.join(folder_of(from)));
        }
        let path = moved.get(&note.path).unwrap_or(&note.path);
        Ok(format!("{code} is now {}, in {path}\n", header.status))
    }

    /// Search leaves an archived note out, and says that it did. Links to it keep working.
    pub fn archive(
        &self,
        code: &str,
        reason: Option<&str>,
        replaced_by: Option<&str>,
    ) -> Result<String> {
        if let Some(new) = replaced_by
            && (new == code || !self.notes().0.iter().any(|n| n.header.code == new))
        {
            return Err(format!("no other note has the code {new:?}").into());
        }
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
            let new = replaced_by.map(|new| format!("replaced_by: {new}\n"));
            Ok(format!(
                "status: archived\narchived: {{from: {from}{reason}}}\n{}",
                new.unwrap_or_default()
            ))
        })
    }

    pub fn restore(&self, code: &str) -> Result<String> {
        self.set_status(code, |header| match &header.archived {
            Some(a) if header.is_archived() => Ok(format!("status: {}\n", a.from)),
            _ => Err(format!(
                "{code} was not put away with undercar archive. Change its status by hand"
            )
            .into()),
        })
    }

    pub fn write_codes(&self) -> Result<()> {
        let path = self.root.join(self.config.codes_path());
        fs::create_dir_all(path.parent().ok_or("expected a notes directory")?)?;
        Ok(fs::write(path, self.config.list())?)
    }
}
