//! What an agent should look at once more before it commits: the rules about the files that it
//! changed, and the findings that list situations to try, if none of their own tests changed. It
//! read them when it opened the first file, long before it knew what its change would do.
use crate::{
    codes::Code,
    finish::naming,
    header::Header,
    hook::{RULES, was_dropped},
    links::{Index, Origin, Source},
    log::{Event, Row},
    marks::Standing,
    report::{Role, count, lead, role},
    snapshot::Snapshot,
    symbols::is_test,
};
use std::collections::{BTreeMap, BTreeSet};

/// Notes of each kind in one text. The rest is counted.
const NOTES: usize = 2;
/// So many points in a finding are a list of situations, and not only its story.
const LIST: usize = 3;
/// Enough for the first sentences of a rule.
const WORDS: usize = 300;

/// Whether a finding lists several things to try.
fn lists(note: &str) -> bool {
    let points = note.lines().filter(|l| l.starts_with("- "));
    points.count() >= LIST && !was_dropped(note)
}

/// The files with the tests of this note: the ones that it names, and the ones that name it.
fn tests(files: &Snapshot, header: &Header) -> BTreeSet<String> {
    let own = header.checked_by.iter();
    let own = own.map(|e| e.split_once('#').map_or(e.as_str(), |(path, _)| path));
    let naming = naming(files, &[&header.code]).into_iter().map(|t| t.path);
    own.map(str::to_owned).chain(naming).collect()
}

/// The text before a commit, with the notes that it names. `rows` is what the session did, and
/// `told` whether this agent already got the text about a note.
pub(crate) fn before_commit(
    files: &Snapshot,
    rows: &[&Row],
    told: impl Fn(&str) -> bool,
) -> Option<(String, Vec<String>)> {
    let changes = |r: &&&Row| matches!(r.event, Event::Change | Event::New);
    let changed: BTreeSet<&str> = rows.iter().filter(changes).map(|r| &*r.target).collect();
    // What others left here is theirs, and what is committed was looked at then.
    let open = |path: &&&str| {
        let file = files.files.get(**path);
        file.is_some_and(|f| f.uncommitted) && Code::of_file(path).is_none()
    };
    let open: Vec<&str> = changed.iter().filter(open).copied().collect();
    if open.is_empty() {
        return None;
    }
    let index = Index::build(files);
    let mut about: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for path in &open {
        for link in index.about(path).filter(|l| l.origin == Origin::Files) {
            let paths = about.entry(&link.from).or_default();
            if !paths.contains(path) {
                paths.push(path);
            }
        }
    }
    let (mut rules, mut findings) = (Vec::new(), Vec::new());
    for (note, paths) in about {
        let kind = Code::of_file(note).map_or(String::new(), |c| c.kind.to_string());
        let rule = RULES.contains(&&*kind);
        if !rule && kind != "410" || role(files, note) != Role::Note || told(note) {
            continue;
        }
        let Some(text) = files.text(note) else {
            continue;
        };
        let Ok((header, _)) = Header::parse(text) else {
            continue;
        };
        // Code can hold tests of its own, and its change says nothing about them.
        let tests = tests(files, &header);
        let tested = tests
            .iter()
            .any(|t| changed.contains(&**t) && (is_test(t) || !paths.contains(&&**t)));
        // A doubted note is for whoever has the time to look into it.
        let doubted = Standing::of(files, text, &header).doubt.is_some();
        if header.status != "current" || tested || doubted || !rule && !lists(text) {
            continue;
        }
        let words = lead(text, WORDS).filter(|_| rule);
        let words = words.map_or(String::new(), |w| format!(" {w}"));
        let line = format!("- {} {}{words}\n", header.code, header.title);
        let all = if rule { &mut rules } else { &mut findings };
        // Most of the change first, then the newest. The id begins with the time.
        all.push((paths.len(), header.id, line, note.to_owned()));
    }
    let mut text = String::new();
    let mut named = Vec::new();
    for (head, mut all) in [
        (
            "Rules about files that you changed. No test file for them changed. Does what you added keep them, also in its other forms, such as another output or option?",
            rules,
        ),
        (
            "Situations that broke earlier changes of these files. Try those that your change can meet:",
            findings,
        ),
    ] {
        if all.is_empty() {
            continue;
        }
        all.sort_by_key(|(paths, id, ..)| std::cmp::Reverse((*paths, *id)));
        text += head;
        text.push('\n');
        for (_, _, line, note) in all.iter().take(NOTES) {
            text += line;
            named.push(note.clone());
        }
        if all.len() > NOTES {
            let more = count(all.len() - NOTES, "more note");
            text += &format!("{more}: undercar links PATH lists them\n");
        }
    }
    if named.is_empty() {
        return None;
    }
    text += "undercar read CODE prints the whole note. This comes once for each note. If something is missing, add it with a test before you push.\n";
    Some((text, named))
}
