//! Which files are connected with some others, so that the reach of a change shows. Four sources
//! say it: the code, the history, the records and how alike the texts are. Only the first is a fact
//! about the code. The others are hints, so each answer says where it comes from.
use crate::{
    Result, git_output,
    imports::{Link, Map, defines, parallel},
    links::{Source, join},
    report::count,
    snapshot::Snapshot,
    symbols::{is_test, names},
    weigh,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    fmt::Write,
    path::Path,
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
/// Files in the line about those that use other names.
const OTHERS: usize = 6;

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
    /// Files that call something of the same name, without a sign whose it is.
    pub perhaps: usize,
    /// Files that use one of the seeds, and as far as we see nothing in it that counts here.
    /// First come those that ask for a name which the file does not define itself: it can be gone.
    pub others: BTreeSet<(bool, String)>,
    /// Why a source is missing.
    pub gaps: Vec<String>,
}

type List<'a> = Vec<(&'a str, f32, String)>;

/// All names in a file, and the empty one, which stands for the file as a whole.
pub(crate) fn all_names(files: &Snapshot, path: &str) -> BTreeSet<String> {
    let found = defines(path, files.text(path).unwrap_or_default());
    let found = found.into_iter().map(|(name, _)| name);
    found.chain([String::new()]).collect()
}

/// A name as the code around it writes it, such as `new` and `Pump::new`.
pub(crate) fn one_name(files: &Snapshot, path: &str, name: &str) -> BTreeSet<String> {
    let mut all = all_names(files, path);
    let end = format!("::{name}");
    all.retain(|n| n.ends_with(&end));
    all.insert(name.to_owned());
    all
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
    let gone = seeds.keys().copied().filter(|p| !code.contains_key(p));
    let gone: Vec<_> = gone.filter(|p| counts(p)).collect();
    let mut out = Reach::default();
    if !seeds.keys().any(|p| counts(p)) {
        return out;
    }
    let uses = uses(files, &code, &gone, seeds, &mut out);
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
            // The line about other names says more about it.
            if out.others.iter().any(|(_, p)| p == path) {
                continue;
            }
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
    first(names, NAMES)
}

fn first<'a>(names: impl Iterator<Item = &'a str>, most: usize) -> String {
    let all: Vec<_> = names.collect();
    let more = all.len().saturating_sub(most);
    let list = all[..all.len() - more].join(", ");
    match more {
        0 => list,
        _ => format!("{list} and {more} more"),
    }
}

/// Files that use a seed or that a seed uses. `gone` are seeds that the change removed.
fn uses<'a>(
    files: &'a Snapshot,
    code: &BTreeMap<&'a str, &'a str>,
    gone: &[&'a str],
    seeds: &'a Seeds,
    out: &mut Reach,
) -> List<'a> {
    let settings = files.texts().filter(|(p, _)| {
        let name = p.rsplit('/').next();
        matches!(name, Some("package.json" | "Cargo.toml"))
    });
    let all = code.iter().map(|(p, t)| (*p, *t));
    let all = all.chain(gone.iter().map(|p| (*p, "")));
    let mut map = Map::new(all.collect(), &settings.collect::<Vec<_>>());
    let ours: Vec<_> = seeds.iter().map(|(p, about)| (*p, about)).collect();
    let into = map.users_of(&ours);
    let mut spread: HashMap<&str, usize> = HashMap::new();
    for name in into.iter().flatten().flat_map(|l| l.sure.union(&l.maybe)) {
        *spread.entry(name).or_default() += 1;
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
    let (mut reached, mut perhaps) = (BTreeSet::new(), BTreeSet::new());
    let mut by_name = BTreeSet::new();
    for ((target, about), users) in ours.iter().zip(&into) {
        let whole = about.contains("");
        let mut own = None;
        for link in users {
            let hit = |names: &BTreeSet<&str>| {
                let hit = names.iter().copied();
                let hit = hit.filter(|n| whole || about.contains(*n));
                let weight = hit.clone().map(rare).sum::<f32>();
                (some(hit), weight)
            };
            let ((sure, much), (maybe, less)) = (hit(&link.sure), hit(&link.maybe));
            // Who uses only other names of this file mostly has no part in the change. In Undercar,
            // where many files use the same few, this was half of the answer and right 21 times in
            // 632. It can still matter, as when a part changed that these names use, so one line
            // names them all.
            let mut others = link.sure.union(&link.maybe).filter(|n| **n != "default");
            if link.leads
                && !whole
                && sure.is_empty()
                && maybe.is_empty()
                && others.next().is_some()
            {
                let own = own.get_or_insert_with(|| all_names(files, target));
                let there = link.sure.iter().all(|n| own.contains(*n));
                out.others.insert((there, link.from.to_owned()));
                continue;
            }
            if !sure.is_empty() || whole && link.leads {
                reached.insert(link.from);
            } else if !maybe.is_empty() && !whole {
                perhaps.insert(link.from);
            }
            by_name.insert(link.from);
            put(
                link.from,
                0.01 + much + less / 2.0,
                reason(link, target, &sure, &maybe),
            );
        }
    }
    for (user, _) in &ours {
        for (target, names) in map.out_of(user) {
            let names = names.into_iter().filter(|n| *n != "default");
            let why = match some(names) {
                names if names.is_empty() => format!("{user} uses it [code]"),
                names => format!("{user} uses {names} of it [code]"),
            };
            put(target, 0.005, why);
        }
    }
    reached.retain(|p| !seeds.contains_key(p));
    perhaps.retain(|p| !seeds.contains_key(p) && !reached.contains(p));
    out.perhaps = perhaps.len();
    out.others
        .retain(|(_, p)| !seeds.contains_key(&**p) && !by_name.contains(&**p));
    out.direct = reached.len();
    out.further = map.further(&reached, &|p| seeds.contains_key(p));
    if !map.skipped.is_empty() {
        let more = count(map.skipped.len(), "file");
        out.gaps
            .push(format!("the imports of {more}, which would take too long"));
    }
    let best = best.into_iter();
    best.map(|(path, (score, why))| (path, score, why))
        .collect()
}

fn reason(link: &Link, target: &str, sure: &str, maybe: &str) -> String {
    match (sure.is_empty(), maybe.is_empty()) {
        _ if sure == "default" && maybe.is_empty() => format!("uses {target} [code]"),
        (false, true) => format!("uses {sure} of {target} [code]"),
        (false, false) => format!("uses {sure} and perhaps {maybe} of {target} [code]"),
        (true, false) => format!("perhaps uses {maybe} of {target} [guess]"),
        (true, true) if !link.leads => format!("perhaps uses {target} [guess]"),
        (true, true) => format!("uses {target} [code]"),
    }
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
        // This setting allows only one path.
        "-c",
        "log.follow=false",
        "log",
        "-z",
        "--no-merges",
        "--no-renames",
        "--full-diff",
        "--name-only",
        "--format=%x01%H",
        &most,
        from,
        "--",
    ];
    args.extend(seeds.keys());
    let told = git_output(&args)?;
    if !told.status.success() {
        return Err(String::from_utf8_lossy(&told.stderr).trim().into());
    }
    let told = String::from_utf8_lossy(&told.stdout);
    let cut = cut(&root)?;
    let (mut counts, mut commits) = (HashMap::<&str, (f32, usize)>::new(), 0);
    for commit in told.split('\u{1}').skip(1) {
        let (id, paths) = commit.split_once('\0').unwrap_or((commit, ""));
        if cut.contains(id.trim()) {
            continue;
        }
        let paths = paths.split('\0').map(|p| p.trim_start_matches('\n'));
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

/// The oldest commits of a clone without all of its history. They look as if they had added
/// every file.
fn cut(root: &str) -> Result<HashSet<String>> {
    let path = git_output(&["-C", root, "rev-parse", "--git-path", "shallow"])?;
    let path = String::from_utf8_lossy(&path.stdout);
    let list = std::fs::read_to_string(Path::new(root).join(path.trim_end()));
    Ok(list
        .unwrap_or_default()
        .lines()
        .map(str::to_owned)
        .collect())
}

/// Files that a page or note names together with a seed.
fn named<'a>(files: &Snapshot, code: &BTreeMap<&'a str, &'a str>, seeds: &Seeds) -> List<'a> {
    let mut found: BTreeMap<&str, (f32, Vec<&str>)> = BTreeMap::new();
    let between = |c: char| c.is_whitespace() || "`'\"()[]{}<>,;:#|".contains(c);
    // The names of some files, such as `[id].ts`, hold what else stands between words.
    let odd: Vec<_> = code
        .keys()
        .copied()
        .filter(|p| p.contains(between))
        .collect();
    let name = |p: &'_ str| p.rsplit('/').next().unwrap_or(p).to_owned();
    let ours: Vec<_> = seeds.keys().map(|p| name(p)).collect();
    for (page, text) in files.texts().filter(|(p, _)| ending(p) == "md") {
        if !ours.iter().any(|p| text.contains(p)) {
            continue;
        }
        let words = text.split(between);
        // A link is written from the folder of the page, and other text mostly from the top.
        let word = |w: &str| {
            let w = w.trim_end_matches('.');
            let near = || code.get_key_value::<str>(&join(page, w)?);
            let top = code.get_key_value::<str>(w).filter(|_| !w.starts_with('.'));
            top.or_else(near).map(|(p, _)| *p)
        };
        let whole = odd.iter().copied().filter(|p| text.contains(p));
        let paths: BTreeSet<_> = words.filter_map(word).chain(whole).collect();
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

/// One line for all files that use a seed without a name that counts.
fn others(reach: &Reach, says: &str) -> String {
    if reach.others.is_empty() {
        return String::new();
    }
    let mut names: Vec<_> = reach.others.iter().map(|(_, p)| p.as_str()).collect();
    // One file can stand there twice, for two seeds.
    let mut seen = BTreeSet::new();
    names.retain(|p| seen.insert(*p));
    let names = first(names.into_iter(), OTHERS);
    format!("  {says}: {names} [code]\n")
}

/// The section of `links` about one place.
pub(crate) fn connected(reach: &Reach) -> String {
    if reach.near.is_empty() && reach.others.is_empty() {
        return String::new();
    }
    let shown = reach.near.len().min(AROUND);
    let mut out = format!("CONNECTED (the closest {shown} of {})\n", reach.near.len());
    out += &lines(reach, AROUND);
    out += &others(
        reach,
        "use this file, and not by this name as far as Undercar sees",
    );
    out += &used_by(reach);
    if reach.perhaps > 0 {
        // Without this line, a method that nothing uses for sure looks as if nothing used it.
        let besides = if reach.direct > 0 { " besides" } else { "" };
        let more = count(reach.perhaps, "file");
        let _ = writeln!(
            out,
            "  perhaps used by at least {more}{besides}, where something of this name is called [guess]"
        );
    }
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
    let both = |p| (p, files.text(p), then.text(p));
    let changed: Vec<_> = changed.map(both).collect();
    let names = parallel(&changed, |(path, new, old)| altered(path, *new, *old));
    let seeds: Seeds = changed.iter().map(|c| c.0).zip(names).collect();
    let reach = reach(files, &seeds, &then.commit.to_string());
    if reach.near.is_empty() && reach.others.is_empty() {
        return String::new();
    }
    format!(
        "\nCONNECTED with your change and not part of it. Each may need nothing\n{}{}{}",
        lines(&reach, LEFT),
        others(
            &reach,
            "use a file that changed, and as far as Undercar sees nothing in it that did"
        ),
        used_by(&reach)
    )
}

/// The names whose code is different in two texts of a file. If one of them is missing, that is
/// all names and the file itself.
fn altered(path: &str, new: Option<&str>, old: Option<&str>) -> BTreeSet<String> {
    let whole = (new.is_some() != old.is_some()).then(String::new);
    let [new, old] = [new, old].map(|text| defines(path, text.unwrap_or_default()));
    let differ = new.symmetric_difference(&old);
    differ.map(|(name, _)| name.clone()).chain(whole).collect()
}
