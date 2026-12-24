//! Whether the new tests of a change prove anything: they should fail on the old code and pass on
//! the new. Both run in a copy outside the checkout, so nothing in it changes.
use crate::{
    Result,
    connect::clean_git,
    finish::plain,
    links::Source,
    named::{Said, Test, UNLOADED, above, run},
    snapshot::Snapshot,
    symbols::{is_test, symbols},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::OsString,
    fs,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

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

/// A failure that may only say that something is missing in the old code, such as a new function
/// or a new file. A bug can look the same, and then a proof is lost, but none is made up.
fn missing(why: &str) -> bool {
    let signs = [
        "the code does not compile",
        UNLOADED,
        "ImportError",
        "ModuleNotFoundError",
        "AttributeError",
        "NameError",
        "unexpected keyword argument",
        "is not a function",
        "is not defined",
        "is not a constructor",
        "Cannot find module",
        "FileNotFoundError",
        "No such file",
        "ENOENT",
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

/// The place of a file in the copy. A link on the way to it could lead outside, so it goes.
fn inside(copy: &Path, path: &str) -> Result<PathBuf> {
    let mut at = copy.to_owned();
    for part in Path::new(path).components() {
        at.push(part);
        // Nor can a file hold others.
        if at.is_symlink() || at.is_file() && at != copy.join(path) {
            fs::remove_file(&at)?;
        }
    }
    fs::create_dir_all(at.parent().unwrap_or(&at))?;
    Ok(at)
}

/// Makes a file of the copy the same as in the checkout.
fn bring(root: &Path, copy: &Path, path: &str) -> Result<()> {
    let from = root.join(path);
    match from.symlink_metadata() {
        Ok(meta) if meta.is_file() => {
            let to = inside(copy, path)?;
            // A folder that is a file now. Its own files are gone too.
            if to.is_dir() {
                fs::remove_dir_all(&to)?;
            }
            fs::copy(from, to)?;
        }
        Ok(_) => {}
        Err(_) => {
            let to = inside(copy, path)?;
            if to.is_file() {
                fs::remove_file(to)?;
            }
        }
    }
    Ok(())
}

/// A folder for the copy. If a person or client stops Undercar, it stays, so the next call removes
/// those that no call can still use.
fn place() -> Result<tempfile::TempDir> {
    const NAME: &str = "undercar-proof-";
    const OLD: Duration = Duration::from_secs(60 * 60);
    for entry in fs::read_dir(std::env::temp_dir())?.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(NAME);
        let age = entry.metadata().and_then(|m| m.created().or(m.modified()));
        let age = age.ok().and_then(|t| t.elapsed().ok());
        if ours && age.is_some_and(|a| a > OLD) {
            // One of another person stays.
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(tempfile::Builder::new().prefix(NAME).tempdir()?)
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
    let place = place()?;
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
    // As it was before the change, without anything that a run left behind.
    let reset = || -> Result<()> {
        git(
            &copy,
            &["checkout", "--quiet", "--force", "--detach", &base],
        )?;
        git(&copy, &["clean", "--quiet", "-ffdx"])?;
        // Without it Cargo would have to ask the network for versions.
        let lock = root.join("Cargo.lock");
        if !now.exists("Cargo.lock") && lock.is_file() {
            bring(&root, &copy, "Cargo.lock")?;
        }
        Ok(())
    };

    // A package that is installed from the checkout would bring the new code.
    let python = std::env::join_paths([copy.clone(), copy.join("src")])?;
    let mut env: Vec<(&str, OsString)> = vec![
        ("CARGO_TARGET_DIR", place.path().join("target").into()),
        ("PYTHONPATH", python),
    ];
    let more = [
        ("CARGO_PROFILE_DEV_DEBUG", "0"),
        ("CARGO_PROFILE_TEST_DEBUG", "0"),
        // Bytecode of the old code could be taken for the new.
        ("PYTHONDONTWRITEBYTECODE", "1"),
        // Undercar uses no network here. What is missing cannot be tried.
        ("CARGO_NET_OFFLINE", "true"),
        ("UV_OFFLINE", "1"),
        ("PIP_NO_INDEX", "1"),
        ("npm_config_offline", "true"),
        ("GOPROXY", "off"),
    ];
    env.extend(more.map(|(name, value)| (name, value.into())));

    // One file or module at a time, because one that does not compile would stop the others.
    let mut groups: BTreeMap<(&str, &str), Vec<Test>> = BTreeMap::new();
    for test in tests {
        let own = is_test(&test.path);
        let module = test.inside.split("::").next().filter(|_| !own);
        let group = groups.entry((&test.path, module.unwrap_or_default()));
        group.or_default().push(test.clone());
    }
    let holds: BTreeSet<_> = tests.iter().map(|t| t.path.as_str()).collect();
    let mut out = Proof::default();
    let mut failed = Vec::new();
    for ((path, _), tests) in groups {
        reset()?;
        if is_test(path) {
            // What helps several tests comes with each.
            let helps = |p: &&&str| is_test(p) && now.exists(p) && !holds.contains(**p);
            for path in changed.iter().filter(helps) {
                bring(&root, &copy, path)?;
            }
            bring(&root, &copy, path)?;
        } else {
            let old = before.text(path).unwrap_or_default();
            let new = now.text(path).unwrap_or_default();
            let Some(text) = spliced(path, old, new, &tests[0]) else {
                let why = "it cannot be parted from the code around it";
                out.open.extend(tests.into_iter().map(|t| (t, why.into())));
                continue;
            };
            fs::write(inside(&copy, path)?, text)?;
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
    }
    if failed.is_empty() {
        return Ok(out);
    }
    // Something else can be missing in the copy, such as an installed package. Then they fail
    // with the new code too, and that proves nothing.
    reset()?;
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
