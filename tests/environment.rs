//! The private list of a person's machines: what an agent sees, and what never gets out.
use std::{fs, path::Path, process::Command};

fn run(home: &Path, args: &[&str]) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
    // It has to work in any folder, also without Git.
    let command = command.arg("environment").args(args).current_dir(home);
    let command = command.env("UNDERCAR_HOME", home);
    let out = command.env("CLAUDE_CODE_SESSION_ID", "s").output().unwrap();
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

const LIST: &str = "\
places:
  homelab:
    what: Proxmox server at home.
    care: Ask before a restart
    needs: The VPN is on
    reach: ssh pve
    checked: 2020-01-01
    inside:
      media:
        what: Films
        runs: [immich, jellyfin]
      db: {what: Database, reach: ssh db}
  cloud:
    inside:
      db: {what: Customers, care: production}
";

#[test]
fn a_new_list_is_a_template_that_only_its_owner_can_read() {
    let home = tempfile::tempdir().unwrap();
    let (good, text) = run(home.path(), &[]);
    assert!(
        good && text.contains("--new") && text.contains("cloud container"),
        "{text}"
    );
    assert!(run(home.path(), &["--new"]).0);
    let file = home.path().join("environment.yaml");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(
            fs::metadata(&file).unwrap().permissions().mode() & 0o777,
            0o600
        );
    }
    let (_, text) = run(home.path(), &[]);
    assert!(
        text.contains("no entry yet") && !text.contains("Proxmox"),
        "{text}"
    );
    // It never replaces what someone wrote.
    fs::write(&file, LIST).unwrap();
    assert!(!run(home.path(), &["--new"]).0);
    assert_eq!(fs::read_to_string(&file).unwrap(), LIST);
    // Neither the calls nor their time.
    assert!(!home.path().join("log").exists());
}

#[test]
fn an_agent_sees_names_first_and_then_one_place() {
    let home = tempfile::tempdir().unwrap();
    fs::write(home.path().join("environment.yaml"), LIST).unwrap();
    let (_, text) = run(home.path(), &[]);
    assert!(
        text.contains("- homelab: Proxmox server at home. CARE: Ask before a restart. (checked ")
            && text.contains(" days ago)\n")
            && text.contains("\n  - media: Films. (never checked)\n")
            && text.contains("- cloud: nobody wrote down what it is."),
        "{text}"
    );
    assert!(!text.contains("ssh pve"), "{text}");
    let (_, text) = run(home.path(), &["Media"]);
    assert!(
        text.starts_with(
            "homelab/media (never checked)\n  what: Films\n  runs: immich, jellyfin\n"
        ) && text.contains("care, for all of homelab: Ask before a restart")
            && text.contains("needs, for all of homelab: The VPN is on")
            && text.contains("reach: not said. See undercar environment homelab"),
        "{text}"
    );
    // Two of the same name are never mixed up.
    let (_, text) = run(home.path(), &["db"]);
    assert!(
        text.contains("homelab/db (") && text.contains("cloud/db ("),
        "{text}"
    );
    let (_, text) = run(home.path(), &["cloud/db"]);
    assert!(
        text.contains("care: production") && !text.contains("homelab"),
        "{text}"
    );
    let (good, text) = run(home.path(), &["nas"]);
    assert!(!good && text.contains("homelab/media"), "{text}");
}

#[test]
fn a_password_in_the_list_is_never_shown() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("environment.yaml");
    for (bad, names) in [
        (
            "    reach: https://me:hunter2@nas\n",
            "reach: of nas looks as if",
        ),
        (
            "    password: hunter2\n",
            "password: of nas is no known field",
        ),
        (
            "    note: {password: hunter2}\n",
            "note: of nas is left out",
        ),
        ("    hunter2\n", "no valid YAML"),
        ("    what: [hunter2\n", "no valid YAML"),
        ("    inside: hunter2\n", "inside: of nas has to hold"),
        ("password: hunter2\n", "stands beside places:"),
        ("    reach: mysql -phunter2\n", "reach: of nas looks as if"),
    ] {
        fs::write(&file, format!("places:\n  nas:\n    care: slow\n{bad}")).unwrap();
        for args in [&[][..], &["nas"]] {
            let (_, text) = run(home.path(), args);
            assert!(
                text.contains(names) && !text.contains("hunter2"),
                "{bad}: {text}"
            );
        }
    }
}

#[test]
fn what_is_left_out_is_said_also_when_a_name_is_not_found() {
    let home = tempfile::tempdir().unwrap();
    let file = home.path().join("environment.yaml");
    fs::write(&file, "places:\n  nas: Files\n  cloud: {what: Shop}\n").unwrap();
    let (good, text) = run(home.path(), &["nas"]);
    assert!(!good && text.contains("It has cloud"), "{text}");
    assert!(text.contains("nas has to hold fields"), "{text}");
    // A key in the place of a name, and one that would fill the answer.
    let key = format!("ghp_{}", "a1".repeat(18));
    let long = "n".repeat(900);
    fs::write(
        &file,
        format!("places:\n  {key}: {{{key}: 1}}\n  {long}: {{}}\n"),
    )
    .unwrap();
    let (_, text) = run(home.path(), &[]);
    assert!(
        !text.contains("ghp_") && !text.contains(&"n".repeat(61)),
        "{text}"
    );
    assert!(text.contains("looks like a key"), "{text}");
}

#[test]
fn a_list_that_others_could_get_is_pointed_out() {
    let home = tempfile::tempdir().unwrap();
    let git = Command::new("git")
        .args(["init", "-q"])
        .current_dir(home.path())
        .status();
    assert!(git.unwrap().success());
    fs::write(home.path().join("environment.yaml"), LIST).unwrap();
    let (_, text) = run(home.path(), &[]);
    assert!(text.contains("inside the Git repository"), "{text}");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let open = fs::Permissions::from_mode(0o644);
        fs::set_permissions(home.path().join("environment.yaml"), open).unwrap();
        assert!(run(home.path(), &[]).1.contains("chmod 600"));
    }
}
