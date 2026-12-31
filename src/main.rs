use clap::{ArgAction, Command, arg};
use std::io::IsTerminal;
use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};
use undercar::{
    Result, branch,
    checkout::{Checkout, New},
    codes, collect, computer, connect, environment, eprint, eprintln, find,
    finish::Verdict,
    graph, guides, hook, hooks, import, install, interview, log, marks, new_repository, page,
    print, println, report, review, setup, skills,
    snapshot::{self, Snapshot},
    sync, tasks, tools, usage, work,
};

/// How long a person or agent waits for a server.
const WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// How long the tests in a summary may run. They may have to be built first.
const SUMMARY: Duration = Duration::from_secs(15 * 60);
const REVIEW: &str = "Review it with git diff. Nothing is committed";

/// Whether the person at the terminal agrees to what was just shown.
fn agreed(question: &str) -> Result<bool> {
    // Without a terminal for the text, a person would be asked about something they cannot see.
    let person = match std::io::stdout().is_terminal() {
        true => import::Person::new().ok(),
        false => None,
    };
    let Some(mut person) = person else {
        println!("\nNothing has changed. No person can answer here, so add --yes to do this");
        return Ok(false);
    };
    let agrees = person.agrees(&format!("\n{question}"))?;
    if !agrees {
        println!("Nothing has changed");
    }
    Ok(agrees)
}

/// Finds out why each note changed: from the words of the call, from the change itself, or from
/// the person at the terminal. `None` if nothing shall be saved.
fn reasons(
    notes: &branch::Notes,
    config: &codes::Config,
    words: &[String],
) -> Result<Option<Vec<branch::Edit>>> {
    if words.iter().any(|w| w.trim().is_empty()) {
        return Err("say why the notes changed".into());
    }
    let mut edits = notes.edits()?;
    if edits.is_empty() {
        return Ok(Some(edits));
    }
    if !words.is_empty() {
        branch::assign(&mut edits, words, &config.notes)?;
        return Ok(Some(edits));
    }
    let person = match std::io::stdout().is_terminal() {
        true => import::Person::new().ok(),
        false => None,
    };
    let Some(mut person) = person else {
        // A change that explains itself can still be part of somebody else's draft.
        for edit in edits.iter_mut().filter(|e| e.draft) {
            edit.why = None;
        }
        let open = |e: &&branch::Edit| e.why.is_none() && !e.draft;
        let open: Vec<_> = edits.iter().filter(open).map(branch::Edit::label).collect();
        let Some(first) = open.first() else {
            return Ok(Some(edits));
        };
        let mine: Vec<_> = edits.into_iter().filter(|e| !e.draft).collect();
        println!(
            "Nothing was saved yet. Say why these changed:\n\n{}",
            branch::table(&mine, false)
        );
        println!("One reason for all:  undercar save \"WHY\"");
        if mine.len() > 1 {
            println!(
                "Different reasons:   undercar save {first} \"WHY\" CODE CODE \"WHY\" \"WHY for the rest\""
            );
        }
        return Ok(None);
    };

    let rules = edits.iter().filter(|e| e.rule).count();
    let free = edits.len() - rules;
    let mut places = Vec::new();
    if free > 0 {
        places.push(match notes.send {
            true => format!("{free} for everyone who can read {}", config.name),
            false => format!("{free} for this machine only"),
        });
    }
    if rules > 0 {
        places.push(format!("{rules} for a person's yes first"));
    }
    person.show(&format!(
        "{}\n\n{}",
        places.join(", "),
        branch::table(&edits, true)
    ))?;
    let mut open: Vec<_> = (0..edits.len())
        .filter(|i| edits[*i].why.is_none())
        .collect();
    if open.is_empty() {
        let yes = person.agrees("Save these?")?;
        return Ok(yes.then_some(edits));
    }
    person.show(
        "Why? One sentence for all, or for some: 1 3: reason. Enter alone leaves them unsaved",
    )?;
    let mut answered = false;
    while !open.is_empty() {
        let line = person.asks("> ")?;
        if line.trim().is_empty() {
            break;
        }
        match branch::answer(&line, edits.len()) {
            Err(e) => person.show(&e)?,
            Ok((which, why)) => {
                // Without numbers it is for those that still need one.
                let some = which.len() < edits.len() || line.trim() != why;
                for i in which.into_iter().filter(|i| some || open.contains(i)) {
                    edits[i].why = Some(why.clone());
                }
                answered = true;
                open.retain(|i| edits[*i].why.is_none());
                let left: Vec<_> = open.iter().map(|i| (i + 1).to_string()).collect();
                if !left.is_empty() {
                    person.show(&format!("And {}?", left.join(", ")))?;
                }
            }
        }
    }
    if !answered {
        println!("Nothing was saved");
    }
    Ok(answered.then_some(edits))
}

/// Asks a person what is not decided yet, prints the list for an agent, or keeps an answer.
fn interview(args: &clap::ArgMatches) -> Result<bool> {
    let files = Snapshot::worktree()?;
    if files.config.is_none() {
        return Err("Undercar is not set up here. Run undercar init".into());
    }
    let text = |key: &str| args.get_one::<String>(key).map(String::as_str);
    let me = || {
        let name = std::env::var("GIT_AUTHOR_NAME")
            .or_else(|_| undercar::git(&["config", "user.name"]))
            .map_err(|_| "Git does not know your name. Add --by NAME")?;
        Ok::<_, Box<dyn std::error::Error>>(name.trim().to_owned())
    };
    if let Some(code) = text("TARGET") {
        let said = text("ANSWER");
        if said.is_none() && !args.get_flag("later") {
            return Err(format!(
                "add the answer or --later. undercar read {code} shows the question"
            )
            .into());
        }
        let by = match text("by") {
            Some(by) => by.to_owned(),
            None if log::session().is_some() || import::agent() => {
                return Err("say who answered with --by NAME. Only a person can".into());
            }
            None => me()?,
        };
        println!(
            "written down in {}",
            interview::keep(&files, code, said, &by)?
        );
        return Ok(true);
    }
    let all = args.get_flag("all");
    let person = match std::io::stdout().is_terminal() && !all {
        true => import::Person::new().ok(),
        false => None,
    };
    match person {
        Some(mut person) => print!("{}", interview::ask(&mut person, &me()?)?),
        None => print!("{}", interview::list(&files, all)),
    }
    Ok(true)
}

/// Asks a person about each changed rule that waits.
fn approve() -> Result<bool> {
    let root = snapshot::root(Path::new("."))?;
    let raw = std::fs::read_to_string(root.join(".undercar.toml"))
        .map_err(|_| "Undercar is not set up here. Run undercar init")?;
    let config = codes::Config::parse(&raw)?;
    let notes = branch::Notes::new(&root, &config)?;
    let waiting = notes.waiting(WAIT)?;
    if waiting.is_empty() {
        println!("no changed rule waits for a yes. undercar save shares one that you just edited");
        return Ok(true);
    }
    let mut person = import::Person::new()?;
    for change in &waiting {
        person.show(&change.text)?;
        match person.agrees("Shall this count from now on?")? {
            true => print!("{}", notes.accept(change)?),
            false => println!("left as it is"),
        }
    }
    Ok(true)
}

/// Says which programs are missing, and at a terminal asks to install them.
/// `--yes` does not cover this, because it agreed to changes in the repository only.
fn offer(yes: bool) -> Result<()> {
    let Some(missing) = install::missing()? else {
        return Ok(());
    };
    println!("\nmissing on this machine, for agents to use:\n{missing}");
    if !yes
        && std::io::stdout().is_terminal()
        && let Ok(mut person) = import::Person::new()
        && person.agrees("Install these from GitHub?")?
    {
        print!("{}", install::install()?);
        return Ok(());
    }
    println!("undercar install tools gets them");
    Ok(())
}

fn checkout_command() -> Command {
    Command::new("undercar")
        .about("Notes about a repository, and what they have to do with its code")
        .version(env!("CARGO_PKG_VERSION"))
        .subcommand_required(true)
        .arg_required_else_help(true)
        .subcommand(
            Command::new("new")
                .about("Create a note from the template of its type, and print its code and path")
                .arg(arg!(<COMPONENT> "Component from CODES.md, such as 01-02-01"))
                .arg(arg!(<TYPE> "Type number or name, such as 040 or design"))
                .arg(arg!(<TITLE> "The question or claim the note answers"))
                .arg(arg!(--name <WORDS> "Two to four words for the file name, such as hook-stays-quiet"))
                .arg(
                    arg!(--file <PLACE> "Where it applies: a path, a folder, a pattern or PATH#function")
                        .action(ArgAction::Append),
                )
                .arg(arg!(--"based-on" <CODE> "An earlier note that it rests on").action(ArgAction::Append))
                .arg(arg!(--by <NAME> "Who decided or asked for it, if not whoever runs this").action(ArgAction::Append))
                .arg(arg!(--branch "A task that says why the branch you are on exists, for whoever goes on with it"))
                .arg(
                    arg!(--"done-when" <LINE> "What has to be true at the end of a task, such as: test `NAME` in `PATH`")
                        .action(ArgAction::Append),
                )
                .arg(arg!(--issue <LINK> "The issue that has more about a task")),
        )
        .subcommand(
            Command::new("task")
                .about("Show the open tasks: which can start, who has the others and what they wait for")
                .subcommand(
                    Command::new("start")
                        .about("Say that you work on a task, on the branch you are on. Others see it at once")
                        .arg(arg!(<CODE> "The task's code"))
                        .arg(arg!(--by <NAME> "The person who said that a suggested task may start"))
                        .arg(arg!(--"take-over" "Take it from another branch, once a person said that it was given up")),
                )
                .subcommand(
                    Command::new("done")
                        .about("Put a task away as done, if all under \"Done when\" holds. Runs the tests that it names")
                        .arg(arg!(<CODE> "The task's code"))
                        .arg(arg!(--proof <WORDS> "What shows it, for a task without such a list or a test that Undercar can't run. Each line still needs its tick")),
                ),
        )
        .subcommand(
            Command::new("move")
                .about("Give a note a new code and update every mention of the old one")
                .arg(arg!(<CODE> "Current code"))
                .arg(arg!(<COMPONENT> "New component"))
                .arg(arg!([TYPE] "New type, if it changes")),
        )
        .subcommand(
            Command::new("archive")
                .about("Put a note away in archive/, so that search leaves it out")
                .arg(arg!(<CODE> "The note's code"))
                .arg(arg!(--reason <TEXT> "Why it no longer applies"))
                .arg(arg!(--"replaced-by" <CODE> "The note that took over all of it")),
        )
        .subcommand(
            Command::new("restore")
                .about("Give an archived note its earlier status back")
                .arg(arg!(<CODE> "The note's code")),
        )
        .subcommand(
            Command::new("init")
                .about("Add Undercar to this repository, after showing the changes and asking")
                .arg(arg!(--yes "Do not ask"))
                .arg(arg!(--product <LETTERS> "Two capital letters that start every code"))
                .arg(arg!(--folder <NAME> "Folder for the notes").default_value("undercar"))
                .arg(
                    arg!(--client <NAME> "Only set up this client")
                        .action(ArgAction::Append)
                        .value_parser(["claude", "codex"])
                        .default_values(["claude", "codex"]),
                ),
        )
        .subcommand(
            Command::new("remove")
                .about("Take Undercar out of this repository, after showing the changes and asking")
                .arg(arg!(--yes "Do not ask"))
                .arg(arg!(--notes "Delete the notes too")),
        )
        .subcommand(
            Command::new("codes")
                .about("Print the list of components and types")
                .arg(arg!(--write "Write CODES.md instead")),
        )
        .subcommand(
            Command::new("links")
                .about("Show what cites a file, lines, function or note, what it cites, and when it changed")
                .arg(arg!([TARGET] "PATH, PATH:START-END, PATH#function, a note's code or CODE#heading"))
                .arg(arg!(--to <TARGET> "Show how it reaches this place instead").id("to"))
                .arg(arg!(--dot "Print a graph in DOT, with calls. Without a target, of the whole repository"))
                .arg(arg!(--depth <N> "Steps from the target in the graph").default_value("1").value_parser(clap::value_parser!(usize)))
                .arg(arg!(--tag <TAG> ... "Only links with this kind, source or state, such as calls, note or outdated"))
                .arg(arg!(--at <COMMIT> "Read that commit instead of the checkout")),
        )
        .subcommand(
            Command::new("check")
                .about("Find broken names and links, and citations whose text has changed")
                .arg(arg!(--since <COMMIT> "Report only what is new since that commit"))
                .arg(arg!(--at <COMMIT> "Read that commit instead of the checkout"))
                .arg(
                    arg!(--before <FOLDER> "Compare the reports of your tools with those in this folder, from before the change: a second checkout, or files from CI. With --since or --summary")
                        .conflicts_with_all(["at", "review"])
                        .value_parser(clap::value_parser!(PathBuf)),
                )
                .arg(
                    arg!(--summary "Print how the pull request should begin. Runs the tests that name a touched rule, and new or changed tests on the old and the new code. Compares with the main branch, or with --since. Ends with 3 if a test of a rule could not run")
                        .conflicts_with("at"),
                )
                .arg(
                    arg!(--reviewed <COMMIT> "With --summary: the commit that a second agent reviewed, to name what changed after it")
                        .requires("summary"),
                )
                .arg(
                    arg!(--review "Print what a helper with a fresh view needs to review this change. Compares like --summary")
                        .conflicts_with_all(["at", "summary"]),
                ),
        )
        .subcommand(
            Command::new("overview").about("Show the topics with notes and how many are out of date"),
        )
        .subcommand(
            Command::new("search")
                .about("Find notes, documents and code about a question")
                .arg(arg!(<QUESTION> "A question or words to look for"))
                .arg(arg!(--at <COMMIT> "Search the files of a commit instead"))
                .arg(arg!(--component <CODE> "Only notes of this component, such as 02-03-01 or 02"))
                .arg(arg!(--kind <KIND> "Only code, document, or a note type such as design"))
                .arg(arg!(--status <STATUS> "Only notes with this status"))
                .arg(arg!(--tag <TAG> "Only notes with this tag from .undercar.toml"))
                .arg(arg!(--repository <NAME> "Only this repository, as OWNER/NAME")),
        )
        .subcommand(
            Command::new("list")
                .about("List the notes, all or only some of them")
                .arg(arg!(--tag <TAG> "Only notes with this tag from .undercar.toml"))
                .arg(arg!(--type <TYPE> "Only this type, such as 220 or invariant").id("kind"))
                .arg(arg!(--status <STATUS> "Only notes with this status"))
                .arg(arg!(--component <CODE> "Only notes of this component, such as 02-03-01 or 02"))
                .arg(arg!(--at <COMMIT> "Read that commit instead of the checkout")),
        )
        .subcommand(
            Command::new("read")
                .about("Print a note, file, function or lines, and whether its citations hold")
                .arg(arg!(<TARGET> "PATH, PATH:START-END, PATH#function, a note's code, CODE#heading, or one of them with @COMMIT"))
                .arg(arg!(--history "List the earlier versions of a note instead, with the reason of each change")),
        )
        .subcommand(
            Command::new("guide")
                .about("List the guides for kinds of task, or print one with all that is added to it here")
                .arg(arg!([TARGET] "The name of a guide, such as git")),
        )
        .subcommand(
            Command::new("interview")
                .about("List what nobody has decided yet, or ask a person at a terminal. With a code, write down what they said")
                .arg(arg!([TARGET] "The code of a question"))
                .arg(arg!([ANSWER] "What the person answered").requires("TARGET").conflicts_with_all(["later", "all"]))
                .arg(arg!(--later "The person said not now").requires("TARGET"))
                .arg(arg!(--by <NAME> "Who answered. An agent has to say it").requires("TARGET"))
                .arg(arg!(--all "Print the whole list, not only the first of each part").conflicts_with_all(["TARGET", "later"])),
        )
        .subcommand(
            Command::new("skill")
                .about("List the kinds of task, the skills for one of them, or print one skill with what is true right now")
                .arg(arg!([TARGET] "A kind of task, such as bug, or the name of a skill"))
                .arg(arg!([PATH] ... "The files that the work is about. Otherwise those that you changed"))
                .arg(arg!(--all "Every skill, also the general ones, or every skill for a kind")),
        )
        .subcommand(
            Command::new("hook")
                .about("Answer a hook of an agent's client. Reads its JSON from stdin")
                .arg(arg!([REPOSITORY] "The checkout to use when the client works in a folder without Undercar")),
        )
        .subcommand(
            Command::new("computer")
                .about("Show what this computer can still take: load, processor, memory, disk and the busiest programs")
                .arg(
                    arg!(--wait [MINUTES] "Wait until there is room for a large run, but no longer than this, as in: undercar computer --wait; COMMAND")
                        .default_missing_value("10")
                        .value_parser(clap::value_parser!(u64).range(1..=120)),
                ),
        )
        .subcommand(
            Command::new("environment")
                .about("Show the machines and services that you wrote down for agents, such as a homelab or a cloud, and how to reach one. The list is private and stays on this computer")
                .arg(arg!([NAME] "One of them, such as homelab or homelab/media-vm"))
                .arg(arg!(--new "Make the file, a template with instructions").conflicts_with("NAME")),
        )
        .subcommand(
            Command::new("github")
                .about("Print the commands that set up a new GitHub repository as you wrote down once: settings, branches, rules and what agents do there. Runs none of them")
                .arg(arg!([REPOSITORY] "The new one, as OWNER/NAME"))
                .arg(arg!(--kind <NAME> "Which kind of repository, if the file tells several apart"))
                .arg(arg!(--new "Make the file for it, a template with instructions").conflicts_with_all(["REPOSITORY", "kind"])),
        )
        .subcommand(
            Command::new("collect")
                .about("Read how projects are set up now, to reuse it: the rules in their files, and settings, labels and branch rules on GitHub. Changes nothing")
                .arg(arg!([PROJECT] ... "Folders or github.com/OWNER/NAME. Without one, this folder")),
        )
        .subcommand(
            Command::new("work")
                .about("Show how you want agents to work here: what they may do alone, when work is finished and what the computer can take. The file is private and stays on this computer")
                .arg(arg!(--new "Make the file, a template with instructions")),
        )
        .subcommand(
            Command::new("log")
                .about("Show how agents used Undercar here, and what that says about the notes")
                .arg(arg!(--csv "Print every event instead, as CSV"))
                .arg(arg!(--all "With --csv, every repository").requires("csv"))
                .arg(
                    arg!(--last <N> "Only the N sessions that started last, such as those since a change. A session that is still running counts too")
                        .value_parser(clap::value_parser!(u32).range(1..)),
                ),
        )
        .subcommand(
            Command::new("watch").about("Show what agents do in this repository as it happens"),
        )
        .subcommand(
            Command::new("connect")
                .about("Let agents in this repository read another one")
                .arg(arg!(<REPOSITORY> "A folder, github.com/OWNER/NAME to fetch a copy, or github for the issues and pull requests of this repository")),
        )
        .subcommand(
            Command::new("disconnect")
                .about("Stop agents in this repository from reading another one")
                .arg(arg!(<NAME> "OWNER/NAME, as undercar status lists it, or github")),
        )
        .subcommand(
            Command::new("status")
                .about("Show whether Undercar works here, and which repositories are connected"),
        )
        .subcommand(
            Command::new("upgrade")
                .about("Bring the setup up to this version, after showing the changes and asking")
                .arg(arg!(--yes "Do not ask")),
        )
        .subcommand(
            Command::new("tools")
                .about("List checks and code search that fit here, or set some up for agents")
                .arg(arg!([TOOL] ... "Set these up, such as checks ast-grep"))
                .arg(arg!(--yes "Do not ask"))
                .arg(arg!(--remove "Take them out instead")),
        )
        .subcommand(
            Command::new("hooks")
                .about("List what runs by itself, or turn some of it on")
                .arg(arg!([HOOK] ... "Turn these on, such as pre_commit pull_request"))
                .arg(arg!(--yes "Do not ask"))
                .arg(arg!(--remove "Turn them off instead")),
        )
        .subcommand(
            Command::new("install")
                .about("Install the programs for agents that are missing here, after listing them and asking")
                .arg(arg!([WHAT] "What to install").value_parser(["tools"]))
                .arg(arg!(--yes "Do not ask"))
                .arg(arg!(--remove "Take out what this command installed")),
        )
        .subcommand(
            Command::new("import")
                .about("Show the hooks or tools of another repository, and add those you agree to")
                .arg(arg!(<WHAT> "What to take over").value_parser(["hooks", "tools", "all"]))
                .arg(arg!(<REPOSITORY> "A folder, a connected OWNER/NAME, or github.com/OWNER/NAME")),
        )
        .subcommand(
            Command::new("sync")
                .about("Fetch the notes, connected repositories and GitHub texts, and share saved notes and logs. [sync] in .undercar.toml and git config undercar.sync.PART can do less. Leaves your branches and files alone")
                .arg(arg!([PART] ... "Only these. Otherwise all that are on").value_parser(sync::PARTS))
                .arg(arg!(--fetch "Send nothing"))
                .arg(arg!(--"dry-run" "Only list what would be sent and fetched, and where"))
                .arg(arg!(--yes "Agree to share logs, for a script that nobody can answer").conflicts_with_all(["fetch", "dry-run"]))
                // Scripts of older branches call it. It always agreed.
                .arg(arg!(--log "sync logs --yes").hide(true).conflicts_with_all(["PART", "fetch", "dry-run"])),
        )
        .subcommand(
            Command::new("save")
                .about("Share changed notes, and put changed rules on a branch for a pull request. Alone it shows what changed, and asks a person why")
                .arg(arg!([WHY] ... "Why they changed, in one sentence. For different reasons, name notes before each: CODE CODE \"WHY\" CODE \"WHY\" \"WHY for the rest\""))
                .arg(arg!(--wait "Keep the new texts safe, and show them to others once the code of this branch is merged"))
                .arg(arg!(--merged <BRANCH> "Share the texts that wait for this branch, because its code is merged").conflicts_with_all(["WHY", "wait"]))
                .arg(arg!(--drop <WHAT> "Take out a text that waits and that nobody needs any more, by its file, note or branch").conflicts_with_all(["WHY", "wait", "merged"])),
        )
        .subcommand(
            Command::new("mark")
                .about("Tell the next agents that a note, guide or skill is wrong, useless or right, or take back your own mark. The reason is shared at once, like a note")
                .arg(arg!(<TARGET> "A note's code, the name of a guide or skill, or a path"))
                .arg(arg!(<VERDICT> "What it was, or withdraw to take back what you said")
                    .value_parser(["wrong", "useless", "right", marks::WITHDRAW]))
                .arg(arg!([WHY] "What is wrong, why it did not help, or how you checked it. Only withdraw needs none")
                    .required_if_eq_any(marks::Verdict::NAMES.map(|v| ("VERDICT", v))))
                .arg(arg!(--file <PATH> "Where it was useless, if not at the file that brought it up")),
        )
        .subcommand(
            Command::new("approve")
                .about("Shows each changed rule that waits, and asks you. Only a person can answer. On GitHub, merge its pull request instead"),
        )
        .subcommand(
            Command::new("branch")
                .about("Give the notes branches of their own, with their history. Only on this machine")
                .arg(arg!(--name <PREFIX> "What their names start with").default_value("undercar")),
        )
        .subcommand(
            Command::new("repin")
                .about("Update citations in notes whose text has only moved")
                .arg(arg!([PATH] ... "Only these files, even if they record results")),
        )
}

/// What the words after `undercar sync` ask for.
fn asks(words: &clap::ArgMatches) -> sync::Call {
    let log = words.get_flag("log");
    let parts = words.get_many::<String>("PART").unwrap_or_default();
    sync::Call {
        parts: match log {
            true => vec!["logs".into()],
            false => parts.cloned().collect(),
        },
        fetch: words.get_flag("fetch"),
        dry: words.get_flag("dry-run"),
        yes: log || words.get_flag("yes"),
    }
}

/// Runs a command, and writes down which one an agent used.
fn logged(args: &clap::ArgMatches) -> Result<Verdict> {
    let start = Instant::now();
    let (name, words) = args.subcommand().unwrap();
    let done = run(args);
    // The hook writes its own lines, and reading the log is not using Undercar.
    let own = name == "sync" && asks(words).parts == ["logs"];
    if !own
        && !matches!(
            name,
            "hook" | "log" | "watch" | "computer" | "environment" | "github" | "collect" | "work"
        )
    {
        let target = words.try_get_one::<String>("TARGET").ok().flatten();
        let target = target.map_or("", String::as_str);
        let why = done.as_ref().err().map(ToString::to_string);
        // An address can hold a password.
        let why = why.map(|w| match name {
            "connect" | "disconnect" | "import" | "sync" | "search" => String::new(),
            _ => w,
        });
        let result = match (&done, &why) {
            (Ok(Verdict::Good), _) => Ok("ok"),
            (Ok(Verdict::Open), _) => Ok("incomplete"),
            (Ok(Verdict::Bad), _) => Ok("problems"),
            (_, why) => Err(why.as_deref().unwrap_or_default()),
        };
        log::call(name, target, start, result);
    }
    done
}

fn run(args: &clap::ArgMatches) -> Result<Verdict> {
    if let Some(("check", args)) = args.subcommand()
        && args.get_flag("summary")
    {
        let since = args.get_one::<String>("since").map(String::as_str);
        let reviewed = args.get_one::<String>("reviewed").map(String::as_str);
        let before = args.get_one::<PathBuf>("before").map(PathBuf::as_path);
        let (text, verdict) =
            page::summary(&Snapshot::worktree()?, since, reviewed, before, SUMMARY)?;
        print!("{text}");
        return Ok(verdict);
    }
    command(args).map(|good| if good { Verdict::Good } else { Verdict::Bad })
}

/// Returns whether all was well. A check that found problems worked, but was not.
fn command(args: &clap::ArgMatches) -> Result<bool> {
    let (name, args) = args.subcommand().unwrap();
    if name == "watch" {
        usage::watch(&snapshot::here(Path::new("."))?)?;
        return Ok(true);
    }
    if name == "computer" {
        let Some(minutes) = args.get_one::<u64>("wait") else {
            print!("{}", computer::look(Path::new("."))?);
            return Ok(true);
        };
        let start = Instant::now();
        let free = computer::wait(Duration::from_secs(minutes * 60))?;
        let waited = start.elapsed().as_secs();
        // Not among the output of the command that follows. It runs in any case.
        match free {
            Some(true) => eprintln!("undercar: room for a large run after {waited} seconds"),
            None => eprintln!("undercar: cannot tell how busy this computer is, going on"),
            Some(false) => {
                eprintln!("undercar: still busy after {waited} seconds, going on anyway")
            }
        }
        return Ok(true);
    }
    if name == "environment" {
        let text = match args.get_flag("new") {
            true => environment::new()?,
            false => environment::look(args.get_one::<String>("NAME").map(String::as_str))?,
        };
        print!("{text}");
        return Ok(true);
    }
    if name == "github" {
        let text = match args.get_flag("new") {
            true => new_repository::new()?,
            false => {
                let word = |key: &str| args.get_one::<String>(key).map(String::as_str);
                new_repository::plan(word("REPOSITORY"), word("kind"))?
            }
        };
        print!("{text}");
        return Ok(true);
    }
    if name == "collect" {
        let all: Vec<_> = args
            .get_many::<String>("PROJECT")
            .into_iter()
            .flatten()
            .collect();
        let all: Vec<_> = all.into_iter().map(String::as_str).collect();
        let all = if all.is_empty() { vec!["."] } else { all };
        let (text, good) = collect::collect(&all)?;
        print!("{text}");
        return Ok(good);
    }
    if name == "work" {
        let text = match args.get_flag("new") {
            true => work::new()?,
            false => work::look(Path::new("."))?,
        };
        print!("{text}");
        return Ok(true);
    }
    if name == "log" {
        let here = snapshot::here(Path::new("."))?;
        let all = args.get_flag("all");
        let last = args.get_one::<u32>("last").map(|n| *n as usize);
        let logs = usage::read(&here.root, (!all).then_some(&here.name), last)?;
        match args.get_flag("csv") {
            true => {
                print!("{}", log::write(&logs.rows, true)?);
                // Beside the table, so that a program can still read it.
                eprint!("{}", logs.lacks());
            }
            false => print!("{}", usage::report(&Snapshot::worktree()?, &logs)),
        }
        return Ok(true);
    }
    if name == "hook" {
        let raw = std::io::read_to_string(std::io::stdin())?;
        let fallback = args.get_one::<String>("REPOSITORY").map(Path::new);
        if let Some(text) = hook::answer(&raw, fallback)? {
            println!("{text}");
        }
        return Ok(true);
    }
    if matches!(
        name,
        "overview" | "guide" | "skill" | "list" | "search" | "read" | "links" | "check" | "repin"
    ) {
        return inspect(name, args);
    }
    if name == "interview" {
        return interview(args);
    }
    if name == "branch" {
        let prefix = args.get_one::<String>("name").unwrap();
        print!("{}", branch::start(&Snapshot::worktree()?, prefix)?);
        return Ok(true);
    }
    if name == "approve" {
        return approve();
    }
    if name == "sync" {
        return asks(args).run(WAIT);
    }
    if name == "mark" {
        let word = |key: &str| args.get_one::<String>(key).map(String::as_str);
        let need = |key: &str| word(key).unwrap_or_default();
        let files = Snapshot::worktree()?;
        if need("VERDICT") == marks::WITHDRAW {
            if word("file").is_some() {
                return Err(
                    "withdraw takes back the whole mark, for every file. Leave out --file".into(),
                );
            }
            let (text, good) = marks::withdraw(&files, need("TARGET"), word("WHY"), WAIT)?;
            print!("{text}");
            return Ok(good);
        }
        let says = marks::Verdict::parse(need("VERDICT")).ok_or("expected a verdict")?;
        let (text, good) = marks::mark(
            &files,
            need("TARGET"),
            says,
            need("WHY"),
            word("file"),
            WAIT,
        )?;
        print!("{text}");
        return Ok(good);
    }
    if name == "save" {
        let root = snapshot::root(Path::new("."))?;
        let raw = std::fs::read_to_string(root.join(".undercar.toml"))
            .map_err(|_| "Undercar is not set up here. Run undercar init")?;
        let config = codes::Config::parse(&raw)?;
        let notes = branch::Notes::new(&root, &config)?;
        if let Some(branch) = args.get_one::<String>("merged") {
            let done = notes.merged_now(branch, WAIT)?;
            print!("{}", done.text);
            return Ok(done.good);
        }
        if let Some(what) = args.get_one::<String>("drop") {
            let done = notes.drop_later(what, WAIT)?;
            print!("{}", done.text);
            return Ok(done.good);
        }
        let words = args.get_many::<String>("WHY").unwrap_or_default();
        let words: Vec<_> = words.cloned().collect();
        let Some(edits) = reasons(&notes, &config, &words)? else {
            return Ok(false);
        };
        let done = match args.get_flag("wait") {
            true => notes.wait(edits, WAIT)?,
            false => notes.save(&edits, WAIT)?,
        };
        print!("{}", done.text);
        log::saved(&root, &done);
        return Ok(done.good);
    }
    if matches!(name, "connect" | "disconnect") {
        let here = Snapshot::worktree()?;
        let word = |key: &str| args.get_one::<String>(key).unwrap().as_str();
        let text = match name {
            "connect" => connect::connect(&here, word("REPOSITORY"))?,
            _ => connect::disconnect(&here, word("NAME"))?,
        };
        print!("{text}");
        return Ok(true);
    }
    if name == "install" {
        if !args.contains_id("WHAT") {
            return Err("say what to install: undercar install tools".into());
        }
        let (out, yes) = (args.get_flag("remove"), args.get_flag("yes"));
        let (nothing, question) = match out {
            true => (!install::any()?, "Remove these?"),
            false => (install::missing()?.is_none(), "Install these from GitHub?"),
        };
        if nothing || !yes {
            match out {
                true => print!("{}", install::installed()?),
                false => print!("{}", install::list()?),
            }
        }
        if !nothing && (yes || agreed(question)?) {
            match out {
                true => print!("{}", install::remove()?),
                false => print!("{}", install::install()?),
            }
        }
        return Ok(true);
    }
    if name == "import" {
        let word = |key: &str| args.get_one::<String>(key).unwrap();
        let here = Snapshot::worktree()?;
        print!("{}", import::run(&here, word("WHAT"), word("REPOSITORY"))?);
        return Ok(true);
    }
    if name == "status" {
        print!("{}", setup::status(&snapshot::root(Path::new("."))?));
        // A broken config stops this part, and the first part has said why.
        match Snapshot::worktree().and_then(|mut here| connect::list(&mut here)) {
            Ok(text) => print!("\n{text}"),
            Err(e) => println!("\nconnected repositories cannot be listed: {e}"),
        }
        return Ok(true);
    }
    if matches!(name, "init" | "remove" | "upgrade" | "tools" | "hooks") {
        let files = Snapshot::worktree()?;
        let plan = if matches!(name, "tools" | "hooks") {
            let tools = name == "tools";
            let key = if tools { "TOOL" } else { "HOOK" };
            let names = args.get_many::<String>(key).into_iter().flatten();
            let names: Vec<_> = names.map(String::as_str).collect();
            if names.is_empty() {
                if args.get_flag("yes") || args.get_flag("remove") {
                    let such = if tools {
                        "checks ast-grep"
                    } else {
                        "pre_commit"
                    };
                    return Err(format!("name the {name}, such as undercar {name} {such}").into());
                }
                let config = files.config.as_ref();
                let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
                match tools {
                    true => print!("{}", tools::list(&files, config)),
                    false => print!("{}", hooks::list(&files, config)?),
                }
                return Ok(true);
            }
            let out = args.get_flag("remove");
            match tools {
                true => setup::choose(&files, &names, out)?,
                false => hooks::choose(&files, &names, out)?,
            }
        } else if name == "init" {
            let clients = args.get_many::<String>("client").into_iter().flatten();
            let clients: Vec<_> = clients.map(String::as_str).collect();
            let product = args.get_one::<String>("product").map(String::as_str);
            let folder = args.get_one::<String>("folder").unwrap();
            setup::init(&files, product, folder.trim_matches('/'), &clients)?
        } else if name == "upgrade" {
            setup::upgrade(&files)?
        } else {
            setup::remove(&files, args.get_flag("notes"))?
        };
        let yes = args.get_flag("yes");
        if plan.is_empty() {
            print!("{}", plan.preview());
        } else if yes {
            println!("{}\n{REVIEW}", plan.apply()?);
        } else {
            print!("{}", plan.preview());
            if !agreed("Make these changes?")? {
                return Ok(true);
            }
            plan.apply()?;
            println!("Done. {REVIEW}");
        }
        if name == "remove" {
            branch::unguard(files.root())?;
        }
        if name == "init" || name == "tools" {
            offer(yes)?;
        }
        return Ok(true);
    }
    let checkout = Checkout::open()?;
    if name == "task" {
        let Some((step, args)) = args.subcommand() else {
            print!("{}", tasks::list(&Snapshot::worktree()?));
            return Ok(true);
        };
        let word = |key: &str| args.get_one::<String>(key).map(String::as_str);
        let code = word("CODE").unwrap();
        if step == "start" {
            let given_up = match args.get_flag("take-over") {
                true => checkout.holders(code)?,
                false => Vec::new(),
            };
            if let Some(trouble) = checkout.refresh(WAIT)? {
                eprint!("{trouble}");
            }
            // What the others did can have changed the files.
            let checkout = Checkout::open()?;
            let text = checkout.start(code, word("by"), &given_up, WAIT)?;
            let after = tasks::waiting(&Snapshot::worktree()?, code);
            print!("{text}{}", after.unwrap_or_default());
            return Ok(true);
        }
        let files = Snapshot::worktree()?;
        let (text, good) = tasks::done(&checkout, &files, code, word("proof"), SUMMARY)?;
        print!("{text}");
        return Ok(good);
    }
    let text = |key: &str| args.get_one::<String>(key).map(String::as_str);
    let list = |key: &str| -> Vec<&str> {
        let values = args.get_many::<String>(key).into_iter().flatten();
        values.map(String::as_str).collect()
    };
    let must = |key: &str| text(key).unwrap();
    match name {
        "new" => {
            let (component, kind, title) = (must("COMPONENT"), must("TYPE"), must("TITLE"));
            let (code, path) = checkout.create(&New {
                component,
                kind,
                title,
                name: text("name"),
                files: list("file"),
                based_on: list("based-on"),
                by: list("by"),
                branch: args.get_flag("branch"),
                done_when: list("done-when"),
                issue: text("issue"),
            })?;
            println!("{code} {path}");
            // Where notes are saved with Undercar, that says it once the text is written. A script
            // may read what is printed, so this goes beside it.
            if list("file").is_empty()
                // undercar task lists every task.
                && code.kind != "120"
                && checkout.config.branch.is_none()
                && hook::comes_with_files(&path)
            {
                eprintln!(
                    "It names no file yet. If it is about files, list them under files in its header, or an agent only finds it by searching"
                );
            }
            if kind.starts_with('2') && checkout.has_rules() {
                println!(
                    "If the shape of code can break this, add an ast-grep rule whose message names {code}. undercar check then says when the rule and the note part"
                );
            }
        }
        "move" => print!(
            "{}",
            checkout.relocate(must("CODE"), must("COMPONENT"), text("TYPE"))?
        ),
        "archive" => {
            let code = must("CODE");
            let (reason, new) = (text("reason"), text("replaced-by"));
            print!("{}", checkout.archive(code, reason, new)?);
            if new.is_none() && codes::Code::parse(code).is_some_and(|c| c.kind == "120") {
                println!(
                    "It counts as given up. If it is done, run undercar restore {code}, then undercar task done {code}"
                );
            }
        }
        "restore" => print!("{}", checkout.restore(must("CODE"))?),
        _ if args.get_flag("write") => checkout.write_codes()?,
        _ => print!("{}", checkout.config.list()),
    }
    Ok(true)
}

fn inspect(name: &str, args: &clap::ArgMatches) -> Result<bool> {
    // Asking clap for an argument that a command does not have is a panic.
    let text = |key: &str| args.try_get_one::<String>(key).ok().flatten().cloned();
    let mut files = match text("at") {
        Some(commit) => Snapshot::at(&commit)?,
        None => Snapshot::worktree()?,
    };
    connect::attach(&mut files)?;
    let target = text("TARGET").unwrap_or_default();
    let answer = match name {
        "overview" => find::overview(&files)?,
        "guide" => guides::read(&files, args.get_one::<String>("TARGET").map(String::as_str))?,
        "skill" => {
            let paths = args.get_many::<String>("PATH").into_iter().flatten();
            let paths: Vec<_> = paths.map(String::as_str).collect();
            let wanted = args.get_one::<String>("TARGET").map(String::as_str);
            skills::read(&files, wanted, &paths, args.get_flag("all"))?
        }
        "read" if args.get_flag("history") => find::versions(&files, &target)?,
        "read" => find::read(&files, &target)?,
        "links" => {
            let tags = args.get_many::<String>("tag").into_iter().flatten();
            let tags = graph::Tags::parse(&tags.cloned().collect::<Vec<_>>())?;
            let depth = *args.get_one("depth").unwrap();
            match (target.as_str(), text("to"), args.get_flag("dot")) {
                ("", None, true) => graph::whole(&files, &tags)?,
                ("", ..) => {
                    return Err("name a TARGET, or use --dot for the whole repository".into());
                }
                (_, Some(_), true) => return Err("use --to or --dot, not both".into()),
                (from, Some(to), _) => graph::way(&files, from, &to, &tags)?,
                (at, None, true) => graph::near(&files, at, depth, &tags)?,
                (at, None, false) => report::links(&files, at, &tags)?,
            }
        }
        "search" | "list" => {
            let filter = find::Filter {
                component: text("component"),
                kind: text("kind"),
                status: text("status"),
                tag: text("tag"),
                repository: text("repository"),
            };
            match name {
                "list" => find::list(&files, &filter)?,
                _ => find::search(&files, &text("QUESTION").unwrap_or_default(), &filter)?,
            }
        }
        "repin" => {
            let paths = args.get_many::<String>("PATH").into_iter().flatten();
            report::repin(&files, &paths.map(String::as_str).collect::<Vec<_>>())?
        }
        _ if args.get_flag("review") => review::review(&files, text("since").as_deref(), SUMMARY)?,
        _ => {
            let before = args.get_one::<PathBuf>("before").map(PathBuf::as_path);
            let since = text("since");
            if before.is_some() && since.is_none() {
                return Err(
                    "--before needs --since COMMIT, the version that those reports are about"
                        .into(),
                );
            }
            let result = report::check_since(&files, since.as_deref(), before)?;
            print!("{}", result.text);
            return Ok(!result.failed);
        }
    };
    print!("{answer}");
    Ok(true)
}

fn main() -> Result<()> {
    match logged(&checkout_command().get_matches())? {
        Verdict::Good => Ok(()),
        Verdict::Bad => std::process::exit(1),
        // 2 stands for a wrong command line.
        Verdict::Open => std::process::exit(3),
    }
}
