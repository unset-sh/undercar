//! Which files are connected with some others, so that the reach of a change shows. Four sources
//! say it: the code, the history, the records and how alike the texts are. Only the first is a fact
//! about the code. The others are hints, so each answer says where it comes from.
use crate::{
    Result, git,
    graph::{Parsed, family, is_from, module, read},
    links::Source,
    report::count,
    snapshot::Snapshot,
    symbols::{is_test, names, symbols},
    weigh,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt::Write,
};

/// Files of one source that count, and how little one place in its list counts. On 731 past changes
/// of Django, Svelte and Vite, four lists joined this way named a file that was forgotten more often
/// than each of them alone.
const FIRST: usize = 30;
const PLACE: f32 = 10.0;
/// Commits that say what changes together, and how many files make one too wide to say it.
const COMMITS: usize = 300;
const WIDE: usize = 30;
/// A page that names more code files than this is about the whole repository.
const NAMED: usize = 20;
/// How the weakest reason begins, and how many files an answer names for it alone.
const ALIKE: &str = "only reads much like";
const GUESSES: usize = 2;
/// Names in one reason.
const NAMES: usize = 3;

/// Files that a change starts from, with the names in them that it is about.
pub(crate) type Seeds<'a> = BTreeMap<&'a str, BTreeSet<String>>;

pub(crate) struct Near {
    pub path: String,
    pub why: Vec<String>,
}

#[derive(Default)]
pub(crate) struct Reach {
    /// The best first.
    pub near: Vec<Near>,
    /// Files whose code uses one of the seeds, and those that use one of these, and so on.
    pub direct: usize,
    pub further: usize,
    /// Why a source is missing.
    pub gaps: Vec<String>,
}

type List<'a> = Vec<(&'a str, f32, String)>;

/// All names in a file, or none if its language is not known.
pub(crate) fn all_names(files: &Snapshot, path: &str) -> BTreeSet<String> {
    let found = files.text(path).and_then(|t| symbols(path, t)?.ok());
    let found = found.unwrap_or_default().into_iter();
    found
        .filter(|s| s.kind != "module")
        .map(|s| s.name)
        .collect()
}

fn ending(path: &str) -> &str {
    path.rsplit_once('.').map_or("", |(_, e)| e)
}

/// Languages whose names Undercar does not read. The other sources work for them too.
const OTHER: [&str; 24] = [
    "go", "java", "kt", "rb", "php", "cs", "swift", "scala", "c", "cc", "cpp", "cxx", "h", "hpp",
    "svelte", "vue", "ex", "exs", "dart", "zig", "lua", "sql", "sh", "clj",
];

pub(crate) fn is_code(path: &str) -> bool {
    names(path, "").is_some() || OTHER.contains(&ending(path))
}

/// Whether an answer may start from a file or name it. Tests have a list of their own.
pub(crate) fn counts(path: &str) -> bool {
    is_code(path) && !is_test(path)
}

fn code(files: &Snapshot) -> BTreeMap<&str, &str> {
    files.texts().filter(|(p, _)| counts(p)).collect()
}

/// What is connected with the seeds. The history is read from a commit, so that a change does not
/// count as its own reason.
pub(crate) fn reach(files: &Snapshot, seeds: &Seeds, from: &str) -> Reach {
    let code = code(files);
    let mut out = Reach::default();
    if !seeds.keys().any(|p| counts(p)) {
        return out;
    }
    let uses = uses(&code, seeds, &mut out);
    let together = together(files, &code, seeds, from).unwrap_or_else(|why| {
        out.gaps.push(format!("the history ({why})"));
        Vec::new()
    });
    let lists = [
        uses,
        together,
        named(files, &code, seeds),
        alike(&code, seeds),
    ];
    let mut scores: BTreeMap<&str, (f32, Vec<String>)> = BTreeMap::new();
    for mut list in lists {
        list.retain(|(path, _, _)| !seeds.contains_key(path));
        list.sort_by(|a, b| b.1.total_cmp(&a.1).then(a.0.cmp(b.0)));
        for (place, (path, _, why)) in list.into_iter().take(FIRST).enumerate() {
            let entry = scores.entry(path).or_default();
            entry.0 += 1.0 / (PLACE + place as f32);
            // A guess explains nothing where something better does.
            if !why.ends_with("[guess]") || entry.1.is_empty() {
                entry.1.push(why);
            }
        }
    }
    let mut all: Vec<_> = scores.into_iter().collect();
    all.sort_by(|a, b| b.1.0.total_cmp(&a.1.0).then(a.0.cmp(b.0)));
    let mut guesses = 0;
    for (path, (_, why)) in all {
        if matches!(&why[..], [only] if only.starts_with(ALIKE)) {
            guesses += 1;
            if guesses > GUESSES {
                continue;
            }
        }
        let path = path.to_owned();
        out.near.push(Near { path, why });
    }
    out
}

fn some<'a>(names: impl Iterator<Item = &'a str>) -> String {
    let all: Vec<_> = names.collect();
    let more = all.len().saturating_sub(NAMES);
    let list = all[..all.len() - more].join(", ");
    match more {
        0 => list,
        _ => format!("{list} and {more} more"),
    }
}

/// One file that uses another, by the names that it surely means and those that it may mean.
struct Link<'a> {
    from: usize,
    sure: BTreeSet<&'a str>,
    maybe: BTreeSet<&'a str>,
}

/// New names that imports give, each with the words of its line, as in `import * as util from`.
fn aliases(text: &str) -> Vec<(&str, BTreeSet<&str>)> {
    let imports = |l: &&str| {
        ["import", "from", "use", "pub use"]
            .iter()
            .any(|w| l.starts_with(w))
    };
    let words = |l| str::split(l, |c: char| !c.is_alphanumeric() && c != '_');
    let mut out = Vec::new();
    for line in text.lines().filter(imports) {
        let all: Vec<_> = words(line).filter(|w| !w.is_empty()).collect();
        for pair in all.windows(2).filter(|p| p[0] == "as") {
            out.push((pair[1], all.iter().copied().collect()));
        }
    }
    out
}

/// Files that use a seed or that a seed uses, by imports and names, as a reader sees it.
fn uses<'a>(code: &BTreeMap<&'a str, &'a str>, seeds: &Seeds, out: &mut Reach) -> List<'a> {
    let known = code.iter().filter(|(p, _)| names(p, "").is_some());
    let all = read(known.map(|(p, t)| (*p, *t)).collect());
    let mut by_word: HashMap<&str, Vec<usize>> = HashMap::new();
    for (i, file) in all.iter().enumerate() {
        by_word.entry(module(file.path)).or_default().push(i);
        // A folder can pass on what its files define.
        let folder = file.path.rsplit('/').nth(1).unwrap_or("");
        if folder != module(file.path) {
            by_word.entry(folder).or_default().push(i);
        }
    }
    let own: Vec<BTreeSet<&str>> = all.iter().map(Parsed::names).collect();
    let mut spread: HashMap<&str, usize> = HashMap::new();
    for file in &all {
        let called = file.uses.iter().map(|u| u.name.as_str());
        let used: BTreeSet<_> = called.chain(file.imports.iter().copied()).collect();
        for name in used {
            *spread.entry(name).or_default() += 1;
        }
    }
    // For each file, the files that use it.
    let mut into: Vec<Vec<Link>> = Vec::new();
    into.resize_with(all.len(), Vec::new);
    for (i, file) in all.iter().enumerate() {
        let maybe = file.imports.iter().filter_map(|w| by_word.get(w));
        let maybe = maybe.flatten();
        let maybe = maybe.copied().collect::<BTreeSet<_>>().into_iter();
        let maybe = maybe.filter(|to| *to != i && family(all[*to].path) == family(file.path));
        let others = aliases(code[file.path]);
        let mut found = Vec::new();
        for to in maybe {
            let there = module(all[to].path);
            // `util.clone()` names the file, or what it was imported as.
            let means = |of: &str| {
                of == there
                    || others
                        .iter()
                        .any(|(new, line)| *new == of && line.contains(there))
            };
            let imported = file.imports.iter().filter_map(|w| own[to].get(w)).copied();
            let imported: BTreeSet<_> = imported.collect();
            let calls = file
                .uses
                .iter()
                .filter_map(|u| Some((own[to].get(&*u.name)?, u)));
            // What stands before the dot is unknown for `x.clone()`.
            let called = calls.filter_map(|(name, u)| Some((*name, means(u.of.as_deref()?))));
            let (sure, maybe): (Vec<_>, Vec<_>) = called.partition(|(_, sure)| *sure);
            let sure: BTreeSet<_> = sure.into_iter().map(|(n, _)| n).collect();
            let maybe: BTreeSet<_> = maybe.into_iter().map(|(n, _)| n).collect();
            let both = &imported | &sure;
            if !both.is_empty() && is_from(&file.imports, file.path, all[to].path, &both) {
                found.push((to, imported, sure, maybe));
            }
        }
        let mut places: HashMap<&str, usize> = HashMap::new();
        for name in found.iter().flat_map(|(_, imported, _, _)| imported) {
            *places.entry(name).or_default() += 1;
        }
        for (to, imported, mut sure, mut maybe) in found {
            // An imported name with two possible homes says nothing sure about either.
            for name in imported {
                let one = places[name] == 1 && !by_word.contains_key(name);
                match one && !own[i].contains(name) {
                    true => sure.insert(name),
                    false => maybe.insert(name),
                };
            }
            maybe.retain(|n| !sure.contains(n));
            let from = i;
            into[to].push(Link { from, sure, maybe });
        }
    }
    // A name that few files use says more than one that all use.
    let rare = |name: &str| 1.0 / (2.0 + spread.get(name).copied().unwrap_or(0) as f32).log2();
    let mut best: BTreeMap<&str, (f32, String)> = BTreeMap::new();
    let mut put = |path, score, why| {
        let entry = best.entry(path).or_default();
        if score > entry.0 {
            *entry = (score, why);
        }
    };
    let mut reached = BTreeSet::new();
    for (to, users) in into.iter().enumerate() {
        let target = all[to].path;
        for link in users {
            let user = all[link.from].path;
            if let Some(about) = seeds.get(target) {
                let hit = |names: &BTreeSet<&str>| {
                    let hit = names.iter().copied().filter(|n| about.contains(*n));
                    let weight = hit.clone().map(rare).sum::<f32>();
                    (some(hit), weight)
                };
                let ((sure, much), (maybe, less)) = (hit(&link.sure), hit(&link.maybe));
                let why = match (sure.is_empty(), maybe.is_empty()) {
                    (false, true) => format!("uses {sure} of {target} [code]"),
                    (false, false) => format!("uses {sure} and perhaps {maybe} of {target} [code]"),
                    (true, false) => format!("perhaps uses {maybe} of {target} [guess]"),
                    (true, true) if link.sure.is_empty() => {
                        format!("perhaps uses {target} [guess]")
                    }
                    (true, true) => format!("uses other names of {target} [code]"),
                };
                if !sure.is_empty() {
                    reached.insert(link.from);
                }
                put(user, 0.01 + much + less / 2.0, why);
            }
            if seeds.contains_key(user) && !link.sure.is_empty() {
                let names = some(link.sure.iter().copied());
                put(target, 0.005, format!("{user} uses {names} of it [code]"));
            }
        }
    }
    let seed = |i: &usize| seeds.contains_key(all[*i].path);
    reached.retain(|i| !seed(i));
    out.direct = reached.len();
    let (mut open, mut seen): (Vec<_>, _) = (reached.iter().copied().collect(), reached);
    while let Some(next) = open.pop() {
        let users = into[next].iter().filter(|l| !l.sure.is_empty());
        for user in users.map(|l| l.from) {
            if !seed(&user) && seen.insert(user) {
                open.push(user);
            }
        }
    }
    out.further = seen.len() - out.direct;
    let best = best.into_iter();
    best.map(|(path, (score, why))| (path, score, why))
        .collect()
}

/// Files that changed in the same commits.
fn together<'a>(
    files: &Snapshot,
    code: &BTreeMap<&'a str, &'a str>,
    seeds: &Seeds,
    from: &str,
) -> Result<List<'a>> {
    let root = files.root().to_string_lossy();
    let most = format!("-n{COMMITS}");
    let mut args = vec![
        "-C",
        &*root,
        "log",
        "-z",
        "--no-merges",
        "--no-renames",
        "--full-diff",
        "--name-only",
        "--format=%x01",
        &most,
        from,
        "--",
    ];
    args.extend(seeds.keys());
    let told = git(&args)?;
    let (mut counts, mut commits) = (HashMap::<&str, (f32, usize)>::new(), 0);
    for commit in told.split('\u{1}').skip(1) {
        let paths = commit.split('\0').map(|p| p.trim_start_matches('\n'));
        let paths: Vec<_> = paths.filter(|p| !p.is_empty()).collect();
        commits += 1;
        if paths.len() > WIDE {
            continue;
        }
        let ours = paths.iter().filter_map(|p| code.get_key_value::<str>(p));
        let ours: Vec<&'a str> = ours.map(|(p, _)| *p).collect();
        for path in &ours {
            let entry = counts.entry(path).or_default();
            entry.0 += 1.0 / ours.len() as f32;
            entry.1 += 1;
        }
    }
    let why = |n| {
        format!(
            "changed together {} in {} [git]",
            count(n, "time"),
            count(commits, "commit")
        )
    };
    let all = counts.into_iter().filter(|(_, (score, _))| *score >= 0.5);
    Ok(all.map(|(p, (score, n))| (p, score, why(n))).collect())
}

/// Files that a page or note names together with a seed.
fn named<'a>(files: &Snapshot, code: &BTreeMap<&'a str, &'a str>, seeds: &Seeds) -> List<'a> {
    let mut found: BTreeMap<&str, (f32, Vec<&str>)> = BTreeMap::new();
    for (page, text) in files.texts().filter(|(p, _)| ending(p) == "md") {
        if !seeds.keys().any(|p| text.contains(p)) {
            continue;
        }
        let words = text.split(|c: char| c.is_whitespace() || "`'\"()[]{}<>,;:#|".contains(c));
        let word = |w: &str| {
            let w = w.trim_start_matches("./").trim_start_matches("../");
            let w = w.trim_end_matches('.');
            code.get_key_value::<str>(w).map(|(p, _)| *p)
        };
        // Links are written from the folder of the page.
        let paths: BTreeSet<_> = words
            .filter_map(|w| word(w.rsplit("../").next().unwrap_or(w)))
            .collect();
        if paths.len() > NAMED || !paths.iter().any(|p| seeds.contains_key(p)) {
            continue;
        }
        for path in &paths {
            let entry = found.entry(path).or_default();
            entry.0 += 1.0 / paths.len() as f32;
            entry.1.push(page);
        }
    }
    let why = |pages: &[&str]| match pages {
        [one] => format!("named together in {one} [record]"),
        [one, rest @ ..] => format!("named together in {one} and {} more [record]", rest.len()),
        [] => String::new(),
    };
    let found = found.into_iter();
    found
        .map(|(p, (score, pages))| (p, score, why(&pages)))
        .collect()
}

/// Files whose text is about the same as that of a seed.
fn alike<'a>(code: &BTreeMap<&'a str, &'a str>, seeds: &Seeds) -> List<'a> {
    let texts: Vec<_> = code.iter().map(|(p, t)| (*p, *t)).collect();
    let ours: Vec<_> = (0..texts.len())
        .filter(|i| seeds.contains_key(texts[*i].0))
        .collect();
    let best = weigh::alike(
        &texts.iter().map(|(_, t)| *t).collect::<Vec<_>>(),
        &ours,
        FIRST + ours.len(),
    );
    let best = best.into_iter();
    best.map(|(i, to, score)| {
        (
            texts[i].0,
            score,
            format!("{ALIKE} {} [guess]", texts[to].0),
        )
    })
    .collect()
}

/// The files as an answer shows them.
pub(crate) fn lines(reach: &Reach, most: usize) -> String {
    let mut out = String::new();
    for near in reach.near.iter().take(most) {
        let _ = writeln!(out, "  {}: {}", near.path, near.why.join("; "));
    }
    out
}

/// Files that `links` names.
const AROUND: usize = 6;
/// Files that `check` names after a change.
const LEFT: usize = 8;

/// The section of `links` about one place.
pub(crate) fn connected(reach: &Reach) -> String {
    if reach.near.is_empty() {
        return String::new();
    }
    let shown = reach.near.len().min(AROUND);
    let mut out = format!("CONNECTED (the closest {shown} of {})\n", reach.near.len());
    out += &lines(reach, AROUND);
    out += &used_by(reach);
    out
}

fn used_by(reach: &Reach) -> String {
    let mut out = String::new();
    if reach.direct > 0 {
        let _ = write!(out, "  used by at least {}", count(reach.direct, "file"));
        if reach.further > 0 {
            let _ = write!(out, ", and through them by {} more", reach.further);
        }
        out += "\n";
    }
    for gap in &reach.gaps {
        let _ = writeln!(out, "  not looked at: {gap}");
    }
    out
}

/// What `check` says about a change since an older version: files that are connected with it and
/// that it leaves as they are.
pub(crate) fn left(files: &Snapshot, then: &Snapshot) -> String {
    let differs = |path: &&str| files.text(path) != then.text(path);
    let old = then.files.keys().map(String::as_str);
    let changed: BTreeSet<_> = files.files.keys().map(String::as_str).chain(old).collect();
    let changed = changed.into_iter().filter(|p| counts(p)).filter(differs);
    let seeds: Seeds = changed.map(|p| (p, altered(files, then, p))).collect();
    let reach = reach(files, &seeds, &then.commit.to_string());
    if reach.near.is_empty() {
        return String::new();
    }
    format!(
        "\nCONNECTED with your change and not part of it. Each may need nothing\n{}{}",
        lines(&reach, LEFT),
        used_by(&reach)
    )
}

/// The names whose code is different in two versions of a file.
fn altered(files: &Snapshot, then: &Snapshot, path: &str) -> BTreeSet<String> {
    let read = |files: &Snapshot| {
        let text = files.text(path).unwrap_or_default();
        let lines: Vec<_> = text.lines().collect();
        let found = symbols(path, text).and_then(Result::ok).unwrap_or_default();
        let found = found.into_iter().filter(|s| s.kind != "module");
        let body = |(a, b): (usize, usize)| lines.get(a - 1..b).unwrap_or_default().join("\n");
        found
            .map(|s| (s.name, body(s.lines)))
            .collect::<BTreeSet<_>>()
    };
    let (new, old) = (read(files), read(then));
    let differ = new.symmetric_difference(&old);
    differ.map(|(name, _)| name.clone()).collect()
}
