//! Whether the new tests of a change prove anything: they should fail on the old code and pass on
//! the new. Both run in a copy outside the checkout, so nothing in it changes.
use crate::{
    Result,
    connect::clean_git,
    finish::plain,
    links::Source,
    named::{Said, Test, above, run},
    snapshot::Snapshot,
    symbols::{is_test, symbols},
};
use std::{collections::BTreeMap, ffi::OsString, fs, path::Path, time::Instant};

#[derive(Default)]
pub struct Proof {
    /// They fail on the old code, with what they said there, and pass on the new.
    pub good: Vec<(Test, String)>,
    /// They pass on the old code too.
    pub none: Vec<Test>,
    /// They call something that the old code does not have, so they say nothing about it.
    pub new: Vec<Test>,
    /// Undercar could not find out, and why.
    pub open: Vec<(Test, String)>,
}

/// A failure that only says that a name is missing in the old code.
fn missing(why: &str) -> bool {
    let signs = [
        "the code does not compile",
        "ImportError",
        "ModuleNotFoundError",
        "does not provide an export",
        "Cannot find module",
    ];
    signs.iter().any(|s| why.contains(s))
}

/// The first and last line of a module with its attributes, counted from 0.
fn module(path: &str, text: &str, name: &str) -> Option<(usize, usize)> {
    let found = symbols(path, text)?.ok()?;
    let found = found
        .into_iter()
        .filter(|s| s.kind == "module" && s.name == name);
    let (from, to) = found.map(|s| s.lines).min()?;
    let lines: Vec<_> = text.lines().collect();
    let up = lines[..from - 1].iter().rev().take_while(|l| above(l));
    Some((from - 1 - up.count(), to - 1))
}

/// The old source file with the new version of the module that holds its tests.
fn spliced(path: &str, old: &str, new: &str, test: &Test) -> Option<String> {
    let name = test.inside.split("::").next().filter(|n| !n.is_empty())?;
    let (from, to) = module(path, new, name)?;
    let tests = new.lines().skip(from).take(to + 1 - from);
    let mut lines: Vec<_> = old.lines().collect();
    match module(path, old, name) {
        Some((from, to)) => drop(lines.splice(from..=to, tests)),
        None => lines.extend(tests),
    }
    Some(lines.join("\n") + "\n")
}

/// Makes a file of the copy the same as in the checkout.
fn bring(from: &Path, to: &Path, path: &str) -> Result<()> {
    let (from, to) = (from.join(path), to.join(path));
    match from.symlink_metadata() {
        Ok(meta) if meta.is_file() => {
            fs::create_dir_all(to.parent().unwrap_or(&to))?;
            // Writing through a link could change a file outside the copy.
            if to.is_symlink() {
                fs::remove_file(&to)?;
            }
            fs::copy(from, to)?;
        }
        Err(_) if to.symlink_metadata().is_ok_and(|m| !m.is_dir()) => fs::remove_file(to)?,
        _ => {}
    }
    Ok(())
}

/// Runs the tests on the version `before`, and those that fail there also on the current one.
/// `changed` are all files that differ.
pub fn prove(
    now: &Snapshot,
    before: &Snapshot,
    changed: &[&str],
    tests: &[Test],
    until: Instant,
) -> Result<Proof> {
    let place = tempfile::tempdir()?;
    let root = std::fs::canonicalize(now.root())?;
    // Some tests ask for the name of their folder.
    let copy = place
        .path()
        .join("copy")
        .join(root.file_name().unwrap_or_default());
    let git = |folder: &Path, args: &[&str]| -> Result<()> {
        let out = clean_git(folder)
            .env("GIT_NO_LAZY_FETCH", "1")
            .args(args)
            .output()?;
        match out.status.success() {
            true => Ok(()),
            false => Err(String::from_utf8_lossy(&out.stderr).trim().into()),
        }
    };
    let to = copy.to_str().ok_or("the folder's name is not UTF-8")?;
    let base = before.commit.to_string();
    git(
        &root,
        &["clone", "--quiet", "--shared", "--no-checkout", ".", to],
    )?;
    git(&copy, &["checkout", "--quiet", "--detach", &base])?;

    // A package that is installed from the checkout would bring the new code.
    let python = std::env::join_paths([copy.clone(), copy.join("src")])?;
    let env: [(&str, OsString); 4] = [
        ("CARGO_TARGET_DIR", place.path().join("target").into()),
        ("CARGO_PROFILE_DEV_DEBUG", "0".into()),
        ("CARGO_PROFILE_TEST_DEBUG", "0".into()),
        ("PYTHONPATH", python),
    ];
    let mut files: BTreeMap<(bool, &str), Vec<Test>> = BTreeMap::new();
    for test in tests {
        files
            .entry((is_test(&test.path), &test.path))
            .or_default()
            .push(test.clone());
    }
    let mut out = Proof::default();
    let mut failed = Vec::new();
    // One file at a time, because one that does not compile would stop the others. Those inside the
    // code come first, because Cargo builds every other test with them.
    let mut brought = false;
    for ((own, path), tests) in files {
        if own && !brought {
            brought = true;
            for path in changed.iter().filter(|p| is_test(p) && now.exists(p)) {
                bring(&root, &copy, path)?;
            }
        }
        let old = before.text(path).unwrap_or_default();
        if !own {
            let new = now.text(path).unwrap_or_default();
            let Some(text) = spliced(path, old, new, &tests[0]) else {
                let why = "it cannot be parted from the code around it";
                out.open.extend(tests.into_iter().map(|t| (t, why.into())));
                continue;
            };
            let at = copy.join(path);
            fs::create_dir_all(at.parent().unwrap_or(&at))?;
            fs::write(at, text)?;
        }
        let said = run(&Snapshot::worktree_in(&copy)?, &tests, until, &env);
        for (test, said) in tests.into_iter().zip(said) {
            match said {
                Said::Passed => out.none.push(test),
                Said::Failed(why) | Said::DidNotRun(why) if missing(&why) => out.new.push(test),
                Said::Failed(why) => failed.push((test, why)),
                Said::Skipped => out.open.push((test, "it is skipped".into())),
                Said::DidNotRun(why) | Said::Unknown(why) => out.open.push((test, why)),
            }
        }
        if !own {
            match before.exists(path) {
                true => fs::write(copy.join(path), old)?,
                false => fs::remove_file(copy.join(path))?,
            }
        }
    }
    if failed.is_empty() {
        return Ok(out);
    }
    // Something else can be missing in the copy, such as an installed package. Then they fail
    // with the new code too, and that proves nothing.
    for path in changed {
        bring(&root, &copy, path)?;
    }
    let all: Vec<_> = failed.iter().map(|(t, _)| t.clone()).collect();
    let said = run(&Snapshot::worktree_in(&copy)?, &all, until, &env);
    for ((test, why), said) in failed.into_iter().zip(said) {
        match said {
            Said::Passed => out.good.push((test, why)),
            Said::Failed(why) | Said::DidNotRun(why) | Said::Unknown(why) => {
                let why = format!(
                    "in a copy it does not pass with the new code: {}",
                    plain(&why)
                );
                out.open.push((test, why));
            }
            Said::Skipped => out.open.push((test, "it is skipped".into())),
        }
    }
    Ok(out)
}
