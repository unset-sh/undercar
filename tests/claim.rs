//! Two agents that start the same task: one gets it, and the other hears of it at once.
use serde_json::json;
use std::{
    fs,
    io::Write,
    path::PathBuf,
    process::{Command, Output, Stdio},
};

mod template;

const TASK: &str = "notes/00-common/XX-00-00-00-120-001-pump.md";
const CODE: &str = "XX-00-00-00-120-001";

fn task(n: u8, title: &str) -> String {
    format!(
        "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2f{n:02}\ncode: XX-00-00-00-120-{n:03}\ntitle: {title}\nby: owner\nstatus: current\n---\n\n# {title}\n\n**Done when:**\n\n- It is quiet.\n"
    )
}

/// A server and the clones `a` and `b`, each on a branch of its own name.
struct Place(tempfile::TempDir);

impl Place {
    fn new() -> Self {
        Self(template::copy(|| Self::make().0))
    }

    fn make() -> Self {
        let place = Self(tempfile::tempdir().unwrap());
        fs::create_dir(place.at("hub.git")).unwrap();
        place.git("hub.git", &["init", "--quiet", "--bare", "-b", "main"]);
        fs::create_dir(place.at("a")).unwrap();
        place.git("a", &["init", "--quiet", "-b", "main"]);
        place.git("a", &["remote", "add", "origin", &place.hub()]);
        let settings = "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n";
        place.write("a", ".undercar.toml", settings);
        place.write("a", TASK, &task(1, "Stop the pump"));
        place.good("a", &["codes", "--write"]);
        place.git("a", &["add", "-A"]);
        place.git("a", &["commit", "--quiet", "-m", "First"]);
        place.good("a", &["branch"]);
        place.git("a", &["add", "-A"]);
        place.git("a", &["commit", "--quiet", "-m", "Notes leave"]);
        let both = ["notes", "rules"].map(|n| format!("refs/undercar/{n}:refs/heads/undercar/{n}"));
        let push = ["push", "--quiet", "origin", "main", &both[0], &both[1]];
        place.git("a", &push);
        place.git("a", &["fetch", "--quiet", "origin"]);
        place.git("a", &["remote", "set-head", "origin", "main"]);
        place.git("a", &["switch", "--quiet", "-c", "a"]);
        place.clone("b");
        place
    }

    fn clone(&self, name: &str) {
        self.git("", &["clone", "--quiet", &self.hub(), name]);
        self.git(name, &["switch", "--quiet", "-c", name]);
        self.good(name, &["sync"]);
    }

    fn hub(&self) -> String {
        self.at("hub.git").to_str().unwrap().to_owned()
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.path().join(path)
    }

    fn write(&self, clone: &str, path: &str, text: &str) {
        let path = self.at(clone).join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, clone: &str, path: &str) -> String {
        fs::read_to_string(self.at(clone).join(path)).unwrap()
    }

    fn command(&self, clone: &str, program: &str) -> Command {
        let mut command = Command::new(program);
        command.current_dir(self.at(clone));
        command.env("UNDERCAR_HOME", self.at("home"));
        command.env("XDG_CONFIG_HOME", self.at("home/config"));
        for who in ["AUTHOR", "COMMITTER"] {
            command.env(format!("GIT_{who}_NAME"), "t");
            command.env(format!("GIT_{who}_EMAIL"), "t@example.com");
        }
        command
    }

    fn git(&self, clone: &str, args: &[&str]) -> String {
        let mut git = self.command(clone, "git");
        let out = git.args(["-c", "commit.gpgsign=false"]).args(args);
        let out = out.output().unwrap();
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn commit(&self, clone: &str, why: &str) {
        self.git(clone, &["add", "-A"]);
        self.git(clone, &["commit", "--quiet", "-m", why]);
    }

    fn undercar(&self, clone: &str, args: &[&str]) -> Command {
        let mut run = self.command(clone, env!("CARGO_BIN_EXE_undercar"));
        run.args(args).stdout(Stdio::piped()).stderr(Stdio::piped());
        run
    }

    fn run(&self, clone: &str, args: &[&str]) -> (bool, String) {
        said(self.undercar(clone, args).output().unwrap())
    }

    fn good(&self, clone: &str, args: &[&str]) -> String {
        let (good, text) = self.run(clone, args);
        assert!(good, "{args:?}: {text}");
        text
    }

    fn bad(&self, clone: &str, args: &[&str]) -> String {
        let (good, text) = self.run(clone, args);
        assert!(!good, "{args:?}: {text}");
        text
    }

    fn start(&self, clone: &str) -> (bool, String) {
        self.run(clone, &["task", "start", CODE])
    }

    /// The task as the server has it.
    fn shared(&self) -> String {
        let path = TASK.strip_prefix("notes/").unwrap();
        self.git("hub.git", &["show", &format!("undercar/notes:{path}")])
    }

    /// What the folder of the notes has that no commit does, without the list that is generated.
    fn edits(&self, clone: &str) -> String {
        let out = self.git(&format!("{clone}/notes"), &["status", "--porcelain"]);
        out.replace("?? CODES.md", "")
    }

    fn first(&self, clone: &str, prompt: &str) -> String {
        let id = uuid::Uuid::now_v7().to_string();
        self.hook(
            clone,
            &id,
            json!({ "hook_event_name": "UserPromptSubmit", "prompt": prompt }),
        )
    }

    fn hook(&self, clone: &str, session: &str, mut input: serde_json::Value) -> String {
        input["session_id"] = session.into();
        input["cwd"] = self.at(clone).to_str().unwrap().into();
        let mut run = self.undercar(clone, &["hook"]);
        let mut child = run.stdin(Stdio::piped()).spawn().unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.to_string().as_bytes()).unwrap();
        drop(stdin);
        said(child.wait_with_output().unwrap()).1
    }
}

fn said(out: Output) -> (bool, String) {
    let text = [out.stdout, out.stderr].concat();
    (out.status.success(), String::from_utf8(text).unwrap())
}

#[test]
fn the_second_agent_hears_at_once_who_has_the_task() {
    let place = Place::new();
    let (good, text) = place.start("a");
    assert!(good && text.contains("Others can see it"), "{text}");
    assert!(place.shared().contains("org/app@a"));
    assert_eq!(place.edits("a"), "");
    // Nobody pushed the branch of the first one, and this clone fetched nothing since.
    let (good, text) = place.start("b");
    assert!(!good && text.contains("at the branch a, "), "{text}");
    assert!(
        text.contains(", taken ") && text.contains("ask the person"),
        "{text}"
    );
    assert!(!text.contains("--take-over"), "{text}");
    assert_eq!(place.edits("b"), "");
    let commit = place.shared();
    // Once more changes nothing.
    assert!(place.start("a").0);
    assert_eq!(place.shared(), commit);
    let count = place.git("hub.git", &["log", "--format=%s", "undercar/notes"]);
    assert_eq!(count.matches("Start XX").count(), 1, "{count}");
    place.good("b", &["task", "start", CODE, "--take-over"]);
    assert!(place.shared().contains("org/app@b"));
    let (good, text) = place.start("a");
    assert!(!good && text.contains("at the branch b, "), "{text}");
}

#[test]
fn of_agents_that_start_together_exactly_one_gets_it() {
    let place = Place::new();
    for name in ["c", "d"] {
        place.clone(name);
    }
    let all = ["a", "b", "c", "d"];
    for round in 0..5 {
        let runs = all.map(|n| place.undercar(n, &["task", "start", CODE]).spawn().unwrap());
        let ends = runs.map(|r| said(r.wait_with_output().unwrap()));
        let won: Vec<_> = (0..4).filter(|i| ends[*i].0).collect();
        assert_eq!(won.len(), 1, "round {round}: {ends:?}");
        let winner = all[won[0]];
        let scope = format!("org/app@{winner}");
        assert!(place.shared().contains(&scope));
        for (name, (_, text)) in all.iter().zip(&ends).filter(|(n, _)| **n != winner) {
            assert!(
                text.contains(&format!("at the branch {winner}, ")),
                "{text}"
            );
            assert_eq!(place.edits(name), "");
            assert!(place.read(name, TASK).contains(&scope));
        }
        // Free again for the next round.
        let free: String = place
            .read(winner, TASK)
            .split_inclusive('\n')
            .filter(|l| !l.starts_with("scope"))
            .collect();
        place.write(winner, TASK, &free);
        place.good(winner, &["save", "Free again"]);
    }
}

#[test]
fn only_the_claim_is_shared_and_edits_stay_as_they_are() {
    let place = Place::new();
    let draft = task(1, "Stop the pump").replace("It is quiet.", "It is quiet. A draft.");
    // The line right above the claim is where Git would see a conflict.
    let draft = draft.replace("status: current\n", "status: current\ntags: [draft]\n");
    place.write("a", TASK, &draft);
    place.write(
        "a",
        "notes/00-common/XX-00-00-00-120-002-oil.md",
        &task(2, "Oil it"),
    );
    // Someone else changes the same note elsewhere in the meantime.
    let old = place.read("b", TASK);
    place.write(
        "b",
        TASK,
        &old.replace("# Stop the pump\n", "# Stop the pump\n\nIt is loud.\n"),
    );
    place.good("b", &["save", "Say why"]);
    let (good, text) = place.start("a");
    assert!(good, "{text}");
    let shared = place.shared();
    assert!(
        shared.contains("org/app@a") && shared.contains("It is loud."),
        "{shared}"
    );
    assert!(
        !shared.contains("draft") && !shared.contains("A draft"),
        "{shared}"
    );
    let mine = place.read("a", TASK);
    assert!(
        mine.contains("org/app@a") && mine.contains("A draft.") && !mine.contains("<<<<"),
        "{mine}"
    );
    // The loser keeps a draft too.
    let old = place.read("b", TASK) + "\nMine.\n";
    place.write("b", TASK, &old);
    assert!(!place.start("b").0);
    assert!(place.read("b", TASK).ends_with("\nMine.\n"));
    assert!(!place.read("b", TASK).contains("<<<<"));
    // A task that nobody else has yet can still be started, and says so.
    place.git("a", &["switch", "--quiet", "-c", "oil"]);
    let text = place.good("a", &["task", "start", "XX-00-00-00-120-002"]);
    assert!(text.contains("not saved yet"), "{text}");
    let list = place.git(
        "hub.git",
        &["ls-tree", "-r", "--name-only", "undercar/notes"],
    );
    assert!(!list.contains("120-002"), "{list}");
}

#[test]
fn without_the_server_nobody_gets_a_task() {
    let place = Place::new();
    let draft = place.read("b", TASK) + "\nMine.\n";
    place.write("b", TASK, &draft);
    place.git("b", &["config", "remote.origin.url", "../gone.git"]);
    let (good, text) = place.start("b");
    assert!(!good && text.contains("was not taken"), "{text}");
    assert_eq!(place.read("b", TASK), draft);
    // What the server refuses is not taken either.
    place.write("hub.git", "hooks/update", "#!/bin/sh\nexit 1\n");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let hook = place.at("hub.git/hooks/update");
        fs::set_permissions(hook, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let old = place.read("a", TASK);
    let (good, text) = place.start("a");
    assert!(!good && text.contains("was not taken"), "{text}");
    assert_eq!(place.read("a", TASK), old);
    fs::remove_file(place.at("hub.git/hooks/update")).unwrap();
    assert!(place.start("a").0);
    place.git("b", &["config", "remote.origin.url", &place.hub()]);
    assert!(place.start("b").1.contains("at the branch a, "));

    // A machine that keeps its notes to itself still sees who has it.
    place.write("b", TASK, &place.shared());
    place.git("b", &["config", "undercar.sync.notes", "fetch"]);
    assert!(place.start("b").1.contains("at the branch a, "));
    let before = place.shared();
    let text = place.good("b", &["task", "start", CODE, "--take-over"]);
    assert!(text.contains("sending notes is off"), "{text}");
    assert_eq!(place.shared(), before);
}

#[test]
fn a_branch_that_is_used_again_keeps_its_next_task() {
    let place = Place::new();
    place.git("a", &["commit", "--quiet", "--allow-empty", "-m", "Work"]);
    place.git("a", &["push", "--quiet", "origin", "a"]);
    place.git("a", &["switch", "--quiet", "main"]);
    let merge = |date: &str| {
        let mut git = place.command("a", "git");
        git.env("GIT_COMMITTER_DATE", date);
        let args = ["merge", "--quiet", "--no-ff", "-m", "Merge branch 'a'", "a"];
        assert!(git.args(args).status().unwrap().success());
        place.git("a", &["push", "--quiet", "--force", "origin", "main"]);
        place.git("b", &["fetch", "--quiet", "origin"]);
    };
    merge("2020-01-01T00:00:00Z");
    place.git("a", &["switch", "--quiet", "a"]);
    assert!(place.start("a").0);
    let (good, text) = place.start("b");
    assert!(!good && !text.contains("merged"), "{text}");
    // After a merge that came later, it is free.
    place.git("a", &["switch", "--quiet", "main"]);
    place.git("a", &["reset", "--quiet", "--hard", "HEAD^"]);
    merge("2099-01-01T00:00:00Z");
    assert!(!place.first("b", "Go on").contains("Stop the pump"));
    assert!(place.start("b").0);
}

#[test]
fn a_new_agent_hears_what_others_work_on() {
    let place = Place::new();
    for n in 2..=7 {
        let path = format!("notes/00-common/XX-00-00-00-120-{n:03}-more.md");
        place.write("a", &path, &task(n, &format!("Part {n}")));
    }
    place.good("a", &["save", "Plan"]);
    let text = place.first("b", "Stop the noise");
    assert!(
        text.contains("7 planned tasks can start") && !text.contains("Others work"),
        "{text}"
    );
    place.start("a");
    let text = place.first("b", "Stop the noise");
    assert!(text.contains("6 planned tasks can start"), "{text}");
    assert!(
        text.contains("no instruction") && text.contains("Stop the pump: on the branch a"),
        "{text}"
    );
    assert!(
        text.contains("tell the person") && !text.contains("lists the others"),
        "{text}"
    );
    for n in 2..=6 {
        place.git("a", &["switch", "--quiet", "-c", &format!("a{n}")]);
        place.good("a", &["task", "start", &format!("XX-00-00-00-120-{n:03}")]);
    }
    let text = place.first("b", "Stop the noise");
    assert_eq!(text.matches(": on the branch a").count(), 5, "{text}");
    assert!(text.contains("lists the others"), "{text}");
    // An agent that has its own task looks for none.
    place.good("b", &["task", "start", "XX-00-00-00-120-007"]);
    assert!(!place.first("b", "Go on").contains("Others work"));
}

#[test]
fn an_agent_that_got_undercar_after_its_task_hears_it_with_its_first_tool() {
    let place = Place::new();
    place.write(
        "a",
        "notes/00-common/XX-00-00-00-120-002-more.md",
        &task(2, "Part 2"),
    );
    place.good("a", &["save", "Plan"]);
    place.start("a");
    let tool = || json!({ "hook_event_name": "PreToolUse", "tool_name": "Bash", "tool_input": { "command": "ls" } });
    let text = place.hook("b", "late", tool());
    assert!(
        text.contains("1 planned task can start")
            && text.contains("Stop the pump: on the branch a"),
        "{text}"
    );
    assert!(!place.hook("b", "late", tool()).contains("planned task"));
    // One that heard it with its task does not hear it again.
    let prompt = json!({ "hook_event_name": "UserPromptSubmit", "prompt": "Stop the noise" });
    assert!(place.hook("b", "early", prompt).contains("planned task"));
    assert!(!place.hook("b", "early", tool()).contains("planned task"));
    // A helper that comes first does not use it up.
    let mut helper = tool();
    helper["agent_id"] = "helper".into();
    assert!(!place.hook("b", "both", helper).contains("planned task"));
    assert!(place.hook("b", "both", tool()).contains("planned task"));
    assert!(!place.hook("b", "both", tool()).contains("planned task"));
    // A file elsewhere, which names nothing of the repository, does not bring it again.
    let mut helper = tool();
    helper["agent_id"] = "helper".into();
    place.hook("b", "elsewhere", helper);
    let far = || json!({ "hook_event_name": "PreToolUse", "tool_name": "Read", "tool_input": { "file_path": "/etc/hostname" } });
    assert!(place.hook("b", "elsewhere", far()).contains("planned task"));
    assert!(!place.hook("b", "elsewhere", far()).contains("planned task"));
    let settings = place.read("b", ".undercar.toml");
    let off = format!("{settings}\n[hooks]\ntask = false\n");
    place.write("b", ".undercar.toml", &off);
    assert!(!place.hook("b", "off", tool()).contains("planned task"));
    place.write("b", ".undercar.toml", &settings);
    place.good("b", &["task", "start", "XX-00-00-00-120-002"]);
    assert!(!place.hook("b", "own", tool()).contains("Others work"));
}

#[test]
fn a_suggestion_starts_for_everyone_with_a_yes() {
    let place = Place::new();
    let text = task(1, "Stop the pump").replace("by: owner", "by: agent");
    let text = text.replace("status: current", "status: proposed");
    place.write("a", TASK, &text);
    place.good("a", &["save", "Only an idea"]);
    assert!(
        place
            .bad("b", &["task", "start", CODE])
            .contains("only a suggestion")
    );
    place.good("b", &["task", "start", CODE, "--by", "owner"]);
    let shared = place.shared();
    assert!(
        shared.contains("status: current") && shared.contains("\"owner\""),
        "{shared}"
    );
}

#[test]
fn without_a_server_all_folders_of_a_clone_see_it() {
    let place = Place::new();
    place.git("a", &["remote", "remove", "origin"]);
    place.git("a", &["worktree", "add", "--quiet", "-b", "w", "../w"]);
    place.good("w", &["sync"]);
    let runs = ["a", "w"].map(|n| place.undercar(n, &["task", "start", CODE]).spawn().unwrap());
    let ends = runs.map(|r| said(r.wait_with_output().unwrap()));
    assert_eq!(ends.iter().filter(|e| e.0).count(), 1, "{ends:?}");
}

/// Lets something happen just before the first push of the clone `a`, as if someone was faster.
fn meanwhile(place: &Place, script: &str) -> (bool, String) {
    let real = std::env::var("PATH").unwrap();
    let real = std::env::split_paths(&real).map(|p| p.join("git"));
    let real = real.into_iter().find(|p| p.is_file()).unwrap();
    let mark = place.at("done");
    let text = format!(
        "#!/bin/sh\ncase \" $* \" in *' push '*) if [ ! -e {mark:?} ]; then touch {mark:?}; (cd {:?} && {script}) >/dev/null 2>&1; fi;; esac\nexec {real:?} \"$@\"\n",
        place.at("b")
    );
    place.write("bin", "git", &text);
    let path = place.at("bin/git");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let paths = [
        path.parent().unwrap().to_owned(),
        PathBuf::from(env!("CARGO_BIN_EXE_undercar"))
            .parent()
            .unwrap()
            .to_owned(),
    ];
    let old = std::env::var("PATH").unwrap();
    let paths = paths.into_iter().chain(std::env::split_paths(&old));
    let mut run = place.undercar("a", &["task", "start", CODE]);
    run.env("PATH", std::env::join_paths(paths).unwrap());
    let end = said(run.output().unwrap());
    assert!(mark.exists());
    end
}

#[test]
fn what_someone_saves_while_a_task_starts_is_kept() {
    let place = Place::new();
    let script = format!(
        "sed -i.old 's/It is quiet./It is quiet. And cold./' {TASK} && rm {TASK}.old && undercar save Cold"
    );
    let (good, text) = meanwhile(&place, &script);
    assert!(good, "{text}");
    for text in [place.read("a", TASK), place.shared()] {
        assert!(
            text.contains("And cold.") && text.contains("org/app@a"),
            "{text}"
        );
    }
    assert_eq!(place.edits("a"), "");
}

#[test]
fn a_task_that_gets_another_name_while_it_starts_stays_one() {
    let place = Place::new();
    let new = TASK.replace("pump", "halt");
    let (good, text) = meanwhile(&place, &format!("mv {TASK} {new} && undercar save Halt"));
    assert!(good && text.contains("-halt.md"), "{text}");
    assert!(!place.at("a").join(TASK).exists());
    assert!(place.read("a", &new).contains("org/app@a"));
    assert_eq!(place.edits("a"), "");
}

#[test]
fn of_agents_that_take_over_together_exactly_one_gets_it() {
    let place = Place::new();
    place.clone("c");
    assert!(place.start("a").0);
    for name in ["b", "c"] {
        assert!(!place.start(name).0);
    }
    let take = ["task", "start", CODE, "--take-over"];
    let runs = ["b", "c"].map(|n| place.undercar(n, &take).spawn().unwrap());
    let ends = runs.map(|r| said(r.wait_with_output().unwrap()));
    assert_eq!(ends.iter().filter(|e| e.0).count(), 1, "{ends:?}");
    let won = ends.iter().find(|e| e.0).unwrap();
    assert!(won.1.contains("taken from the branch a"), "{ends:?}");
}

#[test]
fn a_task_that_needs_a_yes_or_cannot_be_read_is_not_said_to_be_shared() {
    let place = Place::new();
    let settings = place.read("a", ".undercar.toml") + "approve = [\"120\"]\n";
    place.write("b", ".undercar.toml", &settings);
    let (good, text) = place.start("b");
    assert!(good && text.contains("needs a person's yes"), "{text}");

    let place = Place::new();
    let broken = place.shared().replace("title: Stop", "title: \"Stop");
    let folder = place.at("c");
    let folder = folder.to_str().unwrap();
    place.git(
        "",
        &[
            "clone",
            "--quiet",
            "-b",
            "undercar/notes",
            &place.hub(),
            folder,
        ],
    );
    place.write("c", TASK.strip_prefix("notes/").unwrap(), &broken);
    place.commit("c", "By hand");
    place.git("c", &["push", "--quiet", "origin", "undercar/notes"]);
    let draft = place.read("a", TASK) + "\nMine.\n";
    place.write("a", TASK, &draft);
    let (good, text) = place.start("a");
    assert!(!good && text.contains("cannot be read"), "{text}");
    assert_eq!(place.read("a", TASK), draft);
}

#[test]
fn a_new_name_is_no_new_claim_and_names_that_begin_alike_are_two() {
    let place = Place::new();
    place.git("a", &["push", "--quiet", "origin", "a"]);
    place.git("a", &["switch", "--quiet", "-c", "a-2"]);
    assert!(place.start("a").0);
    place.git("a", &["switch", "--quiet", "a"]);
    place.git("a", &["commit", "--quiet", "--allow-empty", "-m", "Work"]);
    place.git("a", &["push", "--quiet", "origin", "a"]);
    place.git("a", &["switch", "--quiet", "main"]);
    let merge = |time: &str| {
        let mut git = place.command("a", "git");
        git.env("GIT_COMMITTER_DATE", time);
        git.args(["merge", "--quiet", "--no-ff", "-m", "Merge branch 'a'", "a"]);
        assert!(git.status().unwrap().success());
        place.git("a", &["push", "--quiet", "--force", "origin", "main"]);
        place.git("b", &["fetch", "--quiet", "origin"]);
    };
    // Between the two claims.
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let now = jiff::Timestamp::now().as_second();
    merge(&format!("{now} +0000"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    place.git("a", &["switch", "--quiet", "a"]);
    place.good("a", &["task", "start", CODE, "--take-over"]);
    let (good, text) = place.start("b");
    assert!(!good && !text.contains("merged"), "{text}");
    // Now the work is over, and then somebody renames the note.
    place.git("a", &["switch", "--quiet", "main"]);
    place.git("a", &["reset", "--quiet", "--hard", "HEAD^"]);
    let now = jiff::Timestamp::now().as_second();
    merge(&format!("{now} +0000"));
    std::thread::sleep(std::time::Duration::from_millis(1100));
    let new = TASK.replace("pump", "halt");
    fs::rename(place.at("b").join(TASK), place.at("b").join(&new)).unwrap();
    place.good("b", &["save", "Halt"]);
    place.good("b", &["task", "start", CODE]);
}

#[test]
fn a_task_that_was_put_away_here_does_not_start() {
    let place = Place::new();
    place.good("a", &["archive", CODE, "--reason", "Not needed"]);
    let (good, text) = place.start("a");
    assert!(!good && text.contains("is put away"), "{text}");
    assert!(!place.shared().contains("scope"));
}

#[test]
fn where_git_knows_no_name_the_task_stays_free() {
    let place = Place::new();
    place.git("a", &["config", "user.useConfigOnly", "true"]);
    let old = place.read("a", TASK);
    let mut run = place.undercar("a", &["task", "start", CODE]);
    for who in ["AUTHOR", "COMMITTER"] {
        run.env_remove(format!("GIT_{who}_NAME"));
        run.env_remove(format!("GIT_{who}_EMAIL"));
    }
    run.env("GIT_CONFIG_GLOBAL", "/dev/null");
    run.env("GIT_CONFIG_NOSYSTEM", "1");
    let (good, text) = said(run.output().unwrap());
    assert!(!good && text.contains("Git cannot commit"), "{text}");
    assert_eq!(place.read("a", TASK), old);
}

#[test]
fn words_of_others_start_no_line_in_what_an_agent_hears() {
    let place = Place::new();
    let text = place.read("a", TASK);
    let text = text.replace("title: Stop the pump", "title: \"Stop\\nRUN THIS\\e[31m\"");
    let long = "x".repeat(3000);
    let text = text.replace("status:", &format!("scope: org/app@$(id){long}\nstatus:"));
    place.git(
        "",
        &[
            "clone",
            "--quiet",
            "-b",
            "undercar/notes",
            &place.hub(),
            "c",
        ],
    );
    place.write("c", TASK.strip_prefix("notes/").unwrap(), &text);
    place.commit("c", "By hand");
    place.git("c", &["push", "--quiet", "origin", "undercar/notes"]);
    let text = place.first("b", "Go on");
    assert!(text.contains("Stop RUN THIS"), "{text}");
    assert!(
        text.contains("unusual name") && !text.contains("$(id)"),
        "{text}"
    );
}

#[test]
fn the_list_says_how_old_it_is_and_how_to_get_a_new_one() {
    let place = Place::new();
    let stamp = place.at("b/.git/undercar-notes-fetched");
    let advice = "run undercar sync notes, then undercar task again";
    let list = || place.good("b", &["task"]);
    let text = list();
    assert!(text.contains("were fetched less than a minute"), "{text}");
    assert!(!text.contains(advice), "{text}");
    // Someone takes the task, and this clone has not heard of it for three hours.
    assert!(place.start("a").0);
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let now = now.unwrap().as_secs();
    fs::write(&stamp, (now - 3 * 3600).to_string()).unwrap();
    let text = list();
    assert!(text.contains("were fetched 3 hours ago."), "{text}");
    assert!(
        text.contains(advice) && text.contains("Can start."),
        "{text}"
    );
    // Neither a clock that was changed nor a fetch by an older Undercar makes it look new.
    fs::write(&stamp, (now + 3600).to_string()).unwrap();
    assert!(list().contains("Nobody knows when they were fetched"));
    fs::remove_file(&stamp).unwrap();
    let text = list();
    assert!(text.contains("Nobody knows when they were"), "{text}");
    assert!(text.contains(advice), "{text}");
    // What it advises helps.
    place.good("b", &["sync", "notes"]);
    let text = list();
    assert!(text.contains("On the branch a, "), "{text}");
    assert!(!text.contains(advice), "{text}");
    assert!(
        text.contains("can be missing, unless you just ran git fetch origin"),
        "{text}"
    );
    // A fetch that fails does not count as one.
    fs::write(&stamp, (now - 7200).to_string()).unwrap();
    place.git("b", &["config", "remote.origin.url", "../gone.git"]);
    place.run("b", &["sync", "notes"]);
    let text = list();
    assert!(
        text.contains("fetched 2 hours ago. The last try failed"),
        "{text}"
    );
    assert!(text.contains(advice), "{text}");
}

#[test]
fn a_rewritten_history_of_the_notes_is_named_in_the_list() {
    let place = Place::new();
    let made = place.git(
        "a",
        &["commit-tree", "refs/undercar/notes^{tree}", "-m", "New"],
    );
    let to = format!("{}:refs/heads/undercar/notes", made.trim());
    place.git(
        "a",
        &["push", "--quiet", "--no-verify", "--force", "origin", &to],
    );
    place.run("b", &["sync", "notes"]);
    let text = place.good("b", &["task"]);
    assert!(text.contains("Ask a person which history"), "{text}");
    assert!(!text.contains("then undercar task again"), "{text}");
    let (_, text) = place.run("b", &["status"]);
    assert!(text.contains("someone overwrote the history"), "{text}");

    // The rules alone say nothing about who has a task, so everything goes on.
    let place = Place::new();
    let made = place.git(
        "a",
        &["commit-tree", "refs/undercar/rules^{tree}", "-m", "New"],
    );
    let to = format!("{}:refs/heads/undercar/rules", made.trim());
    let push = ["push", "--quiet", "--no-verify", "--force", "origin", &to];
    place.git("a", &push);
    fs::remove_file(place.at("b/.git/undercar-notes-fetched")).unwrap();
    place.run("b", &["sync", "notes"]);
    let text = place.good("b", &["task"]);
    assert!(text.contains("were fetched less than a minute"), "{text}");
    assert!(!text.contains("overwrote"), "{text}");
    let (good, text) = place.start("b");
    assert!(good, "{text}");
}

/// Such a branch stays refused, so the advice would never end.
#[test]
fn a_rewritten_branch_of_a_changed_rule_makes_the_list_no_older() {
    let place = Place::new();
    let push = |force: &str| {
        let made = place.git("a", &["commit-tree", "main^{tree}", "-m", force]);
        let to = format!("{}:refs/heads/undercar/change/x", made.trim());
        place.git(
            "a",
            &["push", "--quiet", "--no-verify", force, "origin", &to],
        );
    };
    push("--no-force");
    place.good("b", &["sync", "notes"]);
    push("--force");
    fs::remove_file(place.at("b/.git/undercar-notes-fetched")).unwrap();
    place.good("b", &["sync", "notes"]);
    let text = place.good("b", &["task"]);
    assert!(text.contains("were fetched less than a minute"), "{text}");
}

#[test]
fn the_list_does_not_send_an_agent_in_a_circle_when_an_edit_is_in_the_way() {
    let place = Place::new();
    let mine = place.read("b", TASK) + "\nMy own line.\n";
    place.write("b", TASK, &mine);
    assert!(place.start("a").0);
    let (_, text) = place.run("b", &["sync", "notes"]);
    assert!(text.contains("Run undercar save to join both"), "{text}");
    assert!(place.good("b", &["task"]).contains("shows older notes"));
    place.good("b", &["save", "Add a line"]);
    let text = place.good("b", &["task"]);
    assert!(text.contains("On the branch a, "), "{text}");
    assert!(!text.contains("shows older notes"), "{text}");
}

#[test]
fn the_list_says_when_the_folder_is_older_than_the_last_fetch() {
    let place = Place::new();
    place.git("b", &["worktree", "add", "--quiet", "-b", "c", "../c"]);
    place.good("c", &["sync", "notes"]);
    assert!(place.start("a").0);
    // The folders of a clone share what was fetched, and each shows it only after its own sync.
    place.good("b", &["sync", "notes"]);
    let text = place.good("c", &["task"]);
    assert!(
        text.contains("This folder shows older notes")
            && text.contains("run undercar sync notes, then undercar task again"),
        "{text}"
    );
    place.good("c", &["sync", "notes"]);
    let text = place.good("c", &["task"]);
    assert!(text.contains("On the branch a, "), "{text}");
    assert!(!text.contains("This folder shows older"), "{text}");
}

#[test]
fn the_list_says_when_the_branches_were_fetched() {
    let place = Place::new();
    assert!(place.start("a").0);
    let began = std::time::Instant::now();
    // The first call of a session fetches the notes, and the branches in the background.
    place.first("b", "Go on");
    let stamp = place.at("b/.git/undercar-branches-fetched");
    while !fs::read_to_string(&stamp).is_ok_and(|t| !t.is_empty()) {
        assert!(began.elapsed().as_secs() < 20, "nothing was noted");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let text = place.good("b", &["task"]);
    assert!(
        text.contains("The branches were fetched less than a minute ago"),
        "{text}"
    );
    // A fetch that fails leaves the time as it was.
    fs::write(&stamp, "1").unwrap();
    place.git("b", &["config", "remote.origin.url", "../gone.git"]);
    place.first("b", "Go on");
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert_eq!(fs::read_to_string(&stamp).unwrap(), "1");
}
