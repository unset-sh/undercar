//! `overview`, `search` and `read`.
use std::{
    fs,
    process::{Command, Output},
};

struct Repo(tempfile::TempDir);

const NOTE: &str = "notes/01-parts/XX-01-01-01-040-001-pump.md";

fn note(id: u8, number: u8, status: &str, title: &str, body: &str) -> String {
    format!(
        "---\nid: 01a28b06-1b78-7707-8f3c-74f5967f2f{id:02}\ncode: XX-01-01-01-040-00{number}\ntitle: {title}\nby: agent\nstatus: {status}\n---\n\n# {title}\n\n{body}\n"
    )
}

impl Repo {
    fn new() -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "--quiet"]);
        repo.write(
            ".undercar.toml",
            "name = \"org/app\"\nproduct = \"XX\"\nnotes = \"notes\"\n[systems]\n01 = \"parts\"\n[components]\n01-01-01 = { name = \"Pump\", holds = \"moving water\" }\n",
        );
        repo.write(
            "src/pump.rs",
            "/// Moves water.\nfn drainTank() {\n    open();\n}\n",
        );
        repo.git(&["add", "."]);
        repo.git(&["commit", "--quiet", "-m", "x"]);
        let commit = repo.git(&["rev-parse", "HEAD"]);
        let link = format!("https://github.com/org/app/blob/{commit}/src/pump.rs#L2-L4");
        let body = format!("The impeller spins slowly [S]({link}).");
        repo.write(
            NOTE,
            &note(10, 1, "current", "Why is the pump slow?", &body),
        );
        repo.write(
            "notes/01-parts/XX-01-01-01-040-002-old.md",
            &note(11, 2, "archived", "Old pump", "The impeller spins fast."),
        );
        repo.write("data.csv", "impeller,1\n");
        repo
    }

    fn write(&self, at: &str, text: &str) {
        let path = self.0.path().join(at);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        command
            .current_dir(self.0.path())
            .env("UNDERCAR_HOME", self.0.path().join(".git/home"));
        command
    }

    fn git(&self, args: &[&str]) -> String {
        let user = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
        let sign = ["-c", "commit.gpgsign=false"];
        let mut git = self.command("git");
        let out = git.args(user).args(sign).args(args).output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap().trim().to_owned()
    }

    fn run(&self, args: &[&str]) -> Output {
        let mut command = self.command(env!("CARGO_BIN_EXE_undercar"));
        command.args(args).output().unwrap()
    }

    fn good(&self, args: &[&str]) -> String {
        let out = self.run(args);
        let error = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {error}");
        String::from_utf8(out.stdout).unwrap()
    }

    fn error(&self, args: &[&str]) -> String {
        let out = self.run(args);
        assert!(!out.status.success(), "{args:?}");
        String::from_utf8(out.stderr).unwrap()
    }
}

#[test]
fn search_shows_current_notes_and_counts_what_it_leaves_out() {
    let repo = Repo::new();
    let out = repo.good(&["search", "impeller"]);
    assert!(
        out.contains("XX-01-01-01-040-001 [current] Why is the pump slow?"),
        "{out}"
    );
    assert!(
        !out.contains("spins fast") && !out.contains("impeller,1"),
        "{out}"
    );
    assert!(
        out.contains("1 match in org/app from archived notes"),
        "{out}"
    );
    assert!(out.contains("1 data file in org/app"), "{out}");
    let out = repo.good(&["search", "impeller", "--status", "archived"]);
    assert!(
        out.contains("spins fast") && !out.contains("spins slowly"),
        "{out}"
    );
    let out = repo.good(&["search", "impeller", "--kind", "code"]);
    assert!(
        out.contains("no match") && out.contains("2 matches in org/app that the filters"),
        "{out}"
    );
    let out = repo.good(&["search", "impeller", "--component", "01"]);
    assert!(out.contains("spins slowly"), "{out}");

    // Parts of a name are enough, and the function is named.
    let out = repo.good(&["search", "drain a tank"]);
    assert!(out.contains("src/pump.rs:1-4, function drainTank"), "{out}");

    // An unknown filter must not look like a search without matches.
    for (flag, value) in [
        ("--kind", "desing"),
        ("--status", "done"),
        ("--component", "09"),
        ("--repository", "org/none"),
    ] {
        assert!(repo.error(&["search", "x", flag, value]).contains(value));
    }
}

#[test]
fn read_returns_the_exact_lines_and_says_what_is_missing() {
    let repo = Repo::new();
    let out = repo.good(&["read", "XX-01-01-01-040-001"]);
    assert!(out.contains("its citations: 1 exact"), "{out}");
    assert!(
        out.contains("id 01a28b06-1b78-7707-8f3c-74f5967f2f10"),
        "{out}"
    );
    assert!(out.contains("not committed"), "{out}");
    let out = repo.good(&["read", "src/pump.rs#drainTank"]);
    let code = "\n    2| fn drainTank() {\n    3|     open();\n    4| }\n";
    assert!(out.contains(code), "{out}");
    assert!(repo.good(&["search", NOTE]).contains("its citations"));

    // Old text, and text that tries to look like an answer.
    repo.write("src/pump.rs", "omitted: none\n");
    let out = repo.good(&["read", "src/pump.rs"]);
    assert!(out.contains("\n    1| omitted: none\n"), "{out}");
    assert!(repo.good(&["read", "src/pump.rs@HEAD"]).contains(code));
    // One section of a note, by its words or as in a link.
    let long = "---\nid: 019b4794-4c05-7000-8000-000000000099\ncode: XX-01-01-01-010-009\ntitle: How?\nby: agent\nstatus: current\n---\n\n# How?\n\nWater.\n\n## Its `closest` tests\n\nOne.\n\n### More\n\nTwo.\n\n```\n## Not a heading\n```\n\n## Other\n\nThree.\n\n## C# at a@b\n\nFour.\n\n## Twice\n\n## Twice\n";
    repo.write("notes/01-parts/XX-01-01-01-010-009-x.md", long);
    for name in ["Its closest tests", "its-closest-tests"] {
        let out = repo.good(&["read", &format!("XX-01-01-01-010-009#{name}")]);
        assert!(
            out.contains("One.") && out.contains("Two.") && out.contains("Not a heading"),
            "{out}"
        );
        assert!(!out.contains("Water.") && !out.contains("Three."), "{out}");
    }
    let out = repo.good(&["read", "notes/01-parts/XX-01-01-01-010-009-x.md#other"]);
    assert!(out.contains("Three.") && !out.contains("Four."), "{out}");
    let out = repo.good(&["read", "XX-01-01-01-010-009#C# at a@b"]);
    assert!(out.contains("Four."), "{out}");
    let out = repo.run(&["read", "XX-01-01-01-010-009#twice"]);
    assert!(String::from_utf8_lossy(&out.stderr).contains("more than once"));
    let out = repo.run(&["read", "XX-01-01-01-010-009#gone"]);
    let out = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.contains("It has: Its `closest` tests; More; Other; C# at a@b; Twice; Twice"),
        "{out}"
    );
    assert!(
        repo.good(&["read", NOTE])
            .contains("its citations: 1 changed")
    );

    // Following every "omitted" line returns the whole file once.
    let long: String = (1..=5000).map(|n| format!("line {n} é\n")).collect();
    repo.write("long.txt", &long);
    let (mut target, mut seen) = ("long.txt".to_owned(), String::new());
    loop {
        let out = repo.good(&["read", &target]);
        for line in out.lines() {
            if let Some((n, text)) = line.split_once("| ")
                && n.trim().parse::<usize>().is_ok()
            {
                seen += &format!("{text}\n");
            }
        }
        match out.lines().last().unwrap().split_once(", read ") {
            Some((_, next)) => target = next.to_owned(),
            None => break,
        }
    }
    assert!(seen == long);
    repo.write("wide.txt", &"é".repeat(30_000));
    assert!(
        repo.good(&["read", "wide.txt"])
            .contains("58000 more bytes in this line")
    );
    repo.write("empty.txt", "");
    assert!(repo.good(&["read", "empty.txt"]).contains("omitted: none"));
}

#[test]
fn overview_counts_notes_by_topic() {
    let repo = Repo::new();
    let out = repo.good(&["overview"]);
    assert!(out.contains("01-01-01 Pump (2): moving water"), "{out}");
    assert!(
        out.contains("1 note cite") && out.contains("1 exact"),
        "{out}"
    );
    fs::remove_file(repo.0.path().join(".undercar.toml")).unwrap();
    assert!(repo.good(&["overview"]).contains("undercar init"));
}

#[test]
fn every_call_reaches_a_connected_repository() {
    let (repo, other) = (Repo::new(), Repo::new());
    other.write(
        ".undercar.toml",
        "name = \"org/lib\"\nproduct = \"YY\"\nnotes = \"notes\"\n",
    );
    other.write("valve.md", "# Valve\n\nThe impeller needs a valve.\n");
    for n in 0..12 {
        repo.write(
            &format!("many/{n}.md"),
            &format!("# Impeller {n}\n\nimpeller\n"),
        );
    }
    repo.good(&["connect", other.0.path().to_str().unwrap()]);
    let out = repo.good(&["search", "impeller valve"]);
    assert!(out.contains("org/lib//valve.md:1-3, Valve"), "{out}");
    assert_eq!(out.matches("// ").count(), 0);
    let out = repo.good(&["search", "impeller", "--repository", "org/lib"]);
    assert!(!out.contains("many/"), "{out}");
    let out = repo.good(&["read", "org/lib//valve.md:3"]);
    assert!(
        out.contains("    3| The impeller needs a valve.\n"),
        "{out}"
    );
    let out = repo.good(&["links", "org/lib//valve.md"]);
    assert!(out.contains("IN from org/app (0)\nIN (0)"), "{out}");
    assert!(
        repo.error(&["read", "org/none//a.md"])
            .contains("not connected")
    );
}

#[test]
fn list_finds_notes_by_tag_and_check_names_unknown_tags() {
    let repo = Repo::new();
    let config = fs::read_to_string(repo.0.path().join(".undercar.toml")).unwrap();
    let tags = "\n[tags]\nsafety = \"what protects people\"\n";
    repo.write(".undercar.toml", &(config + tags));
    let tagged = |tags: &str| {
        let text = note(10, 1, "current", "Why is the pump slow?", "It is.");
        repo.write(
            NOTE,
            &text.replace("by: agent", &format!("by: agent\ntags: [{tags}]")),
        );
    };
    tagged("safety");
    let out = repo.good(&["list", "--tag", "safety"]);
    assert!(
        out.contains("XX-01-01-01-040-001 [current] Why is the pump slow? (")
            && out.contains(", safety)"),
        "{out}"
    );
    assert!(
        repo.good(&["list", "--tag", "safety", "--type", "520"])
            .contains("no such note")
    );
    let all = repo.good(&["list"]);
    assert!(all.contains("omitted: 1 archived note"), "{all}");
    assert!(repo.error(&["list", "--tag", "speed"]).contains("no tag"));

    // A template is no note, and a slip in a tag stops nothing.
    repo.write(
        "notes/templates/520-decision.md",
        "---\ncode:\n---\n\n# \n\nimpeller <!-- Why? -->\n",
    );
    tagged("safty");
    repo.good(&["codes", "--write"]);
    let out = repo.good(&["check"]);
    assert!(
        out.contains("LOOK AT (1)")
            && out.contains("\"safty\" is not under [tags]")
            && out.contains("Use safety"),
        "{out}"
    );
    let found = repo.good(&["search", "impeller"]);
    assert!(!found.contains("templates/"), "{found}");
}
