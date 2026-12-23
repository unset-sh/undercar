//! Finds passages that mean what a question asks, also where they use other words. Two small
//! models of Semble's makers do this on this machine: one compares meaning, one compares words
//! and what usually stands beside them. Without them a search compares only words.
use crate::{Result, connect};
use model2vec_rs::{model::StaticModel, sparse::SparseStaticModel};
use std::path::{Path, PathBuf};

pub(crate) const DENSE: &str = "blink-code-16M-int8";
pub(crate) const SPARSE: &str = "shimmer";
/// How much a place in one list counts against the next one. Semble uses the same.
const RANK: f32 = 60.0;

pub(crate) struct Models {
    dense: StaticModel,
    sparse: SparseStaticModel,
}

/// The folder that holds one folder per model.
pub(crate) fn folder() -> Result<PathBuf> {
    Ok(connect::home()?.join("models"))
}

/// The models, or `None` where nobody installed them.
pub(crate) fn load(folder: &Path) -> Result<Option<Models>> {
    let (dense, sparse) = (folder.join(DENSE), folder.join(SPARSE));
    if !dense.is_dir() || !sparse.is_dir() {
        return Ok(None);
    }
    let broken = |e| format!("the models in {} cannot be read: {e:#}", folder.display());
    Ok(Some(Models {
        dense: StaticModel::from_pretrained(&dense, None, None, None).map_err(broken)?,
        sparse: SparseStaticModel::from_pretrained(&sparse, None, None).map_err(broken)?,
    }))
}

/// Places by falling score. Equal scores keep the order of the files.
fn places(scores: &[f32]) -> Vec<usize> {
    let mut all: Vec<_> = (0..scores.len()).filter(|i| scores[*i] > 0.0).collect();
    all.sort_by(|a, b| scores[*b].total_cmp(&scores[*a]).then(a.cmp(b)));
    all
}

/// One list from several, by the places in each.
pub(crate) fn join(lists: &[(f32, Vec<usize>)], len: usize) -> Vec<usize> {
    let mut scores = vec![0.0; len];
    for (weight, list) in lists {
        for (place, at) in list.iter().enumerate() {
            scores[*at] += weight / (RANK + 1.0 + place as f32);
        }
    }
    places(&scores)
}

impl Models {
    /// Passages by meaning, best first.
    pub(crate) fn by_meaning(&self, texts: &[(String, String)], question: &str) -> Vec<usize> {
        let bodies: Vec<_> = texts.iter().map(|(_, body)| body.clone()).collect();
        let all = self.dense.encode_flat_with_args(&bodies, None, Some(true));
        let ask = [question.to_owned()];
        let ask = self.dense.encode_flat_with_args(&ask, None, Some(true));
        let near = |row: &[f32]| row.iter().zip(&ask).map(|(a, b)| a * b).sum();
        let scores: Vec<f32> = all.chunks(self.dense.dim()).map(near).collect();
        places(&scores)
    }

    /// Passages by weighted words, best first.
    pub(crate) fn by_words(&self, texts: &[(String, String)], question: &str) -> Result<Vec<usize>> {
        let c = self.sparse.config().ok_or("the model has no settings")?;
        let bodies = texts.iter().map(|(name, body)| format!("{body} {name}"));
        let bodies: Vec<_> = bodies.collect();
        let pool = c.pool_exponent;
        let rows = self.sparse.encode_document(&bodies, None, c.k1, c.length_exponent, pool);
        let rows = rows.map_err(|e| e.to_string())?;
        let ask = self.sparse.encode_query(&[question], None, 1.0);
        let ask = ask.map_err(|e| e.to_string())?;
        let mut weights = vec![0.0; self.sparse.dim()];
        for (at, weight) in ask.indices.iter().zip(&ask.data) {
            weights[*at as usize] = *weight;
        }
        let score = |ends: &[usize]| {
            let row = ends[0]..ends[1];
            let row = rows.indices[row.clone()].iter().zip(&rows.data[row]);
            row.map(|(at, weight)| weights[*at as usize] * weight).sum()
        };
        let scores: Vec<f32> = rows.indptr.windows(2).map(score).collect();
        Ok(places(&scores))
    }
}

/// Passages of one list that can still move up.
const CANDIDATES: usize = 50;

/// The lowercase words in a name, such as `read` and `blob` in `readBlob` or `read_blob`.
fn words(name: &str) -> Vec<String> {
    let split = crate::find::parts(name);
    let words = split.split(|c: char| !c.is_alphanumeric());
    words.filter(|w| w.len() > 2).map(str::to_lowercase).collect()
}

/// How many words of the question are in the name of the file or its folder. The start of a word
/// is enough, because `dependency` also means `dependencies`.
fn named(path: &str, asked: &[String]) -> f32 {
    let mut parts = path.rsplit('/');
    let file = parts.next().unwrap_or_default();
    let stem = file.split('.').next().unwrap_or(file);
    let mut have = words(stem);
    have.extend(parts.next().map(words).unwrap_or_default());
    let starts = |w: &&String| have.iter().any(|h| h.starts_with(*w) || w.starts_with(h));
    asked.iter().filter(starts).count() as f32 / asked.len().max(1) as f32
}

fn minor(path: &str) -> f32 {
    let folder = |names: &[&str]| path.split('/').rev().skip(1).any(|f| names.contains(&f));
    let mut out = 1.0;
    if crate::symbols::is_test(path) || path.contains(".spec.") || folder(&["test", "tests", "spec", "testing", "testdata"]) { out *= 0.3; }
    if folder(&["example", "examples", "legacy", "compat", "docs_src"]) { out *= 0.3; }
    if path.ends_with("/__init__.py") { out *= 0.5; }
    if path.ends_with(".d.ts") { out *= 0.7; }
    out
}

/// What `minor`, names and several fitting passages say about a joint list.
pub(crate) fn settle(lists: &[(f32, Vec<usize>)], paths: &[&str], question: &str, stop: &[&str]) -> Vec<usize> {
    let on = std::env::var("UC_ON").unwrap_or("fnmr".into());
    let mut scores = vec![0.0_f32; paths.len()];
    for (weight, list) in lists {
        for (place, at) in list.iter().take(CANDIDATES).enumerate() {
            scores[*at] += weight / (RANK + 1.0 + place as f32);
        }
    }
    let best = scores.iter().copied().fold(0.0, f32::max);
    let first = places(&scores);
    if on.contains('f') {
        let mut sums: std::collections::HashMap<&str, (f32, usize)> = Default::default();
        for at in &first { sums.entry(paths[*at]).or_insert((0.0, *at)).0 += scores[*at]; }
        let top = sums.values().map(|s| s.0).fold(0.0, f32::max);
        for (sum, at) in sums.values() { scores[*at] += 0.3 * best * sum / top; }
    }
    let asked: Vec<_> = words(question).into_iter().filter(|w| !stop.contains(&w.as_str())).collect();
    for at in &first {
        if on.contains('n') { scores[*at] += best * named(paths[*at], &asked); }
        if on.contains('m') { scores[*at] *= minor(paths[*at]); }
    }
    if on.contains('r') {
        let mut seen: std::collections::HashMap<&str, i32> = Default::default();
        for at in places(&scores) {
            let n = seen.entry(paths[at]).or_default();
            scores[at] *= 0.3_f32.powi(*n);
            *n += 1;
        }
    }
    let mut out = places(&scores);
    let have: std::collections::HashSet<_> = out.iter().copied().collect();
    // Nothing that matched is dropped.
    out.extend(lists.iter().flat_map(|l| &l.1).copied().filter(|a| !have.contains(a)));
    let mut told = std::collections::HashSet::new();
    out.retain(|a| told.insert(*a));
    out
}
