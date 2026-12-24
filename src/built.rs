//! Whether a built file is older than its source. Neither the time of a file nor the order of
//! commits tells for sure: a checkout sets new times, and a changed comment often changes nothing
//! in what is built from it. But a source map can hold a copy of each source as it was at the
//! build, so only that is compared. Without such a copy, nothing is said.
use serde_json::Value;
use std::{fs, path::Path, process::Command, time::UNIX_EPOCH};

/// A larger file is not read, because the agent waits meanwhile.
const LARGEST: u64 = 30 * 1024 * 1024;
/// Sources named in one line.
const NAMED: usize = 2;

fn text(path: &Path) -> Option<String> {
    let small = fs::metadata(path).ok()?.len() <= LARGEST;
    small.then(|| fs::read_to_string(path).ok())?
}

/// The source without what Git or an editor may change without changing the code.
fn same(a: &str, b: &str) -> bool {
    let lines = |t: &str| -> Vec<String> {
        let t = t.trim_start_matches('\u{feff}').trim_end();
        t.lines().map(str::to_owned).collect()
    };
    a == b || lines(a) == lines(b)
}

fn within(now: &str, copy: &str) -> bool {
    let plain = |t: &str| t.trim_start_matches('\u{feff}').replace('\r', "");
    let now = plain(now);
    !now.trim().is_empty() && plain(copy).contains(now.trim())
}

/// The sources of a built file that have changed since it was built, as paths from the root.
fn changed(root: &Path, built: &str) -> Option<Vec<String>> {
    let ends = [".js", ".mjs", ".cjs", ".css"];
    if !ends.iter().any(|e| built.ends_with(e)) {
        return None;
    }
    let file = root.join(built);
    let time = |path: &Path| fs::metadata(path).ok()?.modified().ok();
    let when = time(&file)?;
    // One that is left over from an earlier build is not about this file.
    let name = Path::new(built).file_name()?.to_str()?;
    let end = text(&file)?;
    let end = end.trim_end().lines().next_back()?;
    if !end.contains(&format!("sourceMappingURL={name}.map")) {
        return None;
    }
    let map: Value = serde_json::from_str(&text(&root.join(format!("{built}.map")))?).ok()?;
    let folder = map["sourceRoot"].as_str().unwrap_or_default();
    let folder = file.parent()?.join(folder);
    let copies = map["sourcesContent"].as_array()?;
    let mut out = Vec::new();
    for (source, copy) in map["sources"].as_array()?.iter().zip(copies) {
        let (Some(source), Some(copy)) = (source.as_str(), copy.as_str()) else {
            continue;
        };
        let Ok(source) = fs::canonicalize(folder.join(source)) else {
            continue;
        };
        let Ok(path) = source.strip_prefix(root) else {
            continue;
        };
        // A build step can put a changed text into the map. Then the source is not newer.
        if path.components().any(|c| c.as_os_str() == "node_modules")
            || time(&source).is_none_or(|t| t <= when)
        {
            continue;
        }
        // Some builds put more text before or after it.
        if text(&source).is_some_and(|now| !same(&now, copy) && !within(&now, copy)) {
            out.push(path.to_string_lossy().replace('\\', "/"));
        }
    }
    if out.is_empty() {
        return None;
    }
    // A checkout sets the time of a built file that is committed, so that says nothing. And what
    // Git doesn't know can be built itself.
    let mut git = Command::new("git");
    git.current_dir(root).args(["ls-files", "-z", "--", built]);
    let known = git.args(&out).output().ok()?;
    let known = String::from_utf8(known.stdout).ok()?;
    let known: Vec<_> = known.split('\0').collect();
    out.retain(|p| known.contains(&p.as_str()));
    (!known.contains(&built)).then_some(out)
}

/// One line about a built file whose sources have changed since, after what stands for this build.
pub(crate) fn outdated(root: &Path, built: &str) -> Option<(String, String)> {
    let all = changed(root, built).filter(|all| !all.is_empty())?;
    let names = all[..all.len().min(NAMED)].join(", ");
    let more = match all.len().saturating_sub(NAMED) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let time = fs::metadata(root.join(built)).ok()?.modified().ok()?;
    let time = time.duration_since(UNIX_EPOCH).ok()?.as_nanos();
    let text = format!(
        "{built} is out of date: it was built before the last change of {names}{more}. Build it again before you rely on it.\n"
    );
    Some((time.to_string(), text))
}
