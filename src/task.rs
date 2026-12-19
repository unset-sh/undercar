//! Question-only selection over approved, pinned sources. No evaluation metadata.
use crate::passages::Passage;
use std::collections::BTreeSet;

// Match identifier components and simple word variants without a language model.
fn words(text: &str) -> BTreeSet<String> {
    const STOP: &[&str] = &[
        "the", "and", "for", "from", "what", "where", "which", "how", "why", "does", "should",
        "when", "before", "after", "with",
    ];
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|s| s.chars().count() >= 3)
        .map(str::to_lowercase)
        .filter(|s| !STOP.contains(&s.as_str()))
        .map(|s| s.chars().take(5).collect::<String>())
        .collect()
}

pub struct Task {
    terms: BTreeSet<String>,
    subject: BTreeSet<String>,
    pub locate: bool,
    tests: bool,
    rationale: bool,
}

impl Task {
    pub fn new(question: &str) -> Self {
        let tokens: BTreeSet<_> = question
            .split(|c: char| !c.is_alphanumeric())
            .map(str::to_lowercase)
            .collect();
        let any = |list: &[&str]| list.iter().any(|s| tokens.contains(*s));
        const TEST: &[&str] = &["test", "tests", "assertion", "assertions"];
        const LOCATION: &[&str] = &[
            "where",
            "function",
            "method",
            "symbol",
            "caller",
            "callers",
            "definition",
            "implementation",
            "class",
        ];
        let tests = any(TEST);
        let locate = tests || any(LOCATION);
        // Routing cues select the search mode, but cannot establish relevance.
        let subject = tokens
            .iter()
            .map(String::as_str)
            .filter(|t| {
                !TEST.contains(t) && !LOCATION.contains(t) && !matches!(*t, "cover" | "covers")
            })
            .flat_map(words)
            .collect();
        Self {
            terms: words(question),
            subject,
            locate,
            tests,
            rationale: any(&[
                "why", "decision", "tradeoff", "compare", "improve", "impact",
            ]),
        }
    }

    // Preserve the strongest BM25 pair. Use the last slot to fill gaps.
    // Prefer relevant decisions or measurements for questions about rationale.
    pub fn complement(&self, ranked: &mut [(f32, &Passage)], is_reason: impl Fn(&str) -> bool) {
        let slot = crate::MAX_HITS - 1;
        if ranked.len() <= slot {
            return;
        }
        let mut missing = self.terms.clone();
        for (_, p) in &ranked[..slot] {
            let used = words(&p.text);
            missing.retain(|term| !used.contains(term));
        }
        let mut best = (false, 0);
        let mut index = slot;
        for (i, (_, p)) in ranked.iter().enumerate().skip(slot) {
            let terms = words(&p.text);
            let added = missing.intersection(&terms).count();
            let reason = self.rationale && is_reason(&p.path) && !self.terms.is_disjoint(&terms);
            if (reason, added) > best {
                best = (reason, added);
                index = i;
            }
        }
        ranked[slot..=index].rotate_right(1);
    }

    pub fn code<'a>(&self, passages: &'a [Passage]) -> Vec<&'a Passage> {
        let mut hits = Vec::new();
        for p in passages {
            let names = words(&p.heading);
            let body = words(&p.text);
            let overlap = self.subject.intersection(&body).count();
            if overlap == 0 {
                continue;
            }
            let test = names.iter().any(|w| w.starts_with("test"))
                || p.text.trim_start().starts_with("#[test]");
            let score = (
                test == self.tests,
                self.subject.intersection(&names).count(),
                overlap,
            );
            hits.push((score, p));
        }
        hits.sort_by_key(|(score, _)| std::cmp::Reverse(*score));
        // A single definition usually suffices. Test questions can need multiple sites.
        hits.into_iter()
            .take(if self.tests { crate::MAX_HITS - 1 } else { 1 })
            .map(|(_, p)| p)
            .collect()
    }
}

// Split local source at common declaration boundaries, then cap long regions.
// These are verbatim line ranges, not a claim that we parsed a complete symbol.
pub fn code_passages(path: &str, source: &str) -> Vec<Passage> {
    let lines: Vec<_> = source.split_inclusive('\n').collect();
    let mut starts = vec![0];
    for (i, line) in lines.iter().enumerate().skip(1) {
        let s = line.trim_start();
        if s.starts_with("#[test]")
            || (lines[i - 1].trim() != "#[test]"
                && [
                    "fn ",
                    "pub fn ",
                    "def ",
                    "class ",
                    "function ",
                    "export function ",
                    "test(",
                ]
                .iter()
                .any(|prefix| s.starts_with(prefix)))
        {
            starts.push(i);
        }
    }
    starts.push(lines.len());
    let mut chunks = Vec::new();
    for pair in starts.windows(2) {
        for start in (pair[0]..pair[1]).step_by(64) {
            let end = (start + 64).min(pair[1]);
            let text = lines[start..end].concat();
            let heading = format!(
                "{} {}",
                path,
                lines[pair[0]..end]
                    .iter()
                    .take(2)
                    .copied()
                    .collect::<String>()
            );
            chunks.push(Passage {
                path: path.to_owned(),
                start: start + 1,
                end,
                bytes: text.lines().map(str::len).sum(),
                text,
                heading,
            });
        }
    }
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn complement_preserves_pair_and_promotes_new_evidence() {
        let docs = ["cache", "size", "cache size", "latency", "cache decision"]
            .map(|s| crate::passages::split(s, s).0.pop().unwrap());
        let mut ranked: Vec<_> = docs.iter().map(|p| (1.0, p)).collect();
        Task::new("cache size latency").complement(&mut ranked, |_| false);
        assert_eq!(ranked[0].1.text, "cache");
        assert_eq!(ranked[1].1.text, "size");
        assert_eq!(ranked[2].1.text, "latency");
        Task::new("Why this cache size?").complement(&mut ranked, |path| path == "cache decision");
        assert_eq!(ranked[2].1.text, "cache decision");
    }
}
