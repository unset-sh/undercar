//! How a pull request should begin: what Undercar can say about the change, in five short parts,
//! with links to the lines that need eyes. The agent adds why it is needed and what changed.
use crate::{
    Result,
    finish::{Finish, Point, Verdict, Why, changed, explains, id, list, look, plain},
    links::Source,
    named::{Said, Test},
    proof::{Proof, prove},
    report::count,
    snapshot::Snapshot,
    symbols::{is_test, symbols},
};
use sha2::{Digest, Sha256};
use std::{
    fmt::Write,
    time::{Duration, Instant},
};

/// Links in one line. The rest is counted.
const LINKS: usize = 5;

/// What a second agent looked at, as far as this change goes.
enum Review {
    /// The files that changed since.
    Of(String, Vec<String>),
    None,
    /// The change needs none.
    Needless,
}

struct Page<'a> {
    now: &'a Snapshot,
    before: &'a Snapshot,
    all: &'a Finish,
    /// The repository's address on GitHub.
    web: Option<String>,
}

fn encoded(path: &str) -> String {
    let mut out = String::new();
    for b in path.bytes() {
        match b.is_ascii_alphanumeric() || b"/._~-".contains(&b) {
            true => out.push(b.into()),
            false => drop(write!(out, "%{b:02X}")),
        }
    }
    out
}

impl Page<'_> {
    /// A name with a link to its lines at this commit. What is gone is shown in the comparison
    /// of the two versions. Without a commit that holds it, the path has to do.
    fn link(&self, name: &str, path: &str, lines: Option<(usize, usize)>, gone: bool) -> String {
        let name = format!("`{}`", plain(name));
        let config = self.now.config.as_ref();
        if config.and_then(|c| c.on_branch(path)).is_some() {
            return name;
        }
        let file = self.now.files.get(path);
        let committed = match file {
            Some(file) => !file.uncommitted,
            None => !self.now.committed(path),
        };
        let commit = self.now.commit;
        let part = |letter: &str, (from, to)| match from == to {
            true => format!("{letter}{from}"),
            false => format!("{letter}{from}-{letter}{to}"),
        };
        match &self.web {
            Some(web) if committed && gone => {
                let sum = Sha256::digest(path.as_bytes());
                let file: String = sum.iter().map(|b| format!("{b:02x}")).collect();
                let lines = lines.map(|l| part("L", l)).unwrap_or_default();
                let since = self.before.commit;
                format!("[{name}]({web}/compare/{since}...{commit}#diff-{file}{lines})")
            }
            Some(web) if committed => {
                let lines = lines.map(|l| format!("#{}", part("L", l)));
                let lines = lines.unwrap_or_default();
                // Without this GitHub shows a document as a page that has no lines.
                let plain = if lines.is_empty() || !explains(path) {
                    ""
                } else {
                    "?plain=1"
                };
                format!(
                    "[{name}]({web}/blob/{commit}/{}{plain}{lines})",
                    encoded(path)
                )
            }
            _ if name == format!("`{}`", plain(path)) => name,
            _ => match lines {
                Some((from, _)) if !gone => format!("{name} (`{}:{from}`)", plain(path)),
                _ => format!("{name} (`{}`)", plain(path)),
            },
        }
    }

    fn test(&self, test: &Test) -> String {
        self.link(&test.name, &test.path, Some(test.lines), false)
    }

    fn tests<'t>(&self, tests: impl ExactSizeIterator<Item = &'t Test>) -> String {
        few(tests.map(|t| self.test(t)))
    }

    /// One line for each kind of thing that needs eyes, with its places.
    fn look_here(&self) -> Vec<String> {
        let (mut out, named) = self.all.wrong();
        // A failed test that was edited needs both lines.
        let said = |p: &Point| {
            p.why == Why::TestExtended || p.why != Why::TestEdited && named.contains(&p.what)
        };
        let points: Vec<_> = self.all.first.iter().filter(|p| !said(p)).collect();
        for same in points.chunk_by(|a, b| a.why == b.why) {
            let why = same[0].why;
            let places = same.iter().map(|p| {
                // A test has its file in front, which the link shows.
                let own = format!("{}#", p.path);
                let name = p.what.strip_prefix(&own).unwrap_or(&p.what);
                self.link(name, &p.path, p.lines, why.gone())
            });
            out.push(format!("{}: {}", why.text(), few(places)));
        }
        out
    }
}

/// The first of these, and how many more there are.
fn few(all: impl ExactSizeIterator<Item = String>) -> String {
    let more = all.len().saturating_sub(LINKS);
    let mut out = all.take(LINKS).collect::<Vec<_>>().join(", ");
    if more > 0 {
        let _ = write!(out, " and {more} more");
    }
    out
}

fn section(out: &mut String, title: &str, lines: &[String], ask: &str) {
    if lines.is_empty() && ask.is_empty() {
        return;
    }
    let _ = writeln!(out, "\n## {title}\n");
    for line in lines {
        let _ = writeln!(out, "- {line}");
    }
    if !ask.is_empty() {
        let _ = writeln!(out, "<!-- {ask} -->");
    }
}

/// Whether a file is part of what the program does, in a language that Undercar reads.
fn source(path: &str) -> bool {
    !is_test(path) && symbols(path, "").is_some()
}

fn write(page: &Page, proof: &std::result::Result<Proof, String>, review: &Review) -> String {
    let all = page.all;
    let (mut good, mut open, mut without) = (Vec::new(), Vec::new(), Vec::new());
    let mut passed = 0;
    for rule in &all.rules {
        for (test, said) in &rule.tests {
            if let Said::Unknown(why) = said {
                let test = plain(&id(test));
                open.push(format!("{}: `{test}` ({})", rule.code, plain(why)));
            }
        }
        let text = plain(&rule.text);
        if rule.tests.is_empty() && rule.wrong().is_empty() {
            without.push(format!("{}: {text}", rule.code));
        } else if !rule.tests.is_empty() && rule.tests.iter().all(|(_, s)| *s == Said::Passed) {
            let n = rule.tests.len();
            passed += n;
            good.push(format!("{}, {}: {text}", rule.code, count(n, "test")));
        }
    }

    let (mut checked, mut doubts) = (Vec::new(), Vec::new());
    let mut old = Vec::new();
    let mut untried = Vec::new();
    match proof {
        Ok(proof) => {
            if !proof.good.is_empty() {
                let tests = page.tests(proof.good.iter().map(|(t, _)| t));
                let n = count(proof.good.len(), "new or changed test");
                checked.push(format!("**{n} failed on the old code and passed on the new:** {tests}. Undercar ran both."));
            }
            if !proof.none.is_empty() {
                let tests = page.tests(proof.none.iter());
                let n = count(proof.none.len(), "new or changed test");
                doubts.push(format!("**{n} passed on the old code too,** which is no proof that this change works: {tests}."));
            }
            if !proof.new.is_empty() {
                let tests = page.tests(proof.new.iter());
                let n = count(proof.new.len(), "new or changed test");
                doubts.push(format!("**{n} could not be tried on the old code,** because it lacks what they call: {tests}."));
            }
            let line = |(t, why): &(Test, String)| format!("`{}`: `{}`", plain(&id(t)), plain(why));
            old.extend(proof.good.iter().map(line));
            untried.extend(proof.open.iter().map(line));
        }
        Err(why) => untried.push(plain(why)),
    }
    if !untried.is_empty() {
        doubts.push("**Not every new or changed test could be tried on the old code.** The reasons are below.".into());
    }
    if all.new.is_empty() && all.edited.is_empty() && all.changed.iter().any(|p| source(p)) {
        doubts.push("**No test is new or changed,** so none shows that this change works.".into());
    }
    if passed > 0 {
        checked.push(format!(
            "**The tests of the rules it touches pass:** {} for {}.",
            count(passed, "test"),
            count(good.len(), "rule")
        ));
    }
    if !open.is_empty() {
        doubts.push(format!(
            "**Not complete:** {} of touched rules could not run, so nothing is known about them.",
            count(open.len(), "test")
        ));
    }
    if !without.is_empty() {
        doubts.push(format!(
            "**{} that it touches {} no test,** so only reading shows whether they still hold.",
            count(without.len(), "rule"),
            if without.len() == 1 { "has" } else { "have" }
        ));
    }
    match review {
        Review::Of(commit, since) if since.is_empty() => {
            checked.push(format!("**Reviewed at {commit},** and no code changed since."));
        }
        Review::Of(commit, since) => {
            let files = few(since.iter().map(|p| page.link(p, p, None, !page.now.exists(p))));
            doubts.push(format!("**{} changed after the review** of {commit}: {files}.", count(since.len(), "file")));
        }
        Review::None => doubts.push("**No review is named.** <!-- After one: undercar check --summary --reviewed COMMIT -->".into()),
        Review::Needless => {}
    }
    if page.now.uncommitted > 0 {
        let n = count(page.now.uncommitted, "file");
        doubts.push(format!(
            "**{n} not committed,** so this page is not about a commit alone."
        ));
    }

    let mut out = String::new();
    section(
        &mut out,
        "Why",
        &[],
        "The problem in one or two sentences, in the person's words.",
    );
    section(
        &mut out,
        "What changed",
        &[],
        "A few bullets, first for the user. Mark what nobody asked for.",
    );
    section(&mut out, "Look here", &page.look_here(), "");
    section(
        &mut out,
        "Checked",
        &checked,
        "What else you really ran, with its result.",
    );
    section(&mut out, "Not certain", &doubts, "");
    let _ = writeln!(
        out,
        "\n<details><summary>What Undercar compared: {} changed since {}</summary>",
        count(all.changed.len(), "file"),
        &page.before.commit.to_string()[..7]
    );
    let new: Vec<_> = all
        .new
        .iter()
        .map(|t| format!("`{}`", plain(&id(t))))
        .collect();
    let more = all.first.iter().filter(|p| p.why == Why::TestExtended);
    let more = more.map(|p| format!("`{}`", plain(&p.what))).collect();
    let mut long = false;
    let parts = [
        ("What failed on the old code", old),
        ("Not tried on the old code", untried),
        ("Touched rules whose tests pass", good),
        ("Touched rules that no test names", without),
        ("Tests that Undercar could not run", open),
        ("New tests", new),
        ("Earlier tests that only got more lines", more),
    ];
    for (title, lines) in &parts {
        long |= list(&mut out, title, lines);
    }
    if parts.iter().all(|(_, lines)| lines.is_empty()) {
        out += "\nNo rule and no test was touched.\n";
    }
    if long {
        out += "\nThis is more than fits on one page. Smaller changes are easier to review.\n";
    }
    out += "\n</details>\n";
    out.trim_start().to_owned()
}

/// The page for the checkout since it left the main branch or a named commit, and whether the
/// tests of all touched rules are in order. `reviewed` is the commit that a second agent saw.
pub fn summary(
    now: &Snapshot,
    since: Option<&str>,
    reviewed: Option<&str>,
    limit: Duration,
) -> Result<(String, Verdict)> {
    let until = Instant::now() + limit;
    let before = Snapshot::at_in(now.root(), &now.base(since)?)?;
    let seen = reviewed
        .map(|c| Snapshot::at_in(now.root(), c))
        .transpose()?;
    let mut all = look(now, &before, limit);
    all.own(now);
    let files: Vec<_> = all.changed.iter().map(String::as_str).collect();

    let review = match &seen {
        _ if files.iter().all(|p| explains(p)) => Review::Needless,
        None => Review::None,
        Some(seen) => {
            let after = changed(now, seen);
            // What came in from the main branch is not part of this change.
            let after = after
                .into_iter()
                .filter(|p| files.contains(&p.as_str()) && !explains(p));
            Review::Of(seen.commit.to_string()[..7].to_owned(), after.collect())
        }
    };
    let tests = all.shown();
    let proof = match !tests.is_empty() && files.iter().any(|p| source(p)) {
        true => prove(now, &before, &files, &tests, until).map_err(|e| e.to_string()),
        false => Ok(Proof::default()),
    };
    let page = Page {
        now,
        before: &before,
        all: &all,
        web: now.page(),
    };
    Ok((write(&page, &proof, &review), all.verdict()))
}
