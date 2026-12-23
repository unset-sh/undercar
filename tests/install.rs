//! `undercar install tools`: what it reports, and that nothing unchecked is run. No test uses a network.
#![cfg(unix)]
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::PathBuf,
    process::Command,
    sync::{Mutex, MutexGuard},
};

/// One at a time, because a program that another test still writes cannot start.
static ALONE: Mutex<()> = Mutex::new(());

struct Machine(
    tempfile::TempDir,
    #[allow(dead_code)] MutexGuard<'static, ()>,
);

impl Machine {
    /// A machine with Undercar, and these other programs.
    fn new(programs: &[(&str, &str)]) -> Self {
        let alone = ALONE.lock().unwrap_or_else(|e| e.into_inner());
        let machine = Self(tempfile::tempdir().unwrap(), alone);
        fs::create_dir_all(machine.path("bin")).unwrap();
        fs::copy(env!("CARGO_BIN_EXE_undercar"), machine.path("bin/undercar")).unwrap();
        for (name, text) in programs {
            let path = machine.path("bin").join(name);
            fs::write(&path, text).unwrap();
            fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
        }
        machine
    }

    fn path(&self, at: &str) -> PathBuf {
        self.0.path().join(at)
    }

    fn run(&self, args: &[&str]) -> String {
        let mut command = Command::new(self.path("bin/undercar"));
        command.args(args).current_dir(self.0.path()).env_clear();
        command
            .env("PATH", self.path("bin"))
            .env("HOME", self.path("home"));
        let out = command.output().unwrap();
        String::from_utf8([out.stdout, out.stderr].concat()).unwrap()
    }
}

#[test]
fn the_list_leaves_out_what_is_here() {
    let machine = Machine::new(&[("jq", ""), ("rg", "")]);
    let said = machine.run(&["install", "tools"]);
    assert!(said.contains("add --yes to do this"), "{said}");
    let (here, missing) = said.split_once("\nmissing:\n").unwrap();
    assert!(here.contains("rg is here") && here.contains("jq is here"));
    for name in ["ast-grep", "gh", "prek"] {
        assert!(missing.contains(&format!("  {name} ")), "{said}");
    }
    assert!(missing.contains(&machine.path("bin").display().to_string()));
    assert!(!missing.contains("cargo-llvm-cov"));
    assert!(!machine.path("home").exists());
    assert!(machine.run(&["install"]).contains("undercar install tools"));
}

#[test]
fn a_changed_installer_does_not_run() {
    // It writes its own installer to the path after `-o`.
    let curl = "#!/bin/sh\nwhile [ \"$1\" != -o ]; do shift; done\necho 'echo > ran' > \"$2\"\n";
    let machine = Machine::new(&[("curl", curl), ("jq", "mine")]);
    let said = machine.run(&["install", "tools", "--yes"]);
    assert!(said.contains("is not the one that was checked"), "{said}");
    assert!(!machine.path("bin/rg").exists());
    assert!(
        !machine
            .path("home/.local/share/undercar/tools/ran")
            .exists()
    );
    assert_eq!(fs::read_to_string(machine.path("bin/jq")).unwrap(), "mine");
}

#[test]
fn remove_takes_only_its_own_links() {
    let machine = Machine::new(&[("jq", "mine")]);
    let tools = machine.path("home/.local/share/undercar/tools");
    fs::create_dir_all(tools.join("data/15.0.0")).unwrap();
    fs::write(tools.join("data/15.0.0/rg"), "").unwrap();
    std::os::unix::fs::symlink(tools.join("data/15.0.0/rg"), machine.path("bin/rg")).unwrap();
    let said = machine.run(&["install", "tools"]);
    assert!(
        said.contains("text search, in place of an older version"),
        "{said}"
    );
    machine.run(&["install", "tools", "--remove", "--yes"]);
    assert!(!machine.path("bin/rg").exists() && !tools.exists());
    assert!(machine.path("bin/jq").exists());
}

#[test]
fn every_program_has_a_checksum_for_every_system() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/templates/install/");
    let read = |name: &str| fs::read_to_string(format!("{folder}{name}")).unwrap();
    let versions: toml_edit::DocumentMut = read("mise.toml").parse().unwrap();
    let lock: toml_edit::DocumentMut = read("mise.lock").parse().unwrap();
    for (name, version) in versions["tools"].as_table().unwrap() {
        let locked = lock["tools"][name].as_array_of_tables().unwrap();
        let locked = locked.get(0).unwrap();
        assert_eq!(locked["version"].as_str(), version.as_str(), "{name}");
        for system in ["linux-x64", "linux-arm64", "macos-x64", "macos-arm64"] {
            let file = &locked[&format!("platforms.{system}")];
            assert!(file["checksum"].as_str().unwrap().starts_with("sha256:"));
            assert!(
                file["url"]
                    .as_str()
                    .unwrap()
                    .starts_with("https://github.com/")
            );
        }
    }
}
