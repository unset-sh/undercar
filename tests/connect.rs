//! Which other repositories agents may read, and what `sync` may change in them.
use std::{
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct World {
    dir: tempfile::TempDir,
}

fn text(out: &Output) -> String {
    let all = [&out.stdout[..], &out.stderr[..]].concat();
    String::from_utf8(all).unwrap()
}

impl World {
    /// `app` cites `lib`, whose server is a folder here. Nothing in these tests uses a network.
    fn new() -> Self {
        let world = Self {
            dir: tempfile::tempdir().unwrap(),
        };
        // Git takes this folder for the web address, so that a copy can be fetched.
        let config = format!(
            "[user]\nname = t\nemail = t@example.com\n[init]\ndefaultBranch = main\n[protocol \"file\"]\nallow = always\n[url \"file://{}/\"]\ninsteadOf = https://example.com/\n",
            world.path("server").display()
        );
        fs::write(world.path("gitconfig"), config).unwrap();
        world.repository("server/org/lib", "org/lib");
        world.write("server/org/lib/src/a.rs", "fn first() {}\nfn second() {}\n");
        world.commit("server/org/lib");
        world.repository("app", "org/app");
        world.cite("app");
        world
    }

    fn cite(&self, folder: &str) {
        let pin = self.git("server/org/lib", &["rev-parse", "HEAD"]);
        let link = format!("https://github.com/org/lib/blob/{pin}/src/a.rs#L2");
        self.write(
            &format!("{folder}/README.md"),
            &format!("See [it]({link}).\n"),
        );
        self.commit(folder);
    }

    fn path(&self, at: &str) -> PathBuf {
        self.dir.path().join(at)
    }

    fn write(&self, at: &str, text: &str) {
        fs::create_dir_all(self.path(at).parent().unwrap()).unwrap();
        fs::write(self.path(at), text).unwrap();
    }

    fn repository(&self, at: &str, name: &str) {
        fs::create_dir_all(self.path(at)).unwrap();
        self.git(at, &["init", "--quiet"]);
        let config = format!("name = \"{name}\"\nproduct = \"XX\"\nnotes = \"notes\"\n");
        self.write(&format!("{at}/.undercar.toml"), &config);
    }

    fn commit(&self, at: &str) {
        self.git(at, &["add", "."]);
        self.git(at, &["commit", "--quiet", "-m", "x"]);
    }

    fn command(&self, program: &str, at: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.path(at))
            .env("GIT_CONFIG_GLOBAL", self.path("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("UNDERCAR_HOME", self.path("home"));
        command
    }

    fn git(&self, at: &str, args: &[&str]) -> String {
        let out = self.command("git", at).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}: {}", text(&out));
        text(&out).trim().to_owned()
    }

    fn run(&self, at: &str, args: &[&str]) -> (bool, String) {
        let mut command = self.command(env!("CARGO_BIN_EXE_undercar"), at);
        let out = command.args(args).output().unwrap();
        (out.status.success(), text(&out))
    }

    fn good(&self, at: &str, args: &[&str]) -> String {
        let (good, out) = self.run(at, args);
        assert!(good, "{args:?}: {out}");
        out
    }
}

/// Every file below a folder with its content, except where a fetch may write.
fn everything(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut all = Vec::new();
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        let may_change = [
            ".git/objects",
            ".git/refs/remotes",
            ".git/logs/refs/remotes",
        ];
        if may_change.iter().any(|p| path.ends_with(p)) {
            continue;
        }
        match path.is_dir() {
            true => all.extend(everything(&path)),
            false => all.push((path.clone(), fs::read(&path).unwrap())),
        }
    }
    all.sort();
    all
}

#[test]
fn a_link_is_followed_only_into_a_connected_repository() {
    let w = World::new();
    assert!(
        w.good("app", &["links", "README.md"])
            .contains("unverified")
    );

    let out = w.good("app", &["connect", "../server/org/lib"]);
    assert!(out.starts_with("connected org/lib, in "), "{out}");
    let out = w.good("app", &["links", "README.md"]);
    assert!(out.contains("exact, cites org/lib//src/a.rs:2"), "{out}");
    assert!(out.contains("connected: org/lib @ "), "{out}");
    assert!(out.contains("never synced"), "{out}");

    // Uncommitted work there counts, because agents work side by side.
    w.write(
        "server/org/lib/src/a.rs",
        "// new\nfn first() {}\nfn second() {}\n",
    );
    let out = w.run("app", &["check"]).1;
    assert!(out.contains("MOVED (1)"), "{out}");
    assert!(out.contains("now org/lib//src/a.rs:3"), "{out}");
    assert!(out.contains("1 uncommitted file"), "{out}");
    let before = fs::read(w.path("app/README.md")).unwrap();
    let out = w.good("app", &["repin", "README.md"]);
    assert!(out.contains("by hand"), "{out}");
    assert_eq!(before, fs::read(w.path("app/README.md")).unwrap());

    w.good("app", &["disconnect", "org/lib"]);
    assert!(
        w.good("app", &["links", "README.md"])
            .contains("unverified")
    );
    assert!(!w.run("app", &["disconnect", "org/lib"]).0);
}

#[test]
fn a_repository_sees_who_cites_it_once_it_is_connected_back() {
    let w = World::new();
    w.good("server/org/lib", &["connect", "../../../app"]);
    let out = w.good("server/org/lib", &["links", "src/a.rs:2"]);
    assert!(out.contains("IN (1)"), "{out}");
    assert!(out.contains("org/app//README.md"), "{out}");

    w.write("server/org/lib/src/a.rs", "fn first() {}\n");
    let out = w.run("server/org/lib", &["check"]).1;
    let warning = "outdated citations in connected repositories of 1 file, such as src/a.rs";
    assert!(out.contains(warning), "{out}");
}

#[test]
fn a_worktree_shares_connections_and_a_namesake_does_not() {
    let w = World::new();
    w.good("app", &["connect", "../server/org/lib"]);
    w.git("app", &["worktree", "add", "--quiet", "../second"]);
    assert!(w.good("second", &["status"]).contains("connected: org/lib"));

    // Any repository can write a name into its own config.
    w.repository("other", "org/app");
    w.commit("other");
    assert!(
        w.good("other", &["status"])
            .contains("no other repository is connected")
    );
}

// UN-00-04-00-220-001
#[test]
fn a_config_can_suggest_but_not_connect() {
    let w = World::new();
    let config =
        "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\nrelated = [\"org/lib\"]\n";
    w.write("app/.undercar.toml", config);
    let suggestion = "related, but not connected: org/lib";
    let out = w.good("app", &["links", "README.md"]);
    assert!(
        out.contains(suggestion) && out.contains("unverified"),
        "{out}"
    );
    w.good("app", &["connect", "../server/org/lib"]);
    assert!(!w.good("app", &["status"]).contains(suggestion));

    w.write(
        "app/.undercar.toml",
        &config.replace("org/lib", "x; rm -rf"),
    );
    let (good, out) = w.run("app", &["check"]);
    assert!(!good && out.contains("related needs names"), "{out}");
}

// UN-00-04-00-220-001
#[test]
#[cfg(unix)]
fn sync_runs_no_hook_of_the_other_repository() {
    use std::os::unix::fs::PermissionsExt;
    let w = World::new();
    w.git(".", &["clone", "--quiet", "server/org/lib", "clone"]);
    w.good("app", &["connect", "../clone"]);
    let hook = w.path("clone/.git/hooks/reference-transaction");
    w.write(
        "clone/.git/hooks/reference-transaction",
        "#!/bin/sh\ntouch \"$(git rev-parse --absolute-git-dir)/ran\"\n",
    );
    fs::set_permissions(&hook, fs::Permissions::from_mode(0o755)).unwrap();
    let ran = w.path("clone/.git/ran");
    w.write("server/org/lib/src/b.rs", "fn b() {}\n");
    w.commit("server/org/lib");
    assert_eq!(w.good("app", &["sync"]), "synced org/lib\n");
    assert!(!ran.exists());
    // A plain Git would have run it.
    w.write("server/org/lib/src/b.rs", "fn c() {}\n");
    w.commit("server/org/lib");
    w.git("clone", &["fetch", "--quiet"]);
    assert!(ran.exists());
}

// UN-00-04-00-220-001
#[test]
fn sync_changes_no_branch_and_no_file() {
    let w = World::new();
    // A mirror's settings would let a plain fetch overwrite branches.
    w.git(".", &["clone", "--quiet", "server/org/lib", "clone"]);
    w.git(
        "clone",
        &["config", "remote.origin.fetch", "+refs/*:refs/*"],
    );
    w.git("clone", &["config", "remote.origin.mirror", "true"]);
    w.git("clone", &["config", "fetch.prune", "true"]);
    w.git("clone", &["config", "remote.origin.pruneTags", "true"]);
    w.git("clone", &["tag", "mine"]);
    w.git("clone", &["branch", "work"]);
    w.write("clone/src/a.rs", "unfinished\n");
    w.write("clone/new.txt", "new\n");
    w.good("app", &["connect", "../clone"]);
    w.write("server/org/lib/src/b.rs", "fn b() {}\n");
    w.commit("server/org/lib");
    w.git("server/org/lib", &["tag", "theirs"]);

    let before = everything(&w.path("clone"));
    let out = w.good("app", &["sync"]);
    assert_eq!(out, "synced org/lib\n");
    assert!(before == everything(&w.path("clone")));
    let head = w.git("server/org/lib", &["rev-parse", "HEAD"]);
    assert_eq!(w.git("clone", &["rev-parse", "origin/main"]), head);
    let out = w.good("app", &["status"]);
    let main = format!("its main branch on the server @ {}", &head[..7]);
    assert!(out.contains(&main), "{out}");
    assert!(out.contains("synced less than a minute ago"), "{out}");
}

// UN-00-04-00-220-001
#[test]
fn a_copy_is_fetched_once_and_updated_only_by_sync() {
    let w = World::new();
    let out = w.good("app", &["connect", "https://example.com/org/lib"]);
    assert!(
        out.contains("home/repositories/example.com/org/lib"),
        "{out}"
    );
    let links = || w.good("app", &["links", "README.md"]);
    assert!(links().contains("exact, cites org/lib//src/a.rs:2"));

    w.write(
        "server/org/lib/src/a.rs",
        "fn first() {}\nfn changed() {}\n",
    );
    w.commit("server/org/lib");
    assert!(links().contains("exact, "));
    w.good("app", &["sync"]);
    assert!(links().contains("changed, "));

    // The server is gone. Answers go on, and say how old they are.
    fs::rename(w.path("server"), w.path("gone")).unwrap();
    let (good, out) = w.run("app", &["sync"]);
    assert!(!good && out.starts_with("failed org/lib: "), "{out}");
    let out = links();
    assert!(out.contains("changed, "), "{out}");
    assert!(out.contains("last sync failed, synced less than"), "{out}");
}

#[test]
fn a_failed_connect_leaves_nothing_behind() {
    let w = World::new();
    assert!(!w.run("app", &["connect", "https://example.com/org/none"]).0);
    let left = fs::read_dir(w.path("home/repositories/example.com/org")).unwrap();
    assert_eq!(left.count(), 0);
    assert!(!w.run("app", &["connect", "org/lib"]).0);
    assert!(!w.run("app", &["connect", "."]).0);
    assert!(
        w.good("app", &["status"])
            .contains("no other repository is connected")
    );
}

#[test]
fn a_removed_repository_is_not_replaced_by_the_one_around_it() {
    let w = World::new();
    w.repository("outer", "org/outer");
    w.repository("outer/inner", "org/inner");
    w.write("outer/secret.md", "secret\n");
    w.commit("outer/inner");
    w.write("outer/.gitignore", "inner\n");
    w.commit("outer");
    w.good("app", &["connect", "../outer/inner"]);
    fs::remove_dir_all(w.path("outer/inner/.git")).unwrap();
    let out = w.good("app", &["status"]);
    assert!(
        out.contains("connected, but not readable: org/inner"),
        "{out}"
    );
    assert!(!w.run("app", &["sync"]).0);
}

#[test]
fn a_git_hook_does_not_redirect_a_fetch() {
    let w = World::new();
    let before = everything(&w.path("app"));
    let mut command = w.command(env!("CARGO_BIN_EXE_undercar"), "app");
    command.env("GIT_DIR", w.path("app/.git"));
    let out = command
        .args(["connect", "https://example.com/org/lib"])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", text(&out));
    assert!(before == everything(&w.path("app")));
}
