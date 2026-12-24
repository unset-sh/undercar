//! Whether the new tests of a change prove anything: they should fail on the old code and pass on
//! the new. Both run in a copy outside the checkout, so nothing in it changes.
use crate::{
    Result,
    connect::clean_git,
    finish::{explains, plain},
    graph::family,
    links::Source,
    named::{Away, Said, Test, UNLOADED, UNSURE, above, run, top},
    snapshot::Snapshot,
    symbols::{is_test, surely_test, symbols},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    ffi::{OsStr, OsString},
    fs,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Proof {
    /// They fail on the old code, with what they said there, and pass on the new.
    pub good: Vec<(Test, String)>,
    /// They stop on the old code before an assertion fails, with what they said there, and pass on
    /// the new. That can be the bug or something that the old code lacks.
    pub stopped: Vec<(Test, String)>,
    /// They pass on the old code too.
    pub none: Vec<Test>,
    /// They call something that the old code does not have, so they say nothing about it.
    pub new: Vec<Test>,
    /// Undercar could not find out, and why.
    pub open: Vec<(Test, String)>,
}

/// A failure that may only say that something is missing in the old code, such as a new function
/// or a new file. A bug can look the same, and then a proof is lost, but none is made up.
fn missing(test: &Test, why: &str) -> bool {
    let files = [
        "the code does not compile",
        UNLOADED,
        "No such file",
        "cannot find the file",
    ];
    // Rust finds these when it compiles. Where an assertion failed, they are only its words.
    let names = [
        "is not a function",
        "is not defined",
        "is not a constructor",
        "has no attribute",
        "unexpected keyword argument",
        "positional argument",
        "ModuleNotFoundError",
        "ImportError",
    ];
    let names = names
        .iter()
        .filter(|_| why.starts_with(UNSURE) && family(&test.path) != "rust");
    // The marks of code are left out of some answers.
    let bare = |t: &str| t.replace('`', "");
    files
        .iter()
        .chain(names)
        .any(|s| bare(why).contains(&bare(s)))
}

/// Whether a test stands in a file of its own, apart from the code.
pub(crate) fn own(test: &Test) -> bool {
    // Rust can keep tests in any file, also in one below `test-runner`.
    surely_test(&test.path)
        || is_test(&test.path) && (family(&test.path) != "rust" || test.inside.is_empty())
}

/// The files that Cargo builds into one program of tests have one name here.
fn program(path: &str) -> &str {
    let start = match path.starts_with("tests/") {
        true => Some(0),
        false => path.find("/tests/").map(|n| n + 1),
    };
    let start = start.filter(|_| family(path) == "rust");
    let end = start.map(|n| n + "tests/".len());
    let end = end.and_then(|n| Some(n + path[n..].find('/')?));
    &path[..end.unwrap_or(path.len())]
}

/// The modules around a test from the outside in, each with its lines and attributes, counted
/// from 0. `None` if one is missing.
fn modules(path: &str, text: &str, names: &[&str]) -> Option<Vec<(usize, usize)>> {
    let found = symbols(path, text)?.ok()?;
    let lines: Vec<_> = text.lines().collect();
    let mut out: Vec<(usize, usize)> = Vec::new();
    for (depth, name) in names.iter().enumerate() {
        let all = found.iter().filter(|s| s.kind == "module");
        let within = |lines: (usize, usize)| match out.last() {
            // Not a module of the same name further inside.
            Some((from, to)) => *from < lines.0 - 1 && lines.1 - 1 <= *to,
            None => true,
        };
        let holds = |a: (usize, usize)| {
            let around = found.iter().filter(|s| s.kind == "module");
            around
                .filter(|s| s.lines != a && s.lines.0 <= a.0 && a.1 <= s.lines.1)
                .count()
        };
        let mut all = all.filter(|s| s.name == *name && within(s.lines) && holds(s.lines) == depth);
        let (from, to) = all.next()?.lines;
        out.push((top(&lines, from - 1), to - 1));
    }
    Some(out)
}

/// The old source file with the new version of the module that holds its tests, and no other new
/// code.
fn spliced(path: &str, old: &str, new: &str, test: &Test) -> Option<String> {
    let names: Vec<_> = test.inside.split("::").filter(|n| !n.is_empty()).collect();
    let lines: Vec<_> = new.lines().collect();
    let around = modules(path, new, &names)?;
    // The outermost one that only tests see.
    let at = around.iter().position(|(from, to)| {
        let mut marks = lines[*from..=*to].iter().take_while(|l| above(l));
        marks.any(|l| l.contains("cfg(test") || l.contains("cfg(all(test"))
    })?;
    let (from, to) = around[at];
    let tests = lines[from..=to].iter().copied();
    let mut lines: Vec<_> = old.lines().collect();
    match (modules(path, old, &names[..=at]), at) {
        (Some(found), _) => {
            let (from, to) = *found.last()?;
            drop(lines.splice(from..=to, tests));
        }
        (None, 0) => lines.extend(tests),
        // Above the line that closes the module around it.
        (None, _) => {
            let (_, end) = *modules(path, old, &names[..at])?.last()?;
            drop(lines.splice(end..end, tests));
        }
    }
    Some(lines.join("\n") + "\n")
}

/// Whether a path leads to a folder of the copy without a link or a file on the way.
fn plainly(copy: &Path, path: &str) -> bool {
    let mut at = copy.to_owned();
    let above = Path::new(path).parent().unwrap_or(Path::new(""));
    above.components().all(|part| {
        at.push(part);
        !at.is_symlink() && at.is_dir()
    })
}

/// The place for a file in the copy. A link on the way to it could lead outside, so it goes.
fn inside(copy: &Path, path: &str) -> Result<PathBuf> {
    let to = copy.join(path);
    let mut at = copy.to_owned();
    for part in Path::new(path).components() {
        at.push(part);
        // Nor can a file hold others.
        if at.is_symlink() || at.is_file() && at != to {
            fs::remove_file(&at)?;
        }
    }
    if to.is_dir() {
        fs::remove_dir_all(&to)?;
    }
    fs::create_dir_all(to.parent().unwrap_or(&to))?;
    Ok(to)
}

/// Makes these files of the copy the same as in the checkout.
fn bring<'p>(root: &Path, copy: &Path, paths: impl Iterator<Item = &'p str>) -> Result<()> {
    let known = |path: &str| root.join(path).symlink_metadata().ok();
    let (there, gone): (Vec<_>, Vec<_>) = paths.partition(|p| known(p).is_some());
    // First, because a file can take the place of a folder.
    for path in gone {
        let to = copy.join(path);
        if plainly(copy, path) && (to.is_symlink() || to.is_file()) {
            fs::remove_file(to)?;
        }
    }
    for path in there {
        if known(path).is_some_and(|m| m.is_file()) {
            fs::copy(root.join(path), inside(copy, path)?)?;
        }
    }
    Ok(())
}

/// Removes every link that leads out of the copy, because a program could write through it.
fn cut(copy: &Path) -> Result<()> {
    let mut folders = vec![copy.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(folder)? {
            let (path, kind) = entry.and_then(|e| Ok((e.path(), e.file_type()?)))?;
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_symlink() {
                // A program can also create what a broken link names.
                let stays = fs::canonicalize(&path).is_ok_and(|to| to.starts_with(copy));
                if !stays || fs::read_link(&path)?.is_absolute() {
                    fs::remove_file(path)?;
                }
            }
        }
    }
    Ok(())
}

/// Ends what still runs in the copy and removes it, once Undercar itself is gone. A person or a
/// client can stop it at any time, and then it has no moment to do so.
#[cfg(unix)]
fn guard(place: &Path, group: &Path) -> Result<std::process::ChildStdin> {
    // Only Undercar holds the other end of this input, so it ends when Undercar does.
    const WAIT: &str = r#"
while read -r _; do :; done
[ -s "$2" ] && kill -s KILL -- "-$(cat "$2")" 2>/dev/null
chmod -R u+rwX "$1" 2>/dev/null
rm -rf -- "$1""#;
    let mut wait = Command::new("sh");
    wait.args(["-c", WAIT, "undercar"]);
    wait.arg(place).arg(group).current_dir("/");
    std::os::unix::process::CommandExt::process_group(&mut wait, 0);
    let wait = wait.stdin(Stdio::piped()).stdout(Stdio::null());
    let input = wait.stderr(Stdio::null()).spawn()?.stdin.take();
    Ok(input.ok_or("no input")?)
}

/// Lets this person remove what is in a folder, because a test can take that right away.
fn loosen(folder: &Path) {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let Ok(known) = folder.symlink_metadata() else {
            return;
        };
        if known.permissions().mode() & 0o700 != 0o700 {
            let _ = fs::set_permissions(folder, fs::Permissions::from_mode(0o700));
        }
        for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                loosen(&entry.path());
            }
        }
    }
}

fn copied(from: &Path, to: &Path) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let to = to.join(entry.file_name());
        match entry.file_type()?.is_dir() {
            true => copied(&entry.path(), &to)?,
            false => drop(fs::copy(entry.path(), to)?),
        }
    }
    Ok(())
}

/// The few variables that a program in the copy gets. A list of those to leave out would never
/// be whole: any can hold the checkout, a database or a folder of the person.
fn surroundings(root: &Path, copy: &Path) -> Vec<(OsString, OsString)> {
    const PLAIN: [&str; 30] = [
        "LANG",
        "LANGUAGE",
        "TZ",
        "TERM",
        "USER",
        "LOGNAME",
        "SHELL",
        "CI",
        "RUSTUP_TOOLCHAIN",
        "RUSTFLAGS",
        "PYENV_VERSION",
        "CC",
        "CXX",
        "AR",
        "LD_LIBRARY_PATH",
        "LIBRARY_PATH",
        "CPATH",
        "PKG_CONFIG_PATH",
        "SSL_CERT_FILE",
        "SSL_CERT_DIR",
        "SDKROOT",
        "DEVELOPER_DIR",
        "SYSTEMROOT",
        "WINDIR",
        "COMSPEC",
        "PATHEXT",
        "PROGRAMFILES",
        "PROGRAMDATA",
        "NUMBER_OF_PROCESSORS",
        "PROCESSOR_ARCHITECTURE",
    ];
    // Where installed programs and packages are, and where that is without the variable.
    const TOOLS: [(&str, &str); 12] = [
        ("CARGO_HOME", ".cargo"),
        ("RUSTUP_HOME", ".rustup"),
        ("UV_CACHE_DIR", ".cache/uv"),
        ("UV_PYTHON_INSTALL_DIR", ".local/share/uv/python"),
        ("PYENV_ROOT", ".pyenv"),
        ("PYTHONUSERBASE", ".local"),
        ("POETRY_CACHE_DIR", ".cache/pypoetry"),
        ("VOLTA_HOME", ".volta"),
        ("ASDF_DATA_DIR", ".asdf"),
        ("MISE_DATA_DIR", ".local/share/mise"),
        ("NVM_DIR", ".nvm"),
        ("npm_config_cache", ".npm"),
    ];
    let real = |p: &Path| fs::canonicalize(p).unwrap_or(p.to_owned());
    let mut out = Vec::new();
    for (name, value) in std::env::vars_os() {
        let upper = name.to_string_lossy().to_uppercase();
        let mut parts = std::env::split_paths(&value);
        let known = PLAIN.contains(&upper.as_str()) || upper.starts_with("LC_");
        if known && !parts.any(|p| real(&p).starts_with(root)) {
            out.push((name, value));
        }
    }
    let home = std::env::home_dir();
    for (name, usual) in TOOLS {
        let usual = home.as_ref().map(|h| h.join(usual)).filter(|p| p.is_dir());
        let value = std::env::var_os(name).or(usual.map(Into::into));
        out.extend(value.map(|v| (name.into(), v)));
    }
    // Programs of the checkout are part of the change, but not those that were installed there.
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = std::env::split_paths(&path).map(|entry| {
        let here = real(&entry);
        let installed = here.ends_with("node_modules/.bin")
            || here.parent().is_some_and(|p| {
                ["pyvenv.cfg", "conda-meta"]
                    .iter()
                    .any(|f| p.join(f).exists())
            });
        match here.strip_prefix(root) {
            Ok(inside) if !installed => copy.join(inside),
            _ => entry,
        }
    });
    out.extend(std::env::join_paths(path).ok().map(|p| ("PATH".into(), p)));
    out
}

/// Removes everything in a folder but these.
fn clear(folder: &Path, kept: &[&OsStr]) -> Result<()> {
    for entry in fs::read_dir(folder)?.flatten() {
        if kept.contains(&entry.file_name().as_os_str()) {
            continue;
        }
        match entry.file_type()?.is_dir() {
            true => fs::remove_dir_all(entry.path())?,
            false => fs::remove_file(entry.path())?,
        }
    }
    Ok(())
}

/// The folder that holds the copy, as long as it is needed.
struct Place(tempfile::TempDir);

impl Drop for Place {
    fn drop(&mut self) {
        loosen(self.0.path());
    }
}

/// A folder for the copy. It can stay if the whole machine stops, so the next call removes those
/// that no call can still use.
fn place() -> Result<Place> {
    const NAME: &str = "undercar-proof-";
    const OLD: Duration = Duration::from_secs(60 * 60);
    for entry in fs::read_dir(std::env::temp_dir())?.flatten() {
        let ours = entry.file_name().to_string_lossy().starts_with(NAME);
        let age = entry.metadata().and_then(|m| m.created().or(m.modified()));
        let age = age.ok().and_then(|t| t.elapsed().ok());
        if ours && age.is_some_and(|a| a > OLD) {
            // One of another person stays.
            loosen(&entry.path());
            let _ = fs::remove_dir_all(entry.path());
        }
    }
    Ok(Place(tempfile::Builder::new().prefix(NAME).tempdir()?))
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
    let root = fs::canonicalize(now.root())?;
    let folder = fs::canonicalize(place.0.path())?;
    // Git and other programs look for a repository in the folders above.
    if folder.starts_with(&root) {
        return Err("the folder for temporary files is inside the repository".into());
    }
    let group = folder.join("group");
    #[cfg(unix)]
    let _guard = guard(&folder, &group)?;
    // Some tests ask for the name of their folder.
    let name = root.file_name().unwrap_or_default();
    let copy = folder.join("copy").join(name);
    // Apart from the files, because a test can remove `.git`.
    let store = folder.join("git");
    let first = folder.join("first");
    let temporary = folder.join("tmp");
    let home = folder.join("home");
    let git = |folder: &Path, args: &[&str]| -> Result<()> {
        let out = clean_git(folder)
            .env("GIT_NO_LAZY_FETCH", "1")
            .env("GIT_LFS_SKIP_SMUDGE", "1")
            .args(args)
            .output()?;
        match out.status.success() {
            true => Ok(()),
            false => Err(String::from_utf8_lossy(&out.stderr).trim().into()),
        }
    };
    let to = copy.to_str().ok_or("the folder's name is not UTF-8")?;
    let store = store.to_str().ok_or("the folder's name is not UTF-8")?;
    let own_store = format!("--separate-git-dir={store}");
    let own_git = format!("--git-dir={store}");
    let own_tree = format!("--work-tree={to}");
    let own_git = |args: &[&str]| {
        git(
            &copy,
            &[&[own_git.as_str(), own_tree.as_str()], args].concat(),
        )
    };
    let base = before.commit.to_string();
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--shared",
            "--no-checkout",
            &own_store,
            ".",
            to,
        ],
    )?;
    // A test could push to it.
    own_git(&["remote", "remove", "origin"])?;
    own_git(&["checkout", "--quiet", "--force", "--detach", &base])?;
    fs::rename(store, &first)?;
    let built = folder.join("target");
    // As it was before the change, without anything that a run left behind.
    let reset = || -> Result<()> {
        loosen(&folder);
        clear(&folder, &["copy", "first", "target"].map(OsStr::new))?;
        clear(&folder.join("copy"), &[name])?;
        fs::create_dir(&temporary)?;
        fs::create_dir(&home)?;
        // Some tests commit.
        let who = "[user]\n\tname = Undercar\n\temail = undercar@example.invalid\n";
        fs::write(home.join(".gitconfig"), who)?;
        // With the tags, branches and settings that it had at first.
        copied(&first, Path::new(store))?;
        fs::write(inside(&copy, ".git")?, format!("gitdir: {store}\n"))?;
        own_git(&["checkout", "--quiet", "--force", "--detach", &base])?;
        own_git(&["clean", "--quiet", "-ffdx"])?;
        let kept = built.join("tmp");
        if kept.is_dir() {
            fs::remove_dir_all(kept)?;
        }
        // Without it Cargo would have to ask the network for versions.
        if !now.exists("Cargo.lock") && root.join("Cargo.lock").is_file() {
            bring(&root, &copy, std::iter::once("Cargo.lock"))?;
        }
        Ok(())
    };

    // A package that is installed from the checkout would bring the new code, and a test could
    // change files beside it. Those that changed come first.
    let mut python = vec![copy.clone(), copy.join("src")];
    let holds = |path: &str| {
        let mut above = Path::new(path).ancestors().skip(1);
        let root = above.find(|f| !now.exists(&f.join("__init__.py").to_string_lossy()));
        root.map(Path::to_owned)
    };
    let packages = now.files.keys().filter(|p| p.ends_with("/__init__.py"));
    let all = changed.iter().copied().chain(packages.map(String::as_str));
    for path in all.filter(|p| p.ends_with(".py")) {
        let root = holds(path).map(|f| copy.join(f));
        python.extend(root.filter(|f| !python.contains(f)));
    }
    let mut env = vec![
        ("CARGO_TARGET_DIR", built.clone().into()),
        ("PYTHONPATH", std::env::join_paths(python)?),
        // What one run leaves there must not decide the next.
        ("TMPDIR", temporary.clone().into()),
        ("TMP", temporary.clone().into()),
        ("TEMP", temporary.clone().into()),
        ("HOME", home.clone().into()),
        ("USERPROFILE", home.clone().into()),
        // Without `.git` in the copy, Git would look for a repository above it.
        (
            "GIT_CEILING_DIRECTORIES",
            std::env::join_paths([folder.join("copy"), folder.clone()])?,
        ),
    ];
    // Nothing listens there, so whatever asks a server through a proxy gets no answer. A program
    // that opens a connection by itself still can.
    const NOWHERE: &str = "http://127.0.0.1:9";
    let more = [
        ("CARGO_PROFILE_DEV_DEBUG", "0"),
        ("CARGO_PROFILE_TEST_DEBUG", "0"),
        // Bytecode of the old code could be taken for the new.
        ("PYTHONDONTWRITEBYTECODE", "1"),
        // Otherwise it would stay in the person's own folder.
        ("POETRY_VIRTUALENVS_IN_PROJECT", "true"),
        ("CARGO_NET_OFFLINE", "true"),
        ("RUSTUP_AUTO_INSTALL", "0"),
        ("RUSTUP_DIST_SERVER", NOWHERE),
        ("UV_OFFLINE", "1"),
        ("PIP_NO_INDEX", "1"),
        ("npm_config_offline", "true"),
        ("npm_config_update_notifier", "false"),
        ("GOPROXY", "off"),
        ("GIT_LFS_SKIP_SMUDGE", "1"),
        ("GIT_ALLOW_PROTOCOL", "file"),
        ("http_proxy", NOWHERE),
        ("https_proxy", NOWHERE),
        ("HTTP_PROXY", NOWHERE),
        ("HTTPS_PROXY", NOWHERE),
        ("ALL_PROXY", NOWHERE),
        ("no_proxy", "localhost,127.0.0.1,::1"),
        ("NO_PROXY", "localhost,127.0.0.1,::1"),
    ];
    env.extend(more.map(|(name, value)| (name, value.into())));
    let mut all = surroundings(&root, &copy);
    all.extend(env.into_iter().map(|(name, value)| (name.into(), value)));
    let away = Away {
        env: all,
        group: Some(group),
    };

    // One program or module at a time, because one that does not compile would stop the others.
    let mut groups: BTreeMap<(&str, &str), Vec<Test>> = BTreeMap::new();
    let mut out = Proof::default();
    for test in tests {
        let all = crate::named::tests(&test.path, now.text(&test.path).unwrap_or_default());
        let same = |t: &&Test| t.name == test.name && t.inside == test.inside;
        if all.iter().filter(same).count() > 1 {
            let why = "another test in its file has the same name";
            out.open.push((test.clone(), why.into()));
            continue;
        }
        let key = match own(test) {
            true => (program(&test.path), ""),
            false => (test.path.as_str(), test.inside.as_str()),
        };
        groups.entry(key).or_default().push(test.clone());
    }
    let holds: BTreeSet<_> = tests.iter().map(|t| t.path.as_str()).collect();
    let mut failed = Vec::new();
    for tests in groups.into_values() {
        reset()?;
        let path = tests[0].path.as_str();
        let mut with_data = false;
        if own(&tests[0]) {
            // What helps several tests comes with each, and so do new files with data. A test
            // that only misses one of them proves nothing.
            let lists = [
                "Cargo.toml",
                "package.json",
                "pyproject.toml",
                "go.mod",
                "setup.cfg",
            ];
            let data = |p: &str| {
                let name = p.rsplit('/').next().unwrap_or(p);
                now.exists(p)
                    && !before.exists(p)
                    && symbols(p, "").is_none()
                    && !lists.contains(&name)
            };
            with_data = changed
                .iter()
                .any(|p| data(p) && !surely_test(p) && !explains(p));
            let brings = |p: &str| {
                tests.iter().any(|t| t.path == p)
                    || now.exists(p) && !holds.contains(p) && (surely_test(p) || data(p))
            };
            bring(&root, &copy, changed.iter().copied().filter(|p| brings(p)))?;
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
        cut(&copy)?;
        let said = run(&Snapshot::worktree_at(&copy)?, &tests, until, &away);
        for (test, said) in tests.into_iter().zip(said) {
            match said {
                // The new files can be the fix itself.
                Said::Passed if with_data => {
                    let why = "it passes on the old code once the new files with data are there";
                    out.open.push((test, why.into()));
                }
                Said::Passed => out.none.push(test),
                Said::Failed(why) | Said::DidNotRun(why) if missing(&test, &why) => {
                    out.new.push(test)
                }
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
    bring(&root, &copy, changed.iter().copied())?;
    let all: Vec<_> = failed.iter().map(|(t, _)| t.clone()).collect();
    cut(&copy)?;
    let said = run(&Snapshot::worktree_at(&copy)?, &all, until, &away);
    for ((test, why), said) in failed.into_iter().zip(said) {
        match said {
            Said::Passed => match why.strip_prefix(UNSURE) {
                Some(why) => out
                    .stopped
                    .push((test, why.trim_start_matches(": ").into())),
                None => out.good.push((test, why)),
            },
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
