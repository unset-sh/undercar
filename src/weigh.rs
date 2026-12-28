//! Ranks passages by the words of a question and by its meaning. Two models do this, and both are
//! part of the program and run on this machine. The small one is a table that says how much each
//! piece of a word counts and which others are near it: `delete` also finds `remove`. The larger
//! one also finds a passage that shares no word with the question.
use crate::{Result, codes::Code, symbols::is_test};
use model2vec_rs::{model::StaticModel, sparse::SparseStaticModel};
use std::{collections::HashMap, sync::LazyLock, thread};

static WORDS: LazyLock<SparseStaticModel> = LazyLock::new(|| {
    let model = SparseStaticModel::from_bytes(
        include_bytes!("../vendor/shimmer/tokenizer.json"),
        include_bytes!("../vendor/shimmer/model.safetensors"),
        include_bytes!("../vendor/shimmer/config.json"),
    );
    model.expect("the model is part of Undercar")
});

static MEANING: LazyLock<StaticModel> = LazyLock::new(|| {
    let model = StaticModel::from_bytes(
        include_bytes!("../vendor/blink/tokenizer.json"),
        include_bytes!("../vendor/blink/model.safetensors"),
        include_bytes!("../vendor/blink/config.json"),
        None,
    );
    model.expect("the model is part of Undercar")
});

/// How little one place in a list counts. It is the usual value where ranked lists are joined.
const PLACE: f32 = 61.0;
/// How many places of a list can still change.
const FIRST: usize = 50;
/// Characters of a file that are compared.
const LONG: usize = 60_000;

/// The texts that fit a question, best first, by a name and a body.
pub(crate) fn order(texts: &[(String, String)], question: &str) -> Result<Vec<usize>> {
    // A single name has no meaning that its letters don't show.
    if !question.trim().contains(char::is_whitespace) {
        return by_words(texts, question);
    }
    // An error of the library cannot leave a thread, so only this list is made in one.
    let (words, meaning) = thread::scope(|all| {
        let meaning = all.spawn(|| by_meaning(texts, question));
        (by_words(texts, question), meaning.join())
    });
    let meaning = meaning.map_err(|_| "cannot compare the meaning of the passages")?;
    Ok(join([words?, meaning], texts.len()))
}

/// One list from two, by the places in each. Only the first 50 of a list count, or else a text
/// that is mediocre in both would come before one that is good in one of them.
fn join(lists: [Vec<usize>; 2], len: usize) -> Vec<usize> {
    let mut scores = vec![0.0; len];
    for list in &lists {
        for (place, at) in list.iter().take(FIRST).enumerate() {
            scores[*at] += 1.0 / (PLACE + place as f32);
        }
    }
    let mut out = sorted(&scores);
    for at in lists.into_iter().flatten() {
        if scores[at] == 0.0 {
            // Counts it as told.
            scores[at] = 1.0;
            out.push(at);
        }
    }
    out
}

fn by_meaning(texts: &[(String, String)], question: &str) -> Vec<usize> {
    // The title of a note says what all of its passages are about. Where someone looks for code, it
    // would only bring more notes to the front.
    let titles = asks_for_a_note(question);
    let whole = |(name, body): &(String, String)| match name.split_once(' ') {
        Some((path, title)) if titles && Code::of_file(path).is_some() => {
            format!("{title}\n{body}")
        }
        _ => body.clone(),
    };
    let bodies: Vec<_> = texts.iter().map(whole).collect();
    let rows = MEANING.encode_flat(&bodies);
    let asked = MEANING.encode_single(question);
    let near = |row: &[f32]| row.iter().zip(&asked).map(|(a, b)| a * b).sum();
    let scores: Vec<_> = rows.chunks(MEANING.dim()).map(near).collect();
    sorted(&scores)
}

/// The texts that are most like one of some others: the place of each, of the one that it is like,
/// and how much.
pub(crate) fn alike(texts: &[&str], to: &[usize], most: usize) -> Vec<(usize, usize, f32)> {
    // The end of a very long file says little more about it.
    let short = |text: &&str| text[..text.floor_char_boundary(LONG)].to_owned();
    let texts: Vec<_> = texts.iter().map(short).collect();
    let rows = MEANING.encode_flat_with_args(&texts, None, Some(true));
    let row = |at: usize| &rows[at * MEANING.dim()..(at + 1) * MEANING.dim()];
    let near = |a: usize, b: usize| row(a).iter().zip(row(b)).map(|(a, b)| a * b).sum::<f32>();
    let best = |at: usize| {
        let all = to.iter().map(|other| (*other, near(at, *other)));
        all.max_by(|a, b| a.1.total_cmp(&b.1))
    };
    let all = (0..texts.len()).filter_map(|at| Some((at, best(at)?)));
    let mut all: Vec<_> = all.map(|(at, (other, score))| (at, other, score)).collect();
    all.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
    all.truncate(most);
    all
}

fn by_words(texts: &[(String, String)], question: &str) -> Result<Vec<usize>> {
    let config = WORDS.config().ok_or("the model has no settings")?;
    let (k1, length, pool) = (config.k1, config.length_exponent, config.pool_exponent);
    let bodies = texts.iter().map(|(name, body)| format!("{body} {name}"));
    let bodies: Vec<_> = bodies.collect();
    let rows = WORDS.encode_document(&bodies, None, k1, length, pool);
    let rows = rows.map_err(|e| format!("cannot weigh the passages: {e:#}"))?;
    let asked = WORDS.encode_query(&[question], None, 1.0);
    let asked = asked.map_err(|e| format!("cannot weigh the question: {e:#}"))?;
    let mut weights = vec![0.0; WORDS.dim()];
    for (at, weight) in asked.indices.iter().zip(&asked.data) {
        weights[*at as usize] = *weight;
    }
    let score = |ends: &[usize]| {
        let row = ends[0]..ends[1];
        let row = rows.indices[row.clone()].iter().zip(&rows.data[row]);
        row.map(|(at, weight)| weights[*at as usize] * weight).sum()
    };
    let scores: Vec<_> = rows.indptr.windows(2).map(score).collect();
    Ok(sorted(&scores))
}

/// The places of all scores above zero, best first. Equal scores keep the order of the files, so
/// that the answer never varies.
fn sorted(scores: &[f32]) -> Vec<usize> {
    let all = scores.iter().copied().enumerate();
    let mut all: Vec<_> = all.filter(|(_, score)| *score > 0.0).collect();
    all.sort_by(|(x, a), (y, b)| b.total_cmp(a).then(x.cmp(y)));
    all.into_iter().map(|(at, _)| at).collect()
}

/// Whether a file shows how code is used, and is rarely the place to change.
fn minor(path: &str) -> bool {
    const FOLDERS: [&str; 6] = ["test", "testing", "testdata", "spec", "example", "examples"];
    is_test(path) || path.split('/').rev().skip(1).any(|f| FOLDERS.contains(&f))
}

/// Whether a question asks what to do, what is allowed or why. Notes answer that, and code only
/// shows how things are. A question such as "where is X" can mean either.
pub(crate) fn asks_for_a_note(question: &str) -> bool {
    const FIRST: [&str; 9] = [
        "why", "may", "can", "must", "should", "does", "do", "is", "are",
    ];
    const DUTY: [&str; 4] = ["should", "must", "may", "allowed"];
    let question = question.to_lowercase();
    // Only spaces part words, because `is_test` is a name.
    let words = question.split_whitespace();
    let words: Vec<_> = words
        .map(|w| w.trim_matches(|c: char| !c.is_alphanumeric()))
        .collect();
    match words[..] {
        ["how", "to" | "can" | "should" | "must", ..] => true,
        ["how", "do", "i" | "we" | "you", ..] => true,
        ["what" | "which" | "when", ..] => words.iter().any(|w| DUTY.contains(w)),
        [first, _, ..] => FIRST.contains(&first),
        _ => false,
    }
}

/// A better order for the paths of a list: tests and examples move down unless `tests` are asked
/// for, and so does each further passage of a file. With `notes`, a note passes code that is only
/// a few places ahead. Only the first 50 change places.
pub(crate) fn spread<'a>(paths: &[&'a str], tests: bool, notes: bool) -> Vec<usize> {
    const DOWN: f32 = 0.3;
    const UP: f32 = 1.05;
    let first = paths.iter().take(FIRST).enumerate();
    let mut seen: HashMap<&'a str, i32> = HashMap::new();
    let score = |(at, path): (usize, &&'a str)| {
        let times = seen.entry(path).or_default();
        let down = *times + i32::from(!tests && minor(path));
        *times += 1;
        let up = match notes && Code::of_file(path).is_some() {
            true => UP,
            false => 1.0,
        };
        up * DOWN.powi(down) / (PLACE + at as f32)
    };
    let scores: Vec<_> = first.map(score).collect();
    let mut out = sorted(&scores);
    out.extend(out.len()..paths.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_close_relatives_and_the_same_meaning() {
        let texts = [
            ("src/color.rs", "fn parse_hex(text: &str) -> Color"),
            ("src/disk.rs", "fn remove(directories: &[Path])"),
            ("src/tree.rs", "fn rotate_left(node: &mut Node)"),
        ];
        let texts = texts.map(|(name, body)| (name.to_owned(), body.to_owned()));
        assert_eq!(order(&texts, "delete a folder").unwrap()[0], 1);
        // These two share no word, and the words alone don't find it.
        let asked = "which part gives the hue";
        assert!(!by_words(&texts, asked).unwrap().contains(&0));
        assert_eq!(order(&texts, asked).unwrap()[0], 0);
        assert_eq!(order(&[], "any thing").unwrap(), [0; 0]);
    }

    #[test]
    fn a_title_counts_for_every_passage_of_a_note() {
        let body = "Turn the red handle twice.";
        let texts = [
            "WA-01-01-01-110-001-a.md",
            "WA-01-01-01-110-002-b.md How do I stop the pump?",
        ];
        let texts = texts.map(|name| (name.to_owned(), body.to_owned()));
        assert_eq!(by_meaning(&texts, "how to halt the pump")[0], 1);
        assert_eq!(by_meaning(&texts, "where the pump is halted")[0], 0);
    }

    #[test]
    fn a_text_that_is_good_in_one_list_comes_first() {
        // Text 0 is first in one list only, and text 99 is place 60 in both.
        let mut one: Vec<_> = (0..60).collect();
        let mut other: Vec<_> = (100..160).collect();
        one.push(99);
        other.push(99);
        let all = join([one, other], 160);
        assert_eq!(all[..2], [0, 100]);
        assert!(all[100..].contains(&99) && all.len() == 121);
    }

    #[test]
    fn a_file_and_a_test_do_not_fill_the_first_places() {
        let paths = ["a.rs", "a.rs", "tests/a.rs", "b.rs", "a.rs"];
        assert_eq!(spread(&paths, false, false), [0, 3, 1, 2, 4]);
        assert_eq!(spread(&paths, true, false), [0, 2, 3, 1, 4]);
        assert_eq!(spread(&["a.rs"; 60], false, false).len(), 60);
    }

    #[test]
    fn a_note_passes_code_only_if_the_question_asks_for_one() {
        let note = "undercar/WA-01-01-01-110-001-try.md";
        let paths = ["a.rs", "b.rs", note, "c.rs"];
        assert_eq!(spread(&paths, false, false), [0, 1, 2, 3]);
        assert_eq!(spread(&paths, false, true), [2, 0, 1, 3]);
        for asked in [
            "How do I run it",
            "how should we run it?",
            "why is it slow",
            "what is allowed here",
            "which tests should I run",
        ] {
            assert!(asks_for_a_note(asked), "{asked}");
        }
        for other in [
            "where is it",
            "how does it run",
            "how do lists get merged",
            "cancel a job",
            "which function reads it",
            "is",
            "is_test",
            "can_read files",
        ] {
            assert!(!asks_for_a_note(other), "{other}");
        }
    }
}
