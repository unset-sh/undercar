//! Links between places as a graph: around one place, from one place to another, or for the whole
//! repository. It is made for each answer and never stored. Every link says what kind it is,
//! where it comes from and whether it still holds.
use crate::{
    Result,
    header::Header,
    links::{Index, Origin, Source, Trust},
    report::{self, address, omission, resolve},
    reports, rules,
    snapshot::Snapshot,
    symbols::{Symbol, Use, is_test, names},
};
use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque},
    fmt::Write as _,
};

/// Places in one graph. An agent has to read them all.
const PLACES: usize = 40;
/// A place with more links than this is a hub. A way through it says little.
const HUB: usize = 60;

const KINDS: [&str; 8] = [
    "calls",
    "tests",
    "governs",
    "checked-by",
    "based-on",
    "replaced-by",
    "cites",
    "enforces",
];
const SOURCES: [&str; 5] = ["code", "note", "page", "tool", "test-run"];
const STATES: [&str; 3] = ["current", "outdated", "unchecked"];

/// What an agent wants to see. A link must have one of the words of each sort that is named.
#[derive(Default)]
pub struct Tags(Vec<String>);

impl Tags {
    pub fn parse(raw: &[String]) -> Result<Self> {
        let words = raw.iter().flat_map(|r| r.split(',')).map(str::trim);
        let words: Vec<_> = words.map(str::to_owned).collect();
        let all = || KINDS.iter().chain(&SOURCES).chain(&STATES);
        match words.iter().find(|w| !all().any(|a| a == w)) {
            None => Ok(Self(words)),
            Some(wrong) => {
                let all: Vec<_> = all().copied().collect();
                Err(format!("no tag {wrong:?}. Use {}", all.join(", ")).into())
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn names(&self, tag: &str) -> bool {
        self.0.iter().any(|t| t == tag)
    }

    pub fn admit(&self, tags: [&str; 3]) -> bool {
        [&KINDS[..], &SOURCES, &STATES]
            .iter()
            .zip(tags)
            .all(|(sort, have)| {
                let mut wanted = self
                    .0
                    .iter()
                    .filter(|w| sort.contains(&w.as_str()))
                    .peekable();
                wanted.peek().is_none() || wanted.any(|w| w == have)
            })
    }
}

/// Kind, source and state of a link that a file holds.
pub fn tags(files: &Snapshot, link: &crate::links::Link) -> [&'static str; 3] {
    let header = files.text(&link.from).and_then(|t| Header::parse(t).ok());
    let header = header.map(|(h, _)| h);
    let rule = link.from.ends_with("ml") && rules::is_rule(files, &link.from);
    // Only the header says what a note means by a link. A link in its text just mentions a file.
    let kind = match &header {
        _ if rule => "enforces",
        Some(_) => match link.origin {
            Origin::Files => "governs",
            Origin::Checks => "checked-by",
            Origin::Replaced => "replaced-by",
            Origin::Header if link.pin.is_none() => "based-on",
            _ => "cites",
        },
        None => "cites",
    };
    let source = match &header {
        _ if rule => "tool",
        Some(_) => "note",
        None if names(&link.from, "").is_some() => "code",
        None => "page",
    };
    let old = header.is_some_and(|h| h.is_archived());
    let state = match link.trust {
        Trust::Changed | Trust::Gone | Trust::Missing => "outdated",
        _ if old => "outdated",
        Trust::Exact | Trust::Moved => "current",
        Trust::Unpinned | Trust::Unverified => "unchecked",
    };
    [kind, source, state]
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: String,
    to: String,
    tags: [&'static str; 3],
    line: usize,
}

pub(crate) struct Parsed<'a> {
    pub path: &'a str,
    found: Vec<Symbol>,
    pub uses: Vec<Use>,
    /// Words in its imports.
    pub imports: HashSet<&'a str>,
}

impl Parsed<'_> {
    /// What it defines.
    pub fn names(&self) -> BTreeSet<&str> {
        let found = self.found.iter().filter(|s| s.kind != "module");
        found.map(|s| s.name.as_str()).collect()
    }
}

fn is_callable(s: &Symbol) -> bool {
    matches!(s.kind.as_str(), "function" | "method" | "class" | "macro")
}

fn words(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric() && !matches!(c, '_' | '*'))
}

/// The words in the import lines of a file, also where one import covers several lines.
pub(crate) fn imports(text: &str) -> HashSet<&str> {
    let (mut out, mut open) = (HashSet::new(), 0i32);
    for line in text.lines() {
        let start = line.trim_start();
        let first = [
            "use ",
            "pub use ",
            "pub(crate) use ",
            "import ",
            "from ",
            "export {",
            "export *",
            "export type {",
        ];
        let begins = first.iter().any(|f| start.starts_with(f)) || line.contains("require(");
        if open <= 0 && !begins {
            continue;
        }
        out.extend(words(line));
        let ends = |c: char| matches!(c, ')' | '}');
        let more = line.matches(['(', '{']).count() as i32 - line.matches(ends).count() as i32;
        open = if open > 0 { open + more } else { more };
    }
    out
}

/// What code calls a file by, such as `query` for `db/query.py` and `db` for `db/__init__.py`.
pub(crate) fn module(path: &str) -> &str {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = file.split('.').next().unwrap_or(file);
    match stem {
        "mod" | "__init__" | "index" | "lib" | "main" => folder.rsplit('/').next().unwrap_or(""),
        _ => stem,
    }
}

pub(crate) fn family(path: &str) -> &str {
    match path.rsplit_once('.').map_or("", |(_, e)| e) {
        "rs" => "rust",
        "py" => "python",
        _ => "javascript",
    }
}

/// Whether imports with these words can mean a file. `names` are what it defines.
pub(crate) fn is_from(
    imports: &HashSet<&str>,
    at: &str,
    path: &str,
    names: &BTreeSet<&str>,
) -> bool {
    let folder = |p: &str| {
        p.rsplit_once('/')
            .map_or(String::new(), |(f, _)| f.to_owned())
    };
    let (here, there) = (folder(at), folder(path));
    let above = match there.strip_suffix(&format!("/{}", module(path))) {
        // `db/__init__.py` is called db, and lies in the folder above that one.
        Some(above)
            if path
                .rsplit('/')
                .next()
                .is_some_and(|f| !f.starts_with(module(path))) =>
        {
            above
        }
        _ => &there,
    };
    let last = above.rsplit('/').next().unwrap_or(above);
    let near = here == there || matches!(last, "" | "src" | "lib") || imports.contains(last);
    let stem = imports.contains(module(path)) && near;
    // A folder often passes on what its files define.
    let passed = !matches!(last, "" | "src" | "lib") && imports.contains(last);
    stem || passed && names.iter().any(|n| imports.contains(n))
}

/// The name of the function around a line, or of the class if it is in none.
fn around(found: &[Symbol], line: usize) -> Option<&str> {
    let holds = |s: &&Symbol| s.lines.0 <= line && line <= s.lines.1;
    let inner = |kinds: &[&str]| {
        let own = found.iter().filter(holds);
        let own = own.filter(|s| kinds.contains(&s.kind.as_str()));
        own.min_by_key(|s| s.lines.1 - s.lines.0)
    };
    let found = inner(&["function", "method"]).or_else(|| inner(&["class", "interface"]));
    found.map(|s| s.name.as_str())
}

fn node(path: &str, name: Option<&str>) -> String {
    name.map_or(path.to_owned(), |n| format!("{path}#{n}"))
}

/// The file of a place, without the function.
fn file(node: &str) -> &str {
    node.split_once('#')
        .filter(|(f, _)| !f.is_empty())
        .map_or(node, |(f, _)| f)
}

struct Graph {
    edges: Vec<Edge>,
    /// Calls whose name alone does not show what they mean, as their place and that name.
    unclear: Vec<(String, String)>,
}

impl Graph {
    fn build(files: &Snapshot, index: &Index) -> Self {
        let code = files.texts().filter(|(p, _)| names(p, "").is_some());
        let code = read(code.collect());
        let mut out = Self {
            edges: Vec::new(),
            unclear: Vec::new(),
        };
        out.calls(&code);
        let at = |path: &str, line: Option<usize>| {
            let found = code.iter().find(|c| c.path == path);
            node(path, line.zip(found).and_then(|(l, c)| around(&c.found, l)))
        };
        for link in index.links.iter().chain(&index.incoming) {
            let line = link.lines.map(|(a, _)| a);
            let from = names(&link.from, "").is_some().then_some(link.line);
            out.edges.push(Edge {
                from: at(&link.from, from),
                to: at(&link.to, line),
                tags: tags(files, link),
                line: link.line,
            });
        }
        if files.worktree {
            for (test, path, line, current) in reports::tests(files) {
                let state = if current { "current" } else { "outdated" };
                let to = at(&path, Some(line));
                if test != to {
                    let tags = ["tests", "test-run", state];
                    out.edges.push(Edge {
                        from: test,
                        to,
                        tags,
                        line,
                    });
                }
            }
        }
        out.edges.sort();
        out.edges
            .dedup_by(|a, b| (&a.from, &a.to, a.tags) == (&b.from, &b.to, b.tags));
        out
    }

    /// Finds what each call means from names alone, as a reader without the compiler would.
    fn calls(&mut self, code: &[Parsed]) {
        let mut places: HashMap<(&str, &str), Vec<usize>> = HashMap::new();
        for (i, c) in code.iter().enumerate() {
            for s in c.found.iter().filter(|s| is_callable(s)) {
                let all = places.entry((family(c.path), &s.name)).or_default();
                all.push(i);
            }
        }
        for (i, c) in code.iter().enumerate() {
            for u in &c.uses {
                let Some(all) = places.get(&(family(c.path), &*u.name)) else {
                    continue;
                };
                let here = all.iter().filter(|p| **p == i).count();
                // Code of the product never calls its tests.
                let fits = |p: &usize| *p != i && (is_test(c.path) || !is_test(code[*p].path));
                let mut other: Vec<_> = all.iter().copied().filter(fits).collect();
                other.dedup();
                let one = |list: Vec<usize>| match list[..] {
                    [only] => Some(only),
                    _ => None,
                };
                let named = BTreeSet::from([u.name.as_str()]);
                let imported = |p: &usize| is_from(&c.imports, c.path, code[*p].path, &named);
                let own = matches!(u.of.as_deref(), Some("self" | "Self" | "this" | "cls"));
                let sure = match u.of.as_deref() {
                    None if here == 1 => Some(i),
                    None if here > 1 => None,
                    None if c.imports.contains(&*u.name) => {
                        let near = other.iter().copied().filter(imported).collect();
                        one(near).or_else(|| one(other.clone()))
                    }
                    None => None,
                    Some(_) if own => (here == 1).then_some(i),
                    Some(of) => {
                        let is = |p: &usize| {
                            let there = &code[*p];
                            let module = module(there.path) == of && imported(p);
                            let kind = |s: &Symbol| {
                                s.name == of && matches!(s.kind.as_str(), "class" | "interface")
                            };
                            module || there.found.iter().any(kind)
                        };
                        let mut all: Vec<_> = other.iter().copied().filter(is).collect();
                        all.extend((here == 1 && is(&i)).then_some(i));
                        one(all)
                    }
                };
                let kind = |to: usize| match is_test(c.path) && !is_test(code[to].path) {
                    true => "tests",
                    false => "calls",
                };
                let from = node(c.path, around(&c.found, u.line));
                let Some(to) = sure else {
                    // A plain name that is neither here nor imported belongs to the language. For
                    // the others a guess was wrong half of the time.
                    if u.of.is_some() || here > 0 || c.imports.contains("*") {
                        self.unclear.push((from, u.name.clone()));
                    }
                    continue;
                };
                self.edges.push(Edge {
                    from,
                    to: node(code[to].path, Some(&u.name)),
                    tags: [kind(to), "code", "current"],
                    line: u.line,
                });
            }
        }
        self.edges.retain(|e| e.from != e.to);
    }

    /// The same links between groups of places, such as whole files. Counts what falls together.
    fn fold(
        &self,
        group: impl Fn(&str) -> String,
    ) -> BTreeMap<(String, String, [&'static str; 3]), usize> {
        let mut out = BTreeMap::new();
        for e in &self.edges {
            let (from, to) = (group(&e.from), group(&e.to));
            if from != to {
                *out.entry((from, to, e.tags)).or_default() += 1;
            }
        }
        out
    }
}

/// The names in source files, read by several threads. Leaves out what cannot be parsed.
pub(crate) fn read<'a>(all: Vec<(&'a str, &'a str)>) -> Vec<Parsed<'a>> {
    let one = |(path, text): &(&'a str, &'a str)| {
        let (found, uses) = names(path, text)?.ok()?;
        let imports = imports(text);
        Some(Parsed {
            path,
            found,
            uses,
            imports,
        })
    };
    let threads = std::thread::available_parallelism()
        .map_or(1, usize::from)
        .min(8);
    let size = all.len().div_ceil(threads).max(1);
    std::thread::scope(|s| {
        let parts = all.chunks(size);
        let parts: Vec<_> = parts
            .map(|part| s.spawn(move || part.iter().filter_map(one).collect::<Vec<_>>()))
            .collect();
        let all = parts.into_iter().map(|p| p.join().unwrap_or_default());
        all.flatten().collect()
    })
}

/// `text` between quotes, as DOT writes it.
fn quoted(text: &str) -> String {
    let text: String = text.chars().filter(|c| !c.is_control()).collect();
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

type Links = BTreeMap<(String, String, [&'static str; 3]), usize>;

fn dot(files: &Snapshot, links: &Links, start: Option<&str>) -> String {
    // The most common source and state are said once.
    let mut out = "digraph links {\n  edge [source=code state=current]\n".to_owned();
    let places: BTreeSet<_> = links.keys().flat_map(|(a, b, _)| [a, b]).collect();
    for place in places {
        let header = files.text(place).and_then(|t| Header::parse(t).ok());
        let mut what = Vec::new();
        if let Some((h, _)) = header {
            what.push(format!(
                "label={}",
                quoted(&format!("{} [{}] {}", h.code, h.status, h.title))
            ));
        }
        if start == Some(place) {
            what.push("root=true".to_owned());
        }
        if !what.is_empty() {
            let _ = writeln!(out, "  {} [{}]", quoted(place), what.join(" "));
        }
    }
    for ((from, to, [kind, source, state]), times) in links {
        let _ = write!(
            out,
            "  {} -> {} [label={}",
            quoted(from),
            quoted(to),
            quoted(kind)
        );
        if !matches!(*source, "" | "code") {
            let _ = write!(out, " source={}", quoted(source));
        }
        if !matches!(*state, "" | "current") {
            let _ = write!(out, " state={state}");
        }
        if *times > 1 {
            let _ = write!(out, " times={times}");
        }
        out += "]\n";
    }
    out + "}\n"
}

/// What a reader has to know about calls that are not in the graph.
fn unclear(graph: &Graph, start: Option<&str>) -> Vec<String> {
    let Some(start) = start else {
        let calls = report::count(graph.unclear.len(), "call");
        let all = (!graph.unclear.is_empty())
            .then(|| format!("{calls} whose name fits several places or an unknown object"));
        return all.into_iter().collect();
    };
    let own = |place: &str| place == start || file(place) == start;
    let from = graph.unclear.iter().filter(|(place, _)| own(place));
    let from: BTreeSet<_> = from.map(|(_, name)| name.as_str()).collect();
    let mut out = Vec::new();
    if !from.is_empty() {
        out.push(format!(
            "its calls to {}, which fit several places or an unknown object",
            reports::some(from.into_iter())
        ));
    }
    if let Some((_, name)) = start.split_once('#') {
        let to = graph
            .unclear
            .iter()
            .filter(|(place, n)| n == name && !own(place));
        let to: BTreeSet<_> = to.map(|(place, _)| file(place)).collect();
        if !to.is_empty() {
            out.push(format!(
                "calls to some {name} in {}, which may be this one",
                reports::some(to.into_iter())
            ));
        }
    }
    out
}

/// The links of the whole repository between files, or between folders if there are too many.
pub fn whole(files: &Snapshot, tags: &Tags) -> Result<String> {
    let mut graph = Graph::build(files, &Index::build(files));
    graph
        .edges
        .retain(|e| tags.admit(e.tags) && !e.from.contains("//") && !e.to.contains("//"));
    // Between whole folders only the kind matters.
    let mut pairs: BTreeMap<(&str, &str, &'static str), usize> = BTreeMap::new();
    for e in &graph.edges {
        *pairs
            .entry((file(&e.from), file(&e.to), e.tags[0]))
            .or_default() += 1;
    }
    pairs.retain(|(a, b, _), _| a != b);
    // Opens the folder that hides the most links, as long as the answer stays readable.
    let (mut open, mut tried) = (BTreeSet::from([""]), BTreeSet::new());
    let mut last = None;
    let shown = |open: &BTreeSet<&str>, path: &str| {
        let ends = path.match_indices('/').map(|(at, _)| at + 1);
        let closed = ends.map(|at| &path[..at]).find(|f| !open.contains(f));
        closed.map_or(path.len(), str::len)
    };
    loop {
        let (mut hidden, mut places) = (BTreeMap::new(), BTreeSet::new());
        for ((a, b, _), n) in &pairs {
            let (x, y) = (&a[..shown(&open, a)], &b[..shown(&open, b)]);
            places.extend([x, y]);
            if x == y {
                *hidden.entry(x).or_insert(0) += n;
            }
        }
        if places.len() > PLACES
            && let Some(last) = last.take()
        {
            open.remove::<str>(last);
            continue;
        }
        let next = hidden.into_iter().filter(|(f, _)| !tried.contains(f));
        let Some((next, _)) = next.max_by_key(|(_, n)| *n) else {
            break;
        };
        open.insert(next);
        tried.insert(next);
        last = Some(next);
    }
    let mut links = Links::new();
    let mut folders = false;
    for ((a, b, kind), n) in &pairs {
        let (x, y) = (&a[..shown(&open, a)], &b[..shown(&open, b)]);
        folders |= x.ends_with('/') || y.ends_with('/');
        if x != y {
            *links
                .entry((x.into(), y.into(), [kind, "", ""]))
                .or_default() += n;
        }
    }
    let mut omitted = Vec::new();
    if folders {
        omitted.push("links within the folders shown, see undercar links PATH --dot".to_owned());
    }
    omitted.extend(unclear(&graph, None));
    Ok(format!(
        "{}\n{}// {}\n",
        comment(files),
        dot(files, &links, None),
        omission(&omitted)
    ))
}

/// The state of the checkout, in a form that DOT ignores.
fn comment(files: &Snapshot) -> String {
    let lines = files.headline();
    let lines: Vec<_> = lines.lines().map(|l| format!("// {l}")).collect();
    lines.join("\n")
}

/// The place that an address means, and whether it is a whole file.
fn start(files: &Snapshot, index: &Index, raw: &str) -> Result<(String, bool)> {
    let target = address(files, index, raw)?;
    let Some((line, _)) = target.lines else {
        return Ok((target.path, true));
    };
    let name = match target.name() {
        Some(name) => Some(name.to_owned()),
        None => {
            let text = files.text(&target.path).unwrap_or_default();
            let found = names(&target.path, text).and_then(Result::ok);
            found.and_then(|(found, _)| around(&found, line).map(str::to_owned))
        }
    };
    let whole = name.is_none();
    Ok((node(&target.path, name.as_deref()), whole))
}

/// The links around one place, up to some steps away.
pub fn near(files: &Snapshot, raw: &str, depth: usize, tags: &Tags) -> Result<String> {
    if !std::ptr::eq(resolve(files, raw)?.0, files) {
        return Err("a graph starts in this repository. Run it there".into());
    }
    let index = Index::build(files);
    let (start, whole) = start(files, &index, raw)?;
    let mut graph = Graph::build(files, &index);
    graph.edges.retain(|e| tags.admit(e.tags));
    // Around a file, single functions would only add noise.
    let links = graph.fold(|n| {
        if whole {
            file(n).to_owned()
        } else {
            n.to_owned()
        }
    });
    let mut beside: BTreeMap<&str, Vec<_>> = BTreeMap::new();
    for key in links.keys() {
        beside.entry(&key.0).or_default().push(key);
        beside.entry(&key.1).or_default().push(key);
    }
    let mut seen = BTreeSet::from([start.as_str()]);
    let mut queue = VecDeque::from([(start.as_str(), 0)]);
    let mut left = BTreeSet::new();
    let mut hubs = BTreeSet::new();
    while let Some((at, far)) = queue.pop_front() {
        let all = beside.get(at).map_or(&[][..], Vec::as_slice);
        if far == depth {
            continue;
        }
        if far > 0 && all.len() > HUB {
            hubs.insert(at);
            continue;
        }
        let mut all: Vec<_> = all.iter().collect();
        // What people wrote and tests ran is rarer than calls, and says more.
        all.sort_by_key(|(_, _, [kind, _, state])| (*state != "current", *kind == "calls"));
        for (from, to, _) in all {
            let next = if from == at { to } else { from };
            if seen.contains(next.as_str()) {
                continue;
            }
            if seen.len() >= PLACES {
                left.insert(next);
                continue;
            }
            seen.insert(next);
            queue.push_back((next, far + 1));
        }
    }
    let shown = links.iter().filter(|((a, b, _), _)| {
        // Two neighbors that are linked to each other are another question at one step.
        let both = seen.contains(a.as_str()) && seen.contains(b.as_str());
        both && (depth > 1 || *a == start || *b == start)
    });
    let shown: Links = shown.map(|(k, n)| (k.clone(), *n)).collect();
    let mut omitted = Vec::new();
    if !left.is_empty() {
        omitted.push(format!(
            "{}, because an answer holds {PLACES}. --tag narrows it",
            report::count(left.len(), "more place")
        ));
    }
    if !hubs.is_empty() {
        let hubs: Vec<_> = hubs.into_iter().take(3).collect();
        omitted.push(format!(
            "what lies behind places with many links, such as {}",
            hubs.join(", ")
        ));
    }
    omitted.extend(unclear(&graph, Some(&start)));
    Ok(format!(
        "{}\n{}// {}\n",
        comment(files),
        dot(files, &shown, Some(&start)),
        omission(&omitted)
    ))
}

/// The shortest way from one place to another. It follows the direction of the links if it can.
pub fn way(files: &Snapshot, from: &str, to: &str, tags: &Tags) -> Result<String> {
    for raw in [from, to] {
        if !std::ptr::eq(resolve(files, raw)?.0, files) {
            return Err("a way starts and ends in this repository".into());
        }
    }
    let index = Index::build(files);
    let ((a, _), (b, _)) = (start(files, &index, from)?, start(files, &index, to)?);
    let mut graph = Graph::build(files, &index);
    graph.edges.retain(|e| tags.admit(e.tags));
    let mut inside: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut ends: BTreeMap<&str, Vec<(&str, &Edge)>> = BTreeMap::new();
    for e in &graph.edges {
        ends.entry(&e.from).or_default().push((&e.to, e));
        ends.entry(&e.to).or_default().push((&e.from, e));
        for n in [&e.from, &e.to] {
            inside.entry(file(n)).or_default().insert(n);
        }
    }
    let mut out = format!("{}\nfrom {a} to {b}\n\n", files.headline());
    // A file as start or end stands for everything in it.
    let of = |n: &str| -> BTreeSet<String> {
        let all = inside.get(n).into_iter().flatten().map(|s| (*s).to_owned());
        all.chain([n.to_owned()]).collect()
    };
    let (starts, goals) = (of(&a), of(&b));
    for (both, says) in [
        (false, "Every link leads towards the end."),
        (
            true,
            "No way follows the links in their direction, so some are read backwards. This shows a connection and not that one runs the other.",
        ),
    ] {
        let Some(steps) = search(&ends, &inside, &starts, &goals, both) else {
            continue;
        };
        let _ = writeln!(
            out,
            "found in {}. {says}\n",
            report::count(steps.len(), "step")
        );
        let mut at = String::new();
        for step in steps {
            match step {
                Step::Link(e, back) => {
                    let first = if back { &e.to } else { &e.from };
                    if at.is_empty() {
                        let _ = writeln!(out, "{}", said(files, first));
                    }
                    let [kind, source, state] = e.tags;
                    let turn = if back { "<-" } else { "->" };
                    let next = if back { &e.from } else { &e.to };
                    let _ = writeln!(
                        out,
                        "  {turn} {kind} ({source}, {state}), {}:{}",
                        file(&e.from),
                        e.line
                    );
                    let _ = writeln!(out, "{}", said(files, next));
                    at.clone_from(next);
                }
                Step::Same(from, next) => {
                    if at.is_empty() {
                        let _ = writeln!(out, "{}", said(files, from));
                    }
                    let _ = writeln!(out, "  same file");
                    let _ = writeln!(out, "{}", said(files, next));
                    next.clone_into(&mut at);
                }
            }
        }
        let _ = writeln!(out, "\n{}", omission(&unclear(&graph, None)));
        return Ok(out);
    }
    out += "No way is known. That does not prove that there is none: links from code miss calls through variables, callbacks and frameworks.\n";
    let _ = writeln!(out, "\n{}", omission(&unclear(&graph, None)));
    Ok(out)
}

fn said(files: &Snapshot, place: &str) -> String {
    match files.text(place).and_then(|t| Header::parse(t).ok()) {
        Some((h, _)) => format!("{} [{}] {}", h.code, h.status, h.title),
        None => place.to_owned(),
    }
}

enum Step<'a> {
    /// A link, and whether it is read against its direction.
    Link(&'a Edge, bool),
    Same(&'a str, &'a str),
}

fn search<'a>(
    ends: &BTreeMap<&'a str, Vec<(&'a str, &'a Edge)>>,
    inside: &BTreeMap<&'a str, BTreeSet<&'a str>>,
    starts: &'a BTreeSet<String>,
    goals: &BTreeSet<String>,
    both: bool,
) -> Option<Vec<Step<'a>>> {
    let mut before: HashMap<&str, Option<(&str, Step)>> = HashMap::new();
    let mut queue = VecDeque::new();
    for s in starts {
        before.insert(s, None);
        queue.push_back(s.as_str());
    }
    while let Some(at) = queue.pop_front() {
        if goals.contains(at) {
            let mut steps = Vec::new();
            let mut at = at;
            while let Some(Some((from, step))) = before.remove(at) {
                steps.push(step);
                at = from;
            }
            steps.reverse();
            return Some(steps);
        }
        let all = ends.get(at).map_or(&[][..], Vec::as_slice);
        if all.len() > HUB && both && !starts.contains(at) {
            continue;
        }
        let mut go = |next: &'a str, step: Step<'a>| {
            if !before.contains_key(next) {
                before.insert(next, Some((at, step)));
                queue.push_back(next);
            }
        };
        for (next, e) in all {
            let back = e.from != at;
            if !back || both {
                go(next, Step::Link(e, back));
            }
        }
        // A note about a whole file is about its functions, and the other way round.
        if both || !at.contains('#') {
            for next in inside.get(file(at)).into_iter().flatten() {
                if (*next == file(at)) != (at == file(at)) {
                    go(next, Step::Same(at, next));
                }
            }
        }
    }
    None
}
