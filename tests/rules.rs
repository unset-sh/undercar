//! ast-grep rules that name the note they enforce.
use std::{fs, process::Command};

struct Repo(tempfile::TempDir);

const CODE: &str = "AB-00-04-00-220-001";

impl Repo {
    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn git(&self, args: &[&str]) {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let mut git = Command::new("git");
        let git = git.args(user).args(args).current_dir(self.0.path());
        assert!(git.status().unwrap().success());
    }

    fn run(&self, args: &[&str]) -> (bool, String) {
        let mut command = Command::new(env!("CARGO_BIN_EXE_undercar"));
        command.env("GIT_AUTHOR_NAME", "t");
        command.current_dir(self.0.path()).args(args);
        command.env("UNDERCAR_HOME", self.0.path().join(".git/home"));
        let out = command.output().unwrap();
        (out.status.success(), String::from_utf8(out.stdout).unwrap())
    }
}

#[test]
fn a_rule_and_its_note_stay_together() {
    let repo = Repo(tempfile::tempdir().unwrap());
    repo.git(&["init", "--quiet"]);
    repo.git(&["commit", "--quiet", "--allow-empty", "-m", "x"]);
    assert!(repo.run(&["init", "--product", "AB", "--yes"]).0);
    repo.write("tools/sgconfig.yml", "ruleDirs: [./rules/]\n");
    repo.write("sgconfig.yml", "ruleDirs:\n- lint\n");
    repo.write("ci/x.txt", "");
    let (_, new) = repo.run(&["new", "00-04-00", "220", "May code unwrap?", "--file", "ci"]);
    assert!(
        new.starts_with(CODE) && new.contains("ast-grep rule"),
        "{new}"
    );

    let rule = |code: &str| {
        format!(
            "id: first\nlanguage: rust\nrule: {{pattern: a}}\n---\nid: no-unwrap\nseverity: error\nmessage: Return it, see {code}\nlanguage: rust\nrule: {{pattern: $X.unwrap()}}\n"
        )
    };
    repo.write("lint/deep/a.yml", &rule(CODE));
    repo.write("tools/rules/b.yaml", &rule("CD-00-04-00-220-009"));
    // ast-grep does not read this one.
    repo.write("ci/a.yml", &rule("AB-00-04-00-220-009"));
    let (good, text) = repo.run(&["check"]);
    assert!(good, "{text}");
    let (_, text) = repo.run(&["links", CODE]);
    let want =
        format!("ast-grep rule no-unwrap [error] Return it, see {CODE}\n    lint/deep/a.yml");
    assert!(text.contains(&want), "{text}");

    repo.write("tools/rules/b.yaml", &rule("AB-00-04-00-220-009"));
    let (good, text) = repo.run(&["check"]);
    assert!(
        !good && text.contains("tools/rules/b.yaml: a rule names AB-00-04-00-220-009"),
        "{text}"
    );
    repo.write("tools/rules/b.yaml", "id: b\n");

    assert!(repo.run(&["archive", CODE]).0);
    let (good, text) = repo.run(&["check"]);
    assert!(!good && text.contains("which is archived"), "{text}");
}
