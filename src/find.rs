//! What agents read first: the answers of `overview`, `search` and `read`.
use crate::{
    Result,
    codes::{self, Code, type_number},
    header::Header,
    hook,
    links::{Index, Source, Trust},
    marks::Standing,
    passages::{self, Passage},
    report::{self, count, omission, place, resolve},
    snapshot::Snapshot,
    symbols::symbols,
    weigh,
};
use std::{
    collections::{BTreeMap, BTreeSet, HashSet},
    fmt::Write,
};
use tantivy::{
    Index as Words, TantivyDocument, Term,
    collector::TopDocs,
    doc,
    query::{BooleanQuery, BoostQuery, Query, TermQuery},
    schema::{Field, IndexRecordOption, STORED, Schema, TEXT, Value},
    tokenizer::TokenStream,
};

/// Results of one search. Each is a short excerpt, and `read` returns the rest.
const MAX_RESULTS: usize = 10;
const EXCERPT_LINES: usize = 8;
/// About 5,000 tokens. Clients cut longer answers, and then nobody says what is missing.
const MAX_READ: usize = 20_000;
const MAX_LINE: usize = 2_000;

/// Text with its line numbers, so that no line of a file can pass for Undercar's own words.
/// Returns the last line it had room for.
fn numbered(
    text: &str,
    (from, to): (usize, usize),
    (room, width): (usize, usize),
    out: &mut String,
) -> usize {
    let start = out.len();
    let mut last = from - 1;
    for (i, line) in text.lines().enumerate().take(to).skip(from - 1) {
        let end = line.floor_char_boundary(width);
        if out.len() - start + end > room && last >= from {
            break;
        }
        let cut = match line.len() - end {
            0 => String::new(),
            more => format!(" [{more} more bytes in this line]"),
        };
        let _ = writeln!(out, "{:>5}| {}{cut}", i + 1, &line[..end]);
        last = i + 1;
    }
    last
}

/// The earlier versions of a note.
pub fn versions(files: &Snapshot, raw: &str) -> Result<String> {
    let (there, rest) = resolve(files, raw)?;
    let target = report::address(there, &Index::build(there), rest)?;
    crate::history::versions(there, &target.path)
}

/// An old version. A note with a branch of its own is read there, and its code can be older.
fn read_old(files: &Snapshot, path: &str, commit: &str) -> Result<String> {
    let index = Index::build(files);
    let now = index.notes.get(path).and_then(|p| p.first());
    let now = now.map_or(path, String::as_str);
    let mut there = Snapshot::at_in(files.root(), commit)?;
    let on_branch = files.config.as_ref().and_then(|c| c.on_branch(now));
    let (Some(inside), None) = (on_branch, &there.config) else {
        return read(&there, path);
    };
    there.name.clone_from(&files.name);
    let code = Code::of_file(now);
    let was = files.text(now).and_then(|t| Header::parse(t).ok());
    let was = was.map(|(h, _)| h.was).unwrap_or_default();
    let mine = |p: &&String| {
        let named = Code::of_file(p).filter(|_| p.ends_with(".md"));
        *p == inside
            || named.is_some_and(|c| Some(&c) == code.as_ref() || was.contains(&c.to_string()))
    };
    let old = there.files.keys().find(mine);
    let old = old.ok_or_else(|| format!("{path} did not exist at {commit}"))?;
    let text = read(&there, old)?;
    let today = files.text(now) == there.text(old);
    let what = match today {
        true => "This is also today's version.",
        false => "This is an old version. It may no longer hold.",
    };
    Ok(format!("{what}\n{text}"))
}

/// Returns the text of a file, lines, function or note, with what is known about it.
pub fn read(files: &Snapshot, raw: &str) -> Result<String> {
    // `path@commit` reads an old version. A path can contain an @ itself.
    let old = raw.rsplit_once('@').filter(|_| files.text(raw).is_none());
    // So can a heading.
    let heading = || {
        let (there, rest) = resolve(files, raw).ok()?;
        report::address(there, &Index::build(there), rest).ok()
    };
    let old = old.filter(|_| !raw.contains('#') || heading().is_none());
    if let Some((path, commit)) = old {
        if path.contains("//") {
            return Err("old versions can only be read in this repository".into());
        }
        return read_old(files, path, commit);
    }
    let (there, rest) = resolve(files, raw)?;
    let index = Index::build(there);
    let target = report::address(there, &index, rest)?;
    let path = &target.path;
    let file = &there.files[path];
    let text = file
        .text
        .as_deref()
        .map_err(|why| format!("{path} was not read: {why}"))?;
    let total = text.lines().count();
    let lines = target.lines.unwrap_or((1, total));
    let mut out = format!("{}\n\n{}", files.headline(), place(path, target.lines));
    if !std::ptr::eq(files, there) {
        let _ = write!(out, " in {}", there.state());
    }
    if let Some(name) = &target.name {
        let _ = write!(out, ", {name}");
    }
    if file.uncommitted {
        out += ", not committed";
    }
    out += "\n";
    if let Ok((h, _)) = Header::parse(text) {
        let _ = writeln!(out, "{} [{}] {}, id {}", h.code, h.status, h.title, h.id);
        if h.is_archived() {
            out += "This note is no longer current. undercar links shows what replaced it, if it says so.\n";
        } else {
            let standing = Standing::of(there, text, &h);
            let _ = writeln!(
                out,
                "{}",
                hook::standing(there, &index, path, &h, &standing)
            );
            if let Some(doubt) = standing.warning(&h.code) {
                let _ = writeln!(out, "{doubt}");
            }
        }
    }
    let mut trust: BTreeMap<Trust, usize> = BTreeMap::new();
    for link in index.from(path).filter(|l| l.pin.is_some()) {
        *trust.entry(link.trust).or_default() += 1;
    }
    if !trust.is_empty() {
        let list: Vec<_> = trust.iter().map(|(t, n)| format!("{n} {t}")).collect();
        let _ = writeln!(out, "its citations: {}", list.join(", "));
    }
    let into = index.to(path).count();
    if into > 0 {
        let _ = writeln!(out, "{} to this file, see links", count(into, "link"));
    }
    out += "\n";
    let last = numbered(text, lines, (MAX_READ, MAX_LINE), &mut out);
    let mut omitted = Vec::new();
    if last < lines.1 {
        let prefix = raw.strip_suffix(rest).unwrap_or_default();
        omitted.push(format!(
            "lines {}-{}, read {prefix}{path}:{}-{}",
            last + 1,
            lines.1,
            last + 1,
            lines.1
        ));
    }
    let _ = writeln!(out, "\n{}", omission(&omitted));
    Ok(out)
}

/// Limits a search. An empty filter lets everything through.
#[derive(Default)]
pub struct Filter {
    /// A component such as `02-03-01`, or the start of one, such as `02`.
    pub component: Option<String>,
    /// A note type, `document` for other Markdown, or `code`.
    pub kind: Option<String>,
    pub status: Option<String>,
    /// One of `[tags]` in `.undercar.toml`.
    pub tag: Option<String>,
    pub repository: Option<String>,
}

/// What a file is, for filters and for the first line of a result.
struct Item {
    title: Option<String>,
    status: Option<String>,
    component: Option<String>,
    tags: Vec<String>,
    kind: String,
}

/// Endings of files that hold data or are generated. They are link targets only.
const DATA: [&str; 12] = [
    "csv", "tsv", "json", "jsonl", "lock", "svg", "snap", "map", "sum", "xml", "ipynb", "min.js",
];

fn item(path: &str, text: &str) -> Item {
    if path.ends_with(".md")
        && let Ok((h, _)) = Header::parse(text)
    {
        let code = Code::parse(&h.code);
        return Item {
            title: Some(format!("{} [{}] {}", h.code, h.status, h.title)),
            component: code.as_ref().map(|c| c.component.clone()),
            tags: h.tags,
            kind: code.map_or("000", |c| c.kind).to_owned(),
            status: Some(h.status),
        };
    }
    let document = [".md", ".mdx", ".rst", ".txt", ".adoc"];
    let document = document.iter().any(|e| path.ends_with(e));
    Item {
        title: None,
        status: None,
        component: None,
        tags: Vec::new(),
        kind: if document { "document" } else { "code" }.to_owned(),
    }
}

impl Filter {
    /// Unknown values are errors, because an empty answer would look like a fact.
    fn check(&self, files: &Snapshot) -> Result<Self> {
        let kind = match self.kind.as_deref() {
            None | Some("document" | "code") => self.kind.clone(),
            Some(raw) => {
                let names = codes::TYPES.iter().map(|t| t.name);
                let names: Vec<_> = names.collect();
                let error = || format!("no type {raw:?}. Use code, document, {}", names.join(", "));
                Some(type_number(raw).ok_or_else(error)?.to_owned())
            }
        };
        if let Some(status) = &self.status
            && !crate::header::STATUSES.contains(&status.as_str())
        {
            let list = crate::header::STATUSES.join(", ");
            return Err(format!("no status {status:?}. Use {list}").into());
        }
        if let Some(component) = &self.component {
            let known = files.config.iter().flat_map(|c| c.components.keys());
            if !known.into_iter().any(|c| within(c, component)) {
                return Err(
                    format!("no component {component:?}. undercar codes lists them").into(),
                );
            }
        }
        if let Some(tag) = &self.tag {
            let mut known = files.config.iter().flat_map(|c| c.tags.keys());
            if !known.any(|t| t == tag) {
                return Err(format!("no tag {tag:?}. undercar codes lists them").into());
            }
        }
        Ok(Self {
            kind,
            component: self.component.clone(),
            status: self.status.clone(),
            tag: self.tag.clone(),
            repository: self.repository.clone(),
        })
    }

    fn admits(&self, item: &Item) -> bool {
        let component = |want: &String| item.component.as_ref().is_some_and(|c| within(c, want));
        let kind = |want: &String| {
            // 300 stands for every kind of result.
            let group = want.strip_suffix("00").filter(|g| g.len() == 1);
            item.kind == *want || group.is_some_and(|g| item.kind.starts_with(g))
        };
        let tag = |want: &String| item.tags.contains(want);
        self.component.as_ref().is_none_or(component)
            && self.kind.as_ref().is_none_or(kind)
            && self.tag.as_ref().is_none_or(tag)
    }

    fn admits_status(&self, item: &Item) -> bool {
        match (&self.status, &item.status) {
            (Some(want), have) => have.as_ref() == Some(want),
            (None, Some(have)) => have != "archived",
            (None, None) => true,
        }
    }
}

/// Whether a component is `group` or lies in it. `02`, `02-03` and `02-00-00` hold `02-03-01`.
fn within(component: &str, group: &str) -> bool {
    let mut group = group;
    while let Some(parent) = group.strip_suffix("-00") {
        group = parent;
    }
    let rest = component.strip_prefix(group);
    !group.is_empty() && rest.is_some_and(|r| r.is_empty() || r.starts_with('-'))
}

/// Splits code at empty lines before unindented lines, so that functions mostly stay whole.
fn code_passages(path: &str, text: &str) -> Vec<Passage> {
    const LINES: usize = 40;
    let lines: Vec<_> = text.split_inclusive('\n').collect();
    let mut out = Vec::new();
    let mut start = 0;
    for end in 1..=lines.len() {
        let own = |l: &&str| !l.starts_with([' ', '\t', '}', ')', ']']) && !l.trim().is_empty();
        let edge = lines[end - 1].trim().is_empty() && lines.get(end).is_some_and(own);
        let long = end - start;
        if end == lines.len() || (edge && long >= LINES / 2) || long >= 2 * LINES {
            let text = lines[start..end].concat();
            out.push(Passage {
                path: path.to_owned(),
                start: start + 1,
                end,
                bytes: text.len(),
                text,
                heading: String::new(),
            });
            start = end;
        }
    }
    out
}

/// `readBlob` is also found by its parts.
fn parts(text: &str) -> String {
    let mut out = String::new();
    let mut lower = false;
    for c in text.chars() {
        if c.is_uppercase() && lower {
            out.push(' ');
        }
        lower = c.is_lowercase();
        out.push(c);
    }
    out
}

/// Words that say nothing about the subject of a question.
const STOP: [&str; 34] = [
    "a", "an", "and", "are", "as", "at", "be", "by", "can", "do", "does", "for", "from", "how",
    "i", "if", "in", "is", "it", "must", "of", "on", "or", "should", "that", "the", "to", "what",
    "when", "where", "which", "why", "with", "would",
];

/// The words of a text, also those inside a name such as `readBlob`.
fn words(text: &str) -> impl Iterator<Item = String> {
    let text = format!("{text} {}", parts(text)).to_lowercase();
    let words = text.split(|c: char| !c.is_alphanumeric());
    let words: Vec<_> = words.filter(|w| !w.is_empty()).map(str::to_owned).collect();
    words.into_iter()
}

/// The words of a question that say something about its subject.
fn asked(question: &str) -> HashSet<String> {
    words(question)
        .filter(|w| !STOP.contains(&w.as_str()))
        .collect()
}

fn shares(text: &str, terms: &HashSet<String>) -> bool {
    words(text).any(|w| terms.contains(&w))
}

struct Hit {
    title: Option<String>,
    passage: Passage,
}

/// One repository's matches, best first.
struct Found {
    hits: Vec<Hit>,
    /// Matching passages left out by a filter, and by an old status.
    filtered: usize,
    old: usize,
    data: usize,
    terms: HashSet<String>,
}

/// The texts that share words with a question, best first, by a name and a body.
pub(crate) fn order(texts: &[(String, String)], question: &str) -> Result<Vec<usize>> {
    let mut schema = Schema::builder();
    let name = schema.add_text_field("name", TEXT);
    let body = schema.add_text_field("body", TEXT);
    let ordinal = schema.add_u64_field("ordinal", STORED);
    let index = Words::create_in_ram(schema.build());
    let mut writer = index.writer_with_num_threads(1, 50_000_000)?;
    for (at, (title, text)) in texts.iter().enumerate() {
        writer.add_document(doc!(
            ordinal => at as u64,
            name => parts(title),
            body => parts(text),
        ))?;
    }
    writer.commit()?;
    let mut terms = HashSet::new();
    let mut add = |text: &str| -> Result<()> {
        index
            .tokenizer_for_field(body)?
            .token_stream(text)
            .process(&mut |t| {
                if !STOP.contains(&t.text.as_str()) {
                    terms.insert(t.text.clone());
                }
            });
        Ok(())
    };
    add(question)?;
    add(&parts(question))?;
    let term = |field: Field, word: &String, boost: f32| -> Box<dyn Query> {
        let term = Term::from_field_text(field, word);
        let query = TermQuery::new(term, IndexRecordOption::WithFreqs);
        Box::new(BoostQuery::new(Box::new(query), boost))
    };
    let query = terms
        .iter()
        .flat_map(|w| [term(name, w, 2.0), term(body, w, 1.0)]);
    let query = BooleanQuery::union(query.collect());
    let searcher = index.reader()?.searcher();
    let all = TopDocs::with_limit(texts.len().max(1)).order_by_score();
    let mut order = Vec::new();
    for (score, at) in searcher.search(&query, &all)? {
        let doc: TantivyDocument = searcher.doc(at)?;
        let at = doc.get_first(ordinal).and_then(|v| v.as_u64());
        order.push((score, at.ok_or("missing ordinal")? as usize));
    }
    // Equal scores keep the order of the files, so that the answer never varies.
    order.sort_by(|(a, x), (b, y)| b.total_cmp(a).then(x.cmp(y)));
    Ok(order.into_iter().map(|(_, at)| at).collect())
}

fn rank(files: &Snapshot, question: &str, filter: &Filter) -> Result<Found> {
    let mut found = Found {
        hits: Vec::new(),
        filtered: 0,
        old: 0,
        data: 0,
        terms: asked(question),
    };
    let (mut texts, mut any) = (Vec::new(), false);
    for (path, text) in files.texts() {
        if DATA.iter().any(|e| path.ends_with(&format!(".{e}"))) {
            found.data += 1;
            continue;
        }
        let item = item(path, text);
        let split = match path.ends_with(".md") {
            true => passages::split(path, text),
            false => code_passages(path, text),
        };
        let current = filter.admits_status(&item);
        let out = !filter.admits(&item) || (filter.status.is_some() && !current);
        for passage in split {
            let title = item.title.as_deref().unwrap_or_default();
            let name = format!("{path} {title} {}", passage.heading);
            let terms = &found.terms;
            let shared = || shares(&name, terms) || shares(&passage.text, terms);
            if out {
                found.filtered += usize::from(shared());
            } else if !current {
                found.old += usize::from(shared());
            } else {
                any = any || shared();
                texts.push((name, passage.text.clone()));
                let title = item.title.clone();
                found.hits.push(Hit { title, passage });
            }
        }
    }
    // The models find something for any text. If no passage has a word of it, that is no match.
    let order = match any {
        true => weigh::order(&texts, question)?,
        false => Vec::new(),
    };
    let path = |at: &usize| found.hits[*at].passage.path.as_str();
    let paths: Vec<_> = order.iter().map(path).collect();
    let tests = found.terms.iter().any(|w| w.starts_with("test"));
    let places = weigh::spread(&paths, tests, weigh::asks_for_a_note(question));
    let mut hits: Vec<_> = found.hits.into_iter().map(Some).collect();
    let places = places.into_iter().filter_map(|at| hits[order[at]].take());
    found.hits = places.collect();
    Ok(found)
}

/// The few lines of a passage that hold most of the words asked for.
fn excerpt(p: &Passage, terms: &HashSet<String>) -> (usize, usize) {
    let words = |line: &str| -> BTreeSet<String> {
        let line = parts(line).to_lowercase();
        let words = line.split(|c: char| !c.is_alphanumeric());
        words
            .filter(|w| terms.contains(*w))
            .map(str::to_owned)
            .collect()
    };
    let lines: Vec<_> = p.text.lines().map(words).collect();
    let mut best = (0, 0);
    for start in 0..lines.len() {
        let window = &lines[start..(start + EXCERPT_LINES).min(lines.len())];
        let score = window.iter().flatten().collect::<BTreeSet<_>>().len();
        if score > best.0 {
            best = (score, start);
        }
    }
    let start = p.start + best.1;
    (start, (start + EXCERPT_LINES - 1).min(p.end))
}

/// The innermost function or type around these lines.
fn around(path: &str, text: &str, lines: (usize, usize)) -> Option<String> {
    let all = symbols(path, text)?.ok()?;
    let holds = all
        .iter()
        .filter(|s| s.lines.0 <= lines.1 && s.lines.1 >= lines.0);
    let best = holds.min_by_key(|s| (s.lines.0.abs_diff(lines.0), s.lines.1 - s.lines.0))?;
    Some(format!("{} {}", best.kind, best.name))
}

/// Ranks passages from notes, documents and code. The agent's own repository gets two of
/// every three places.
pub fn search(files: &Snapshot, question: &str, filter: &Filter) -> Result<String> {
    if question.trim().is_empty() {
        return Err("ask a question, or give words to look for".into());
    }
    let question = question.trim();
    if Code::parse(question).is_some() || files.files.contains_key(question) {
        return read(files, question);
    }
    if let Some(number) = question.strip_prefix('#').and_then(|n| n.parse().ok()) {
        let pages = files.github.as_ref();
        let pages =
            pages.ok_or("GitHub is not connected. A person can run undercar connect github")?;
        return Ok(format!("{}\n{}", files.headline(), pages.show(number)?));
    }
    let asked = [
        &filter.kind,
        &filter.component,
        &filter.status,
        &filter.repository,
    ];
    let plain = asked.iter().all(|f| f.is_none());
    let filter = filter.check(files)?;
    let wanted = |name: &str| {
        let only = filter.repository.as_ref();
        only.is_none_or(|r| r.eq_ignore_ascii_case(name))
    };
    let everywhere = std::iter::once(files).chain(files.others.iter().map(|o| &**o));
    let places: Vec<&Snapshot> = everywhere.filter(|f| wanted(&f.name)).collect();
    if places.is_empty() {
        let name = filter.repository.unwrap_or_default();
        return Err(format!("{name} is not connected. undercar status lists them").into());
    }
    let mut found = Vec::new();
    for place in &places {
        found.push(rank(place, question, &filter)?);
    }
    let mut lists: Vec<_> = found
        .iter_mut()
        .map(|f| std::mem::take(&mut f.hits))
        .collect();
    let mut left: Vec<_> = lists.iter_mut().map(|l| l.drain(..).peekable()).collect();
    let mut chosen: Vec<(usize, Hit)> = Vec::new();
    // Scores of two repositories cannot be compared, so they take turns.
    let mut guest = 1;
    while chosen.len() < MAX_RESULTS {
        let others = left.len() - 1;
        let turn = (0..others).map(|i| 1 + (guest - 1 + i) % others);
        let turn: Vec<usize> = match chosen.len() % 3 {
            2 => turn.chain([0]).collect(),
            _ => std::iter::once(0).chain(turn).collect(),
        };
        let Some(at) = turn.into_iter().find(|i| left[*i].peek().is_some()) else {
            break;
        };
        if at > 0 {
            guest = at % others + 1;
        }
        chosen.extend(left[at].next().map(|hit| (at, hit)));
    }
    let mut out = format!("{}\nsearch for {question:?}\n", files.headline());
    let mut indexes = BTreeMap::new();
    for (n, (at, hit)) in chosen.iter().enumerate() {
        let (p, there) = (&hit.passage, places[*at]);
        let lines = excerpt(p, &found[*at].terms);
        let path = match std::ptr::eq(there, files) {
            true => p.path.clone(),
            false => crate::links::abroad(&there.name, &p.path),
        };
        let _ = write!(out, "\n{}. ", n + 1);
        if let Some(title) = &hit.title {
            let index = indexes.entry(at).or_insert_with(|| Index::build(there));
            let old = hook::citations(there, index, &p.path);
            let _ = write!(out, "{title}{old}\n   ");
        }
        out += &place(&path, Some((p.start, p.end)));
        let text = there.text(&p.path).unwrap_or_default();
        let within = match p.heading.is_empty() {
            true => around(&p.path, text, lines),
            false => p.heading.lines().next_back().map(|h| {
                let last = h.rsplit(" / ").next().unwrap_or(h);
                last.trim_start_matches(['#', ' ']).to_owned()
            }),
        };
        if let Some(within) = within
            && !hit.title.as_ref().is_some_and(|t| t.ends_with(&within))
        {
            let _ = write!(out, ", {within}");
        }
        if there.files[&p.path].uncommitted {
            out += ", not committed";
        }
        out += "\n";
        if let Ok((h, _)) = Header::parse(text)
            && let Some(doubt) = Standing::of(there, text, &h).warning(&h.code)
        {
            let _ = writeln!(out, "   {doubt}");
        }
        // A long line must not crowd out the other results.
        numbered(text, lines, (1_000, 400), &mut out);
    }
    let mut omitted = Vec::new();
    for ((place, rest), found) in places.iter().zip(&mut left).zip(&found) {
        let more = rest.count();
        if more > 0 {
            omitted.push(format!(
                "{} in {} that ranked lower",
                count(more, "passage"),
                place.name
            ));
        }
        let mut say = |n: usize, what: &str| {
            if n > 0 {
                omitted.push(format!(
                    "{} in {} {what}",
                    if n == 1 {
                        "1 match".to_owned()
                    } else {
                        format!("{n} matches")
                    },
                    place.name
                ));
            }
        };
        say(found.filtered, "that the filters removed");
        say(found.old, "from archived notes, see status");
        if found.data > 0 {
            omitted.push(format!(
                "{} in {}",
                count(found.data, "data file"),
                place.name
            ));
        }
    }
    if chosen.is_empty() {
        out += "\nno match. Use other words, or search the text of the files directly\n";
    }
    if let Some(pages) = files.github.as_ref().filter(|_| plain) {
        let more = pages.search(question)?;
        if !more.is_empty() {
            out += "\n";
            out += &more;
        }
    }
    let _ = writeln!(out, "\n{}", omission(&omitted));
    Ok(out)
}

/// The notes that a filter admits, one per line. Without one, all that are not archived.
pub fn list(files: &Snapshot, filter: &Filter) -> Result<String> {
    let filter = filter.check(files)?;
    let mut found = BTreeMap::new();
    let mut old = 0;
    for (path, text) in files.texts() {
        let item = item(path, text);
        let Some(title) = item.title.as_ref().filter(|_| filter.admits(&item)) else {
            continue;
        };
        if !filter.admits_status(&item) {
            old += usize::from(filter.status.is_none());
            continue;
        }
        let tags = match item.tags.is_empty() {
            true => String::new(),
            false => format!(", {}", item.tags.join(", ")),
        };
        found.insert(title.clone(), format!("{title} ({path}{tags})"));
    }
    let mut out = format!("{}\n\n", files.headline());
    for line in found.values() {
        let _ = writeln!(out, "{line}");
    }
    if found.is_empty() {
        out += "no such note\n";
    }
    let more = || count(old, "archived note") + ", see --status archived";
    let omitted: Vec<_> = (old > 0).then(more).into_iter().collect();
    let _ = writeln!(out, "\n{}", omission(&omitted));
    Ok(out)
}

/// What a repository holds and how far its notes can be trusted, for the start of a session.
pub fn overview(files: &Snapshot) -> Result<String> {
    let index = Index::build(files);
    let mut out = files.headline() + "\n";
    let mut notes: BTreeMap<String, usize> = BTreeMap::new();
    let (mut folders, mut unpinned) = (BTreeMap::new(), 0);
    let is_note = |path: &str| files.text(path).is_some_and(|t| Header::parse(t).is_ok());
    for path in files.files.keys() {
        let top = path.split_once('/').map_or("(top)", |(top, _)| top);
        *folders.entry(top).or_insert(0) += 1;
        if path.ends_with(".md") && is_note(path) {
            if let Some(code) = Code::of_file(path) {
                *notes.entry(code.component).or_default() += 1;
            }
            unpinned += usize::from(index.from(path).all(|l| l.pin.is_none()));
        }
    }
    let list: Vec<_> = folders.iter().map(|(f, n)| format!("{f} {n}")).collect();
    let _ = writeln!(out, "\nfiles by folder: {}", list.join(", "));
    if let Some(config) = &files.config {
        let total = notes.values().sum();
        let _ = writeln!(
            out,
            "\n{} in {}/. A code is {}-SS-SS-CC-TTT-NNN: component, type, number.",
            count(total, "note"),
            config.notes,
            config.product
        );
        for (code, c) in &config.components {
            let n = notes.get(code).copied().unwrap_or(0);
            let _ = writeln!(out, "  {code} {} ({n}): {}", c.name, c.holds);
        }
        let types = codes::TYPES
            .iter()
            .map(|t| format!("{} {}", t.number, t.name));
        let _ = writeln!(out, "types: {}", types.collect::<Vec<_>>().join(", "));
        if total > 0 {
            let _ = writeln!(
                out,
                "{} cite no pinned source, so nothing shows whether they are out of date",
                count(unpinned, "note")
            );
        }
    } else {
        out += "\nno .undercar.toml, so notes have no codes here. A person can run undercar init\n";
    }
    let trust = |want| {
        let pinned = index.links.iter().filter(|l| l.pin.is_some());
        pinned.filter(|l| l.trust == want).count()
    };
    let _ = writeln!(
        out,
        "\ncitations of code: {} exact, {} moved, {} changed, {} gone, {} unverified. check lists them",
        trust(Trust::Exact),
        trust(Trust::Moved),
        trust(Trust::Changed),
        trust(Trust::Gone),
        trust(Trust::Unverified)
    );
    Ok(out)
}
