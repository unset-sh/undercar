//! What a note promises about the code, and whether `check` and the hook see that it holds.
use serde_json::json;
use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

struct Repo(tempfile::TempDir);

const NOTE: &str = "undercar/00-common/WA-00-00-00-120-001-swap.md";

impl Repo {
    /// A clone, because only one knows what is on the main branch.
    fn new(list: &str) -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(".", &["init", "--quiet", "-b", "main", "first"]);
        repo.git(".", &["clone", "--quiet", "--no-local", "first", "repo"]);
        repo.git("repo", &["switch", "--quiet", "-C", "main"]);
        repo.write(
            ".undercar.toml",
            "name = \"org/water\"\nproduct = \"WA\"\nnotes = \"undercar\"\n",
        );
        repo.write("src/old.rs", "pub fn old_pump() {}\n");
        repo.write(
            "src/main.rs",
            "mod old;\nfn main() {\n    old::old_pump();\n}\n",
        );
        repo.write("Cargo.toml", "[dependencies]\n");
        repo.note(list);
        repo.undercar(&["codes", "--write"]);
        repo.commit();
        repo.git("first", &["config", "receive.denyCurrentBranch", "ignore"]);
        repo.push();
        repo.git("repo", &["remote", "set-head", "origin", "main"]);
        repo.git("repo", &["switch", "--quiet", "-c", "swap"]);
        repo
    }

    fn git(&self, folder: &str, args: &[&str]) {
        let mut git = Command::new("git");
        git.current_dir(self.0.path().join(folder));
        git.args(["-c", "user.name=t", "-c", "user.email=t@example.com"]);
        git.args(["-c", "commit.gpgsign=false"]);
        assert!(git.args(args).status().unwrap().success(), "{args:?}");
    }

    fn commit(&self) {
        self.git("repo", &["add", "-A"]);
        self.git("repo", &["commit", "--quiet", "-m", "x"]);
    }

    fn push(&self) {
        self.git("repo", &["push", "--quiet", "origin", "HEAD:main"]);
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.0.path().join("repo").join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn remove(&self, path: &str) {
        fs::remove_file(self.0.path().join("repo").join(path)).unwrap();
    }

    fn note(&self, list: &str) {
        self.write(
            NOTE,
            &format!(
                "---\nid: 01a2a007-9776-7351-99a3-8edd68f3c9d8\ncode: WA-00-00-00-120-001\ntitle: \"Swap the pump\"\nstatus: current\nby: agent\nfiles: [src/main.rs]\n---\n\n# Swap the pump\n\nUse the package.\n\n**Done when:**\n\n{list}"
            ),
        );
    }

    fn undercar(&self, args: &[&str]) -> String {
        let out = self.command(args).output().unwrap();
        String::from_utf8(out.stdout).unwrap() + &String::from_utf8_lossy(&out.stderr)
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut run = Command::new(env!("CARGO_BIN_EXE_undercar"));
        run.args(args)
            .current_dir(self.0.path().join("repo"))
            .env("UNDERCAR_HOME", self.0.path().join("data"))
            .env("XDG_CONFIG_HOME", self.0.path().join("person"));
        run
    }

    fn task(&self, session: &str) -> String {
        let mut run = self.command(&["hook"]);
        let run = run.stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut run = run.spawn().unwrap();
        let input = json!({
            "session_id": session, "hook_event_name": "UserPromptSubmit",
            "prompt": "Go on with WA-00-00-00-120-001",
            "cwd": self.0.path().join("repo"),
        });
        write!(run.stdin.take().unwrap(), "{input}").unwrap();
        String::from_utf8(run.wait_with_output().unwrap().stdout).unwrap()
    }
}

const LIST: &str = "- [x] no file `src/old.rs`\n- [ ] no text `old_pump`\n- [ ] text `pump` in `Cargo.toml`\n- [ ] The pump is quiet.\n";

#[test]
fn a_plan_is_compared_with_the_code_here_and_on_the_main_branch() {
    let repo = Repo::new(LIST);
    let text = repo.undercar(&["check"]);
    for want in [
        "\"Swap the pump\": 0 of 3 hold here, 0 on the main branch. 1 more only a person or a test can tell\n",
        // A tick is no proof.
        "ticked off, but not so: no file `src/old.rs` (still there: src/old.rs)\n",
        // The note names it too, and does not count.
        "not yet: no text `old_pump` (still in src/main.rs:3, src/old.rs:1)\n",
        "not yet: text `pump` in `Cargo.toml` (not found)\n",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }

    repo.remove("src/old.rs");
    repo.write("Cargo.toml", "[dependencies]\npump = \"1\"\n");
    repo.write("src/main.rs", "fn main() {\n    old_pump();\n}\n");
    let text = repo.undercar(&["check"]);
    assert!(text.contains("2 of 3 hold here, 0 on the main"), "{text}");
    let only = "only here, not on the main branch: no file `src/old.rs`\n";
    assert!(text.contains(only), "{text}");
    let text = repo.undercar(&["check", "--since", "origin/main"]);
    let done = format!("DONE by this change, as planned\n  {NOTE}: no file `src/old.rs`\n");
    assert!(text.contains(&done), "{text}");
    assert!(!text.contains("PLANS"), "{text}");

    repo.write("src/main.rs", "fn main() {\n    pump::run();\n}\n");
    repo.commit();
    repo.push();
    let text = repo.undercar(&["check"]);
    let all = "3 of 3 hold here, 3 on the main branch. 1 more only a person or a test can tell\n\n";
    assert!(text.contains(all), "{text}");

    // Someone brings the old helper back.
    repo.write("src/copy.rs", "fn old_pump() {}\n");
    let text = repo.undercar(&["check", "--since", "origin/main"]);
    assert!(text.contains("\nUNDONE."), "{text}");
    let back = format!("  {NOTE}: no text `old_pump` (still in src/copy.rs:1)\n");
    assert!(text.contains(&back), "{text}");
    let text = repo.undercar(&["check"]);
    let label = "only on the main branch: no text `old_pump`";
    assert!(text.contains(label), "{text}");
}

#[test]
fn a_plan_that_cannot_be_checked_never_looks_finished() {
    let repo = Repo::new(
        "- no file `src/odl.rs`\n- no text `old_pump` in `scr/**`\n- no text `old_pump` in src\n- no file `scr/old/**`\n- no file `**/odl.rs`\n- no text `old_pump` in `link.rs`\n- no text `old_pump` in `li*.rs`\n- no text `x` in `latin.txt`\n",
    );
    std::os::unix::fs::symlink("src/main.rs", repo.0.path().join("repo/link.rs")).unwrap();
    fs::write(repo.0.path().join("repo/latin.txt"), b"caf\xe9\n").unwrap();
    let text = repo.undercar(&["check"]);
    for want in [
        ": 0 of 7 hold here, 0 on",
        "not sure: no file `**/odl.rs` (no commit here ever had it",
        "not sure: no text `old_pump` in `li*.rs` (not found, but not read: link.rs)",
        "not sure: no text `old_pump` in `link.rs` (not found, but not read: link.rs)",
        "not sure: no file `scr/old/**` (no commit here ever had it",
        "not sure: no file `src/odl.rs` (no commit here ever had it. Is the path right?)\n",
        "not sure: no text `old_pump` in `scr/**` (scr/** has no file, so nothing was searched. Is the path right?)\n",
        "not understood: no text `old_pump` in src. ",
        "not sure: no text `x` in `latin.txt` (not found, but not read: latin.txt)\n",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
}

#[test]
fn no_line_of_a_plan_is_left_out() {
    let repo = Repo::new(
        "- Callers:\n  - no text `old_pump`\n  - calm\n* no file `src//old.rs`\n\nAnd then:\n\n- No file `src/old.rs/`\n- Not a promise\n\n**Done when:**\n\n- [x] no file src/old.rs\n\n**Callers**\n\n- [x] Remove it\n  - [ ] docs updated\n\n## More\n\n- no file `src/ma*`\n",
    );
    let text = repo.undercar(&["check"]);
    for want in [
        ": 0 of 4 hold here, 0 on the main branch. 2 more only",
        "not yet: no text `old_pump` (still in",
        "not yet: no file `src//old.rs` (still there: src/old.rs)",
        "not yet: No file `src/old.rs/` (still there: src/old.rs)",
        "not understood: no file src/old.rs. ",
        "not yet: no file `src/ma*` (still there: src/main.rs)",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    let text = repo.task("first");
    assert!(text.contains("- Callers: calm\\n"), "{text}");
    assert!(text.contains("- docs updated\\n"), "{text}");
    // A tick does not hide a line that nobody can compare.
    assert!(
        text.contains("- no file src/old.rs (not understood"),
        "{text}"
    );
}

#[test]
fn a_change_answers_only_for_itself() {
    let repo = Repo::new("- no file `src/old.rs`\n- no text `old_pump` in `lib/**`\n");
    repo.write("lib/a.rs", "fn a() {}\n");
    repo.commit();
    repo.push();
    // The main branch goes on and removes the file.
    repo.git("repo", &["switch", "--quiet", "-c", "other"]);
    repo.remove("src/old.rs");
    repo.commit();
    repo.push();
    repo.git("repo", &["switch", "--quiet", "swap"]);
    repo.write("new.txt", "x\n");
    repo.commit();
    let text = repo.undercar(&["check", "--since", "origin/main"]);
    assert!(!text.contains("UNDONE"), "{text}");
    // A folder that moves away takes the proof with it.
    repo.remove("lib/a.rs");
    let text = repo.undercar(&["check", "--since", "origin/main"]);
    assert!(
        text.contains("(not sure any more: lib/** has no file"),
        "{text}"
    );
}

#[test]
fn a_file_that_was_not_read_is_no_proof() {
    let repo = Repo::new("- no text `old_queue`\n");
    let holds = ": 1 of 1 hold here";
    assert!(repo.undercar(&["check"]).contains(holds));
    // Neither a link nor a large file without the words stands in the way.
    std::os::unix::fs::symlink("main.rs", repo.0.path().join("repo/src/link.rs")).unwrap();
    repo.write("big.txt", &"a ".repeat(1 << 20));
    repo.write("logo.png", &"\0 ".repeat(1 << 20));
    assert!(repo.undercar(&["check"]).contains(holds));
    repo.write("big.txt", &("a ".repeat(1 << 20) + "\nold_queue"));
    let text = repo.undercar(&["check"]);
    assert!(text.contains("still in big.txt:2"), "{text}");
    repo.commit();
    let text = repo.undercar(&["check"]);
    assert!(text.contains("still in big.txt:2"), "{text}");
    repo.remove("big.txt");
    repo.write("src/secrets.ts", "old_queue\n");
    let text = repo.undercar(&["check"]);
    assert!(text.contains("not read: src/secrets.ts"), "{text}");
}

#[test]
fn a_pattern_that_was_there_once_holds() {
    let repo = Repo::new("- no file `src/ol*`\n- no file `sr?/old.rs`\n");
    repo.remove("src/old.rs");
    let text = repo.undercar(&["check"]);
    assert!(text.contains(": 2 of 2 hold here, 0 on the main"), "{text}");
    // It counts as there also if its name keeps Undercar from reading it.
    repo.note("- no file `src/secrets.ts`\n");
    repo.write("src/secrets.ts", "x\n");
    let text = repo.undercar(&["check"]);
    assert!(text.contains("(still there: src/secrets.ts)"), "{text}");
}

#[test]
fn an_agent_hears_what_is_really_left_of_its_task() {
    let repo = Repo::new(LIST);
    let text = repo.task("first");
    for want in [
        "- no file `src/old.rs` (still there: src/old.rs)",
        "- no text `old_pump` (still in src/main.rs:3, src/old.rs:1)",
        "- The pump is quiet.",
    ] {
        assert!(text.contains(want), "{want}\n{text}");
    }
    repo.remove("src/old.rs");
    let text = repo.task("second");
    assert!(!text.contains("no file `src/old.rs`"), "{text}");
    assert!(text.contains("1 more about the code hold here"), "{text}");
}

#[test]
fn an_archived_plan_and_a_plan_without_promises_say_nothing() {
    let repo = Repo::new("- The pump is quiet.\n");
    assert!(!repo.undercar(&["check"]).contains("PLANS"));
    repo.note(LIST);
    assert!(repo.undercar(&["check"]).contains("PLANS"));
    repo.undercar(&["archive", "WA-00-00-00-120-001"]);
    assert!(!repo.undercar(&["check"]).contains("PLANS"));
}

#[test]
fn a_replaced_package_is_gone_from_the_lists_and_the_code() {
    let repo = Repo::new("- no package `old-queue`\n- package `tokio`\n");
    let ask = |all: &str| repo.write("Cargo.toml", &format!("[dependencies]\n{all}"));
    let left = || repo.undercar(&["check"]);
    ask("old-queue = \"1\"\n");
    let text = left();
    assert!(
        text.contains("no package `old-queue` (still asked for in Cargo.toml)"),
        "{text}"
    );
    assert!(
        text.contains("package `tokio` (no list of packages asks for it)"),
        "{text}"
    );
    ask("tokio = \"1\"\n");
    repo.write(
        "src/old.rs",
        "pub fn old_pump() {\n    old_queue::push();\n}\n",
    );
    let text = left();
    assert!(text.contains("still imported in src/old.rs:2"), "{text}");
    assert!(text.contains("not sure: package `tokio`"), "{text}");
    repo.write(
        "src/old.rs",
        "pub fn old_pump() {\n    tokio::spawn(());\n}\n",
    );
    let text = left();
    assert!(text.contains("2 of 2 hold here"), "{text}");
}

#[test]
fn a_package_that_may_still_be_used_is_not_called_gone() {
    let list = "- no package `old-queue`\n";
    let good = "[dependencies]\nserde = \"1\"\n";
    for (path, text, want) in [
        (
            "web/package.json",
            "{\"dependencies\":{\"old-queue\":\"1\",}}",
            "not read: web/package.json",
        ),
        (
            "web/package.json",
            "{\"dependencies\":{\"q\":\"npm:old-queue@1\"}}",
            "still asked for in web/package.json",
        ),
        (
            "tool/Cargo.toml",
            "[dependencies]\nq = { package = \"old-queue\", version = \"1\" }\n",
            "still asked for in tool/Cargo.toml",
        ),
        (
            "requirements.txt",
            "Old_Queue==1\n",
            "still asked for in requirements.txt",
        ),
        (
            "a.test.ts",
            "jest.mock('old-queue');\n",
            "its name is still in a.test.ts:1",
        ),
        (
            "Pipfile",
            "[packages]\nold-queue = \"*\"\n",
            "its name is still in Pipfile:2",
        ),
        ("pnpm-lock.yaml", "old-queue: 1\n", "1 of 1 hold here"),
        (
            "dev-requirements.txt",
            "old-queue==1\n",
            "still asked for in dev-requirements.txt",
        ),
        (
            "Dockerfile",
            "FROM x\nRUN pip install old-queue\n",
            "its name is still in Dockerfile:2",
        ),
        (
            "environment.yml",
            "dependencies:\n  - old-queue\n",
            "its name is still in environment.yml:2",
        ),
        (
            "src/a.rs",
            "fn a() {\n    f(/* n */ old_queue::g());\n}\n",
            "still imported in src/a.rs:2",
        ),
        (
            "src/a.rs",
            "fn a() {\n    *old_queue::LOCK.lock() = 1;\n}\n",
            "still imported in src/a.rs:2",
        ),
        (
            "src/a.js",
            "f('src/**/*.js');\nimport q from 'old-queue';\n",
            "still imported in src/a.js:2",
        ),
        // None of these asks for the package.
        (
            "src/a.rs",
            "mod old_queue;\nfn a() {\n    old_queue::g();\n}\n",
            "1 of 1 hold here",
        ),
        (
            "src/a.rs",
            "/*\nuse old_queue::g;\n*/\nfn a() {}\n",
            "1 of 1 hold here",
        ),
        (
            "go.mod",
            "require old-queue v1.0.0 // indirect\n",
            "1 of 1 hold here",
        ),
        (
            "docker-compose.yml",
            "services:\n  old-queue:\n    x: 1\n",
            "1 of 1 hold here",
        ),
        ("fixture/package.json", "{ x", "1 of 1 hold here"),
        (
            "big.ts",
            &format!("import q from 'old-queue';\n{}", "// x\n".repeat(300_000)),
            "still imported in big.ts:1",
        ),
        // The words of a language model are data. The same name in a small list is a doubt.
        (
            "words.json",
            &format!("{{{}\"old-queue\": 1}}", "\"x\": 1,\n".repeat(30_000)),
            "1 of 1 hold here",
        ),
        (
            "page.html",
            &format!("{}import q from 'old-queue';\n", "<br>\n".repeat(50_000)),
            "its name is still in page.html:50001",
        ),
        (
            "words.json",
            "[\"old-queue\"]",
            "its name is still in words.json:1",
        ),
    ] {
        let repo = Repo::new(list);
        repo.write("Cargo.toml", good);
        repo.write(path, text);
        let said = repo.undercar(&["check"]);
        assert!(said.contains(want), "{want:?} in {said}");
    }
}
