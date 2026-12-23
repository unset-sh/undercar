//! Ranks passages by the words of a question and by close relatives of them: `delete` also finds
//! `remove`. The model is a table of 850 KB that says how much each piece of a word counts and
//! which others are near it. It is part of the program and runs on this machine.
use crate::{Result, symbols::is_test};
use model2vec_rs::sparse::SparseStaticModel;
use std::{collections::HashMap, sync::LazyLock};

static MODEL: LazyLock<SparseStaticModel> = LazyLock::new(|| {
    let model = SparseStaticModel::from_bytes(
        include_bytes!("../vendor/shimmer/tokenizer.json"),
        include_bytes!("../vendor/shimmer/model.safetensors"),
        include_bytes!("../vendor/shimmer/config.json"),
    );
    model.expect("the model is part of Undercar")
});

/// The texts that fit a question, best first, by a name and a body.
pub(crate) fn order(texts: &[(String, String)], question: &str) -> Result<Vec<usize>> {
    let config = MODEL.config().ok_or("the model has no settings")?;
    let (k1, length, pool) = (config.k1, config.length_exponent, config.pool_exponent);
    let bodies = texts.iter().map(|(name, body)| format!("{body} {name}"));
    let bodies: Vec<_> = bodies.collect();
    let rows = MODEL.encode_document(&bodies, None, k1, length, pool);
    let rows = rows.map_err(|e| format!("cannot weigh the passages: {e:#}"))?;
    let asked = MODEL.encode_query(&[question], None, 1.0);
    let asked = asked.map_err(|e| format!("cannot weigh the question: {e:#}"))?;
    let mut weights = vec![0.0; MODEL.dim()];
    for (at, weight) in asked.indices.iter().zip(&asked.data) {
        weights[*at as usize] = *weight;
    }
    let score = |ends: &[usize]| -> f32 {
        let row = ends[0]..ends[1];
        let row = rows.indices[row.clone()].iter().zip(&rows.data[row]);
        row.map(|(at, weight)| weights[*at as usize] * weight).sum()
    };
    let scores = rows.indptr.windows(2).map(score).enumerate();
    Ok(sorted(scores.filter(|(_, score)| *score > 0.0).collect()))
}

/// By falling score. Equal scores keep the order of the files, so that the answer never varies.
fn sorted(mut all: Vec<(usize, f32)>) -> Vec<usize> {
    all.sort_by(|(x, a), (y, b)| b.total_cmp(a).then(x.cmp(y)));
    all.into_iter().map(|(at, _)| at).collect()
}

/// Whether a file shows how code is used, and is rarely the place to change.
fn minor(path: &str) -> bool {
    const FOLDERS: [&str; 6] = ["test", "testing", "testdata", "spec", "example", "examples"];
    is_test(path) || path.split('/').rev().skip(1).any(|f| FOLDERS.contains(&f))
}

/// A better order for the paths of a list: tests and examples move down unless `tests` are asked
/// for, and so does each further passage of a file. Only the first 50 change places.
pub(crate) fn spread(paths: &[&str], tests: bool) -> Vec<usize> {
    const FIRST: usize = 50;
    const DOWN: f32 = 0.3;
    // How little one place counts. It is the usual value where ranked lists are joined.
    const PLACE: f32 = 61.0;
    let first = paths.iter().take(FIRST).enumerate();
    let mut seen: HashMap<&str, i32> = HashMap::new();
    let scores = first.map(|(at, path)| {
        let times = seen.entry(path).or_default();
        let down = *times + i32::from(!tests && minor(path));
        *times += 1;
        (at, DOWN.powi(down) / (PLACE + at as f32))
    });
    let mut out = sorted(scores.collect());
    out.extend(out.len()..paths.len());
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_close_relatives_of_the_words() {
        let texts = [
            ("src/color.rs", "fn parse_hex(text: &str) -> Color"),
            ("src/disk.rs", "fn remove(directories: &[Path])"),
            ("src/tree.rs", "fn rotate_left(node: &mut Node)"),
        ];
        let texts = texts.map(|(name, body)| (name.to_owned(), body.to_owned()));
        assert_eq!(order(&texts, "delete a folder").unwrap()[0], 1);
        assert_eq!(order(&[], "anything").unwrap(), [0; 0]);
    }

    #[test]
    fn a_file_and_a_test_do_not_fill_the_first_places() {
        let paths = ["a.rs", "a.rs", "tests/a.rs", "b.rs", "a.rs"];
        assert_eq!(spread(&paths, false), [0, 3, 1, 2, 4]);
        assert_eq!(spread(&paths, true), [0, 2, 3, 1, 4]);
        assert_eq!(spread(&["a.rs"; 60], false).len(), 60);
    }
}
