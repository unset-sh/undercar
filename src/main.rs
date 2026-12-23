#[cfg(feature = "mcp")]
mod mcp;
mod notes;
mod task;

use clap::{ArgAction, Command, arg};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::IsTerminal;
use std::{path::Path, time::Duration};
use tantivy::{
    Index, TantivyDocument, Term,
    collector::TopDocs,
    doc,
    query::{BooleanQuery, Query, TermQuery},
    schema::{IndexRecordOption, STORED, Schema, TEXT, Value},
    tokenizer::TokenStream,
};
use undercar::{
    BUDGET, Result, check_commit,
    checkout::Checkout,
    connect, find, finish, graph, hook, hooks, import, install, log, passages,
    passages::Passage,
    read_blob, report, setup, share,
    snapshot::{self, Snapshot},
    tools, trace, usage,
};

const MAX_HITS: usize = 3;

/// Commands that work on the whole checkout. Searching keeps its own flags.
const COMMANDS: [&str; 27] = [
    "log",
    "watch",
    "install",
    "import",
    "hooks",
    "trace",
    "tools",
    "hook",
    "status",
    "upgrade",
    "init",
    "remove",
    "archive",
    "restore",
    "overview",
    "search",
    "read",
    "mcp",
    "new",
    "move",
    "codes",
    "links",
    "check",
    "repin",
    "connect",
    "disconnect",
    "sync",
];

// Only the simple scalar fields used by the pinned notes are supported.
fn header<'a>(front_matter: &'a str, key: &str) -> Option<&'a str> {
    let mut fields = front_matter
        .lines()
        .filter_map(|line| line.strip_prefix(key).map(str::trim));
    let value = fields.next()?;
    (!value.is_empty() && fields.next().is_none()).then_some(value)
}

fn is_id(id: &str) -> bool {
    undercar::codes::Code::parse(id).is_some()
}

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

/// Says which programs are missing, and at a terminal asks to install them.
/// `--yes` does not cover this, because it agreed to changes in the repository only.
fn offer(yes: bool) -> Result<()> {
    let config = Snapshot::worktree().ok().and_then(|files| files.config);
    let Some(missing) = install::missing(config.as_ref())? else {
        return Ok(());
    };
    println!("\nmissing on this machine, for agents to use:\n{missing}");
    if !yes
        && std::io::stdout().is_terminal()
        && let Ok(mut person) = import::Person::new()
        && person.agrees("Install these from GitHub?")?
    {
        print!("{}", install::install(config.as_ref())?);
        return Ok(());
    }
    println!("undercar install tools gets them");
    Ok(())
}

fn checkout_command() -> Command {
    Command::new("undercar")
        .subcommand_required(true)
        .subcommand(
            Command::new("new")
                .about("Create a proposed note and print its code and path")
                .arg(arg!(<COMPONENT> "Component from CODES.md, such as 01-02-01"))
                .arg(arg!(<TYPE> "Type number or name, such as 040 or design"))
                .arg(arg!(<TITLE> "The question or claim the note answers"))
                .arg(arg!(--related <CODE> "Code of a related note").action(ArgAction::Append))
                .arg(
                    arg!(--cite <LINES> "PATH:START-END or PATH#function, pinned to a commit with that text")
                        .action(ArgAction::Append),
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
                .about("Mark a note historical, so that search leaves it out")
                .arg(arg!(<CODE> "The note's code"))
                .arg(arg!(--reason <TEXT> "Why it no longer applies")),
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
                .arg(arg!([TARGET] "PATH, PATH:START-END, PATH#function or a note's code"))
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
                    arg!(--summary "Run the tests that name a touched rule, and print one page for the review. Compares with the main branch, or with --since")
                        .conflicts_with("at"),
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
                .arg(arg!(--repository <NAME> "Only this repository, as OWNER/NAME")),
        )
        .subcommand(
            Command::new("read")
                .about("Print a note, file, function or lines, and whether its citations hold")
                .arg(arg!(<TARGET> "PATH, PATH:START-END, PATH#function, PATH@COMMIT or a note's code")),
        )
        .subcommand(
            Command::new("hook").about("Answer a hook of an agent's client. Reads its JSON from stdin"),
        )
        .subcommand(
            Command::new("log")
                .about("Show how agents used Undercar here, and what that says about the notes")
                .arg(arg!(--csv "Print every event instead, as CSV"))
                .arg(arg!(--all "With --csv, every repository").requires("csv")),
        )
        .subcommand(
            Command::new("watch").about("Show what agents do in this repository as it happens"),
        )
        .subcommand(
            Command::new("mcp").about("Serve search, links and check over stdio"),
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
                .about("List checks and a debugger that fit here, or set some up for agents")
                .arg(arg!([TOOL] ... "Set these up, such as checks debugger"))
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
            Command::new("trace")
                .about("Run a failing test, and show which functions ran that fit its error best")
                .arg(arg!(--limit <N> "Functions to show").default_value("10").value_parser(clap::value_parser!(usize)))
                .arg(arg!(--timeout <SECONDS> "How long the test may run, without building it").default_value("60").value_parser(clap::value_parser!(u64)))
                .arg(arg!(<COMMAND> ... "The test's command, after --").last(true)),
        )
        .subcommand(
            Command::new("sync")
                .about("Fetch connected repositories and GitHub texts, and share logs if [log] says where. Leaves your branches and files alone")
                .arg(arg!(--log "Only share and fetch logs")),
        )
        .subcommand(
            Command::new("repin")
                .about("Update citations in notes whose text has only moved")
                .arg(arg!([PATH] ... "Only these files, even if they record results")),
        )
}

/// Runs a command, and writes down which one an agent used.
fn logged(args: &clap::ArgMatches) -> Result<bool> {
    let start = std::time::Instant::now();
    let (name, words) = args.subcommand().unwrap();
    let done = run(args);
    // The hook and the server write their own lines, and reading the log is not using Undercar.
    let own = name == "sync" && words.get_flag("log");
    if !own && !matches!(name, "hook" | "mcp" | "log" | "watch") {
        let target = words.try_get_one::<String>("TARGET").ok().flatten();
        let target = target.map_or("", String::as_str);
        let why = done.as_ref().err().map(ToString::to_string);
        // An address can hold a password.
        let why = why.map(|w| match name {
            "connect" | "disconnect" | "import" | "sync" | "search" => String::new(),
            _ => w,
        });
        let result = match (&done, &why) {
            (Ok(good), _) => Ok(*good),
            (_, why) => Err(why.as_deref().unwrap_or_default()),
        };
        log::call(name, target, start, result);
    }
    done
}

/// Returns whether all was well. A check that found problems worked, but was not.
fn run(args: &clap::ArgMatches) -> Result<bool> {
    let (name, args) = args.subcommand().unwrap();
    if name == "watch" {
        usage::watch(&snapshot::here(Path::new("."))?)?;
        return Ok(true);
    }
    if name == "log" {
        let here = snapshot::here(Path::new("."))?;
        let all = args.get_flag("all");
        let (rows, bad) = usage::rows(&here.root, (!all).then_some(&here.name))?;
        match args.get_flag("csv") {
            true => print!("{}", log::write(&rows, true)?),
            false => print!("{}", usage::report(&Snapshot::worktree()?, &rows, bad)),
        }
        return Ok(true);
    }
    if name == "mcp" {
        #[cfg(feature = "mcp")]
        return mcp::serve().map(|()| true);
        #[cfg(not(feature = "mcp"))]
        return Err("this Undercar was built without its mcp feature".into());
    }
    if name == "trace" {
        let command = args.get_many::<String>("COMMAND").into_iter().flatten();
        let options = trace::Options {
            limit: *args.get_one("limit").unwrap(),
            timeout: std::time::Duration::from_secs(*args.get_one("timeout").unwrap()),
        };
        let text = trace::run(&command.cloned().collect::<Vec<_>>(), &options)?;
        print!("{text}");
        return Ok(true);
    }
    if name == "hook" {
        if let Some(text) = hook::answer(&std::io::read_to_string(std::io::stdin())?)? {
            println!("{text}");
        }
        return Ok(true);
    }
    if matches!(
        name,
        "overview" | "search" | "read" | "links" | "check" | "repin"
    ) {
        return inspect(name, args);
    }
    if matches!(name, "connect" | "disconnect" | "sync") {
        let here = Snapshot::worktree()?;
        let word = |key: &str| args.get_one::<String>(key).unwrap().as_str();
        let text = match name {
            "connect" => connect::connect(&here, word("REPOSITORY"))?,
            "disconnect" => connect::disconnect(&here, word("NAME"))?,
            _ => {
                let mut good = true;
                if !args.get_flag("log") {
                    let (text, all) = connect::sync(&here)?;
                    print!("{text}");
                    good = all;
                }
                print!("{}", share::sync(here.root())?);
                return Ok(good);
            }
        };
        print!("{text}");
        return Ok(true);
    }
    if name == "install" {
        if !args.contains_id("WHAT") {
            return Err("say what to install: undercar install tools".into());
        }
        // It works outside a repository too, for a machine that has none yet.
        let config = Snapshot::worktree().ok().and_then(|files| files.config);
        let config = config.as_ref();
        let (out, yes) = (args.get_flag("remove"), args.get_flag("yes"));
        let (nothing, question) = match out {
            true => (!install::any()?, "Remove these?"),
            false => (
                install::missing(config)?.is_none(),
                "Install these from GitHub?",
            ),
        };
        if nothing || !yes {
            match out {
                true => print!("{}", install::installed()?),
                false => print!("{}", install::list(config)?),
            }
        }
        if !nothing && (yes || agreed(question)?) {
            match out {
                true => print!("{}", install::remove()?),
                false => print!("{}", install::install(config)?),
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
                        "checks debugger"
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
        if name == "init" || name == "tools" {
            offer(yes)?;
        }
        return Ok(true);
    }
    let checkout = Checkout::open()?;
    let text = |key: &str| args.get_one::<String>(key).map(String::as_str);
    let list = |key: &str| -> Vec<&str> {
        let values = args.get_many::<String>(key).into_iter().flatten();
        values.map(String::as_str).collect()
    };
    let must = |key: &str| text(key).unwrap();
    match name {
        "new" => {
            let (component, kind, title) = (must("COMPONENT"), must("TYPE"), must("TITLE"));
            let (code, path) =
                checkout.create(component, kind, title, &list("related"), &list("cite"))?;
            println!("{code} {path}");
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
        "archive" => print!("{}", checkout.archive(must("CODE"), text("reason"))?),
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
        "search" => {
            let filter = find::Filter {
                component: text("component"),
                kind: text("kind"),
                status: text("status"),
                repository: text("repository"),
            };
            find::search(&files, &text("QUESTION").unwrap_or_default(), &filter)?
        }
        "repin" => {
            let paths = args.get_many::<String>("PATH").into_iter().flatten();
            report::repin(&files, &paths.map(String::as_str).collect::<Vec<_>>())?
        }
        _ if args.get_flag("summary") => {
            let since = text("since");
            let (text, good) = finish::summary(&files, since.as_deref(), SUMMARY)?;
            print!("{text}");
            return Ok(good);
        }
        _ => {
            let result = report::check_since(&files, text("since").as_deref())?;
            print!("{}", result.text);
            return Ok(!result.failed);
        }
    };
    print!("{answer}");
    Ok(true)
}

fn main() -> Result<()> {
    if std::env::args()
        .nth(1)
        .is_some_and(|a| COMMANDS.contains(&a.as_str()))
    {
        if !logged(&checkout_command().get_matches())? {
            std::process::exit(1);
        }
        return Ok(());
    }
    let command = Command::new("undercar")
        .about("Search explicitly selected Markdown at a local Git commit")
        .after_help(
            "For this checkout: undercar overview, search, read, links, check, mcp, repin, new, move, archive, restore, codes, init, remove, status, upgrade, connect, disconnect and sync. Each has --help",
        )
        .arg(arg!(--repo <NAME> "Repository label for citations").required(true))
        .arg(arg!(--commit <SHA> "Full local Git commit").required(true))
        .arg(
            arg!(--path <FILE> "Approved Markdown path, repeat per file")
                .required(true)
                .action(ArgAction::Append),
        )
        .arg(
            arg!(--note <ID> "Return one complete note and its direct links")
                .conflicts_with("QUESTION"),
        )
        .arg(
            arg!(--"include-status" <STATUS> "Also admit this note status")
                .requires("note-mode")
                .action(ArgAction::Append)
                .value_parser(["proposed", "historical", "superseded"]),
        )
        .arg(arg!(--structured "Rank eligible notes and return the best note and its direct links"))
        .arg(arg!(--unified "Rank headerless Markdown and eligible structured notes together"))
        .arg(arg!(--task "Prefer complementary development evidence").group("code-mode"))
        .arg(
            arg!(--"refs-from" <ID> "Read code spans cited by one note")
                .groups(["code-mode", "ref-input"]),
        )
        .arg(
            arg!(--"refs-at" <RANGE> "Find notes overlapping START-END")
                .groups(["code-mode", "ref-input"]),
        )
        .arg(
            arg!(--"code-commit" <SHA> "Full local commit for code references")
                .requires("ref-input"),
        )
        .group(
            clap::ArgGroup::new("refs")
                .args(["refs-from", "refs-at"])
                .requires_all(["code", "code-commit"])
                .conflicts_with_all(["QUESTION", "note-mode", "include-status"]),
        )
        .arg(
            arg!(--code <FILE> "Approved code path (repeatable for task search)")
                .requires("code-mode")
                .conflicts_with_all(["unified", "structured", "note"])
                .action(ArgAction::Append),
        )
        .group(clap::ArgGroup::new("note-mode").args(["note", "structured", "unified", "task"]))
        .arg(
            arg!([QUESTION] ... "One or more quoted questions")
                .required_unless_present_any(["note", "refs"]),
        );
    let args = command.get_matches();
    let commit = args.get_one::<String>("commit").unwrap();
    check_commit(commit)?;

    if args.contains_id("refs") {
        let row = notes::refs::cli(&args).map_err(|_| "invalid code reference input")?;
        println!("{row}");
        return Ok(());
    }

    retrieve(
        &args,
        args.get_one::<String>("note").map(String::as_str),
        args.get_many::<String>("QUESTION")
            .into_iter()
            .flatten()
            .map(String::as_str),
        |row| println!("{row}"),
    )
}

// A CLI batch can reuse the index. Each MCP request asks for one result.
fn retrieve<'a>(
    args: &clap::ArgMatches,
    note_id: Option<&str>,
    questions: impl Iterator<Item = &'a str>,
    mut emit: impl FnMut(serde_json::Value),
) -> Result<()> {
    let repo = args.get_one::<String>("repo").unwrap();
    let commit = args.get_one::<String>("commit").unwrap();
    let paths = args
        .get_many::<String>("path")
        .unwrap()
        .collect::<BTreeSet<_>>();
    let task_mode = args.contains_id("code-mode");
    let unified = args.get_flag("unified") || task_mode;
    let structured = args.get_flag("structured");
    let ordinary = !structured && !unified;
    let statuses = args
        .get_many::<String>("include-status")
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect::<Vec<_>>();
    let mut records = BTreeMap::new();
    let mut ids_by_path = BTreeMap::new();
    let mut notes = BTreeMap::new();
    let mut passages = Vec::new();
    for path in paths {
        let source = read_blob(commit, path, false)?;
        if unified
            && source
                .trim_start_matches(|c: char| c.is_whitespace() || c == '\u{feff}')
                .lines()
                .next()
                .map(str::trim_end)
                != Some("---")
        {
            if note_id.is_none() {
                passages.extend(passages::for_ranking(path, &source));
            }
        } else if structured || unified || note_id.is_some() {
            let note = notes::Note::parse(path, source)?;
            if records.insert(note.header.ata.clone(), note).is_some() {
                return Err("duplicate note ID".into());
            }
        } else {
            let (chunks, front_matter) = passages::split(path, &source);
            passages.extend(chunks);
            notes.insert(path.as_str(), front_matter.to_owned());
        }
    }
    if let Some(id) = note_id {
        emit(notes::lookup(&records, repo, commit, id, &statuses));
        return Ok(());
    }
    for (id, note) in &records {
        if notes::visible(&records, repo, id, &statuses) {
            ids_by_path.insert(note.path, id);
            passages.extend(passages::for_ranking(note.path, &note.text));
        }
    }
    let mut schema = Schema::builder();
    let body = schema.add_text_field("body", TEXT);
    let ordinal = schema.add_u64_field("ordinal", STORED);
    let index = Index::create_in_ram(schema.build());
    let mut writer = index.writer_with_num_threads(1, 20_000_000)?;
    for (i, p) in passages.iter().enumerate() {
        writer.add_document(
            doc!(ordinal => i as u64, body => format!("{}\n{}", p.heading, p.text)),
        )?;
    }
    writer.commit()?;
    let searcher = index.reader()?.searcher();
    let mut analyzer = index.tokenizer_for_field(body)?;

    let code_paths = args
        .get_many::<String>("code")
        .into_iter()
        .flatten()
        .collect::<BTreeSet<_>>();
    let mut code = Vec::new();
    let mut loaded = false;
    for original in questions {
        let question = original.trim();
        if question.is_empty() {
            return Err("empty question".into());
        }
        let mut terms = BTreeSet::new();
        analyzer.token_stream(question).process(&mut |t| {
            terms.insert(t.text.clone());
        });
        let query = BooleanQuery::union(
            terms
                .iter()
                .map(|s| {
                    Box::new(TermQuery::new(
                        Term::from_field_text(body, s),
                        IndexRecordOption::WithFreqs,
                    )) as Box<dyn Query>
                })
                .collect(),
        );
        let mut ranked: Vec<(f32, &Passage)> = Vec::new();
        // A literal path or record identifier selects that note in source order.
        let exact = ordinary
            && ((!question.contains(char::is_whitespace) && question.ends_with(".md"))
                || is_id(question));
        if ordinary {
            for p in &passages {
                let id = header(&notes[p.path.as_str()], "ata: ");
                if p.path == question || id == Some(question) {
                    ranked.push((1.0, p));
                }
            }
        }
        if !exact && ranked.is_empty() && !terms.is_empty() && !passages.is_empty() {
            // Keep all matches in this small snapshot so ties at the cutoff use source order.
            for (score, addr) in searcher.search(
                &query,
                &TopDocs::with_limit(passages.len()).order_by_score(),
            )? {
                let doc: TantivyDocument = searcher.doc(addr)?;
                let i = doc
                    .get_first(ordinal)
                    .and_then(|v| v.as_u64())
                    .ok_or("missing ordinal")?;
                ranked.push((score, &passages[i as usize]));
            }
            ranked.sort_by(|(a, x), (b, y)| {
                b.total_cmp(a)
                    .then_with(|| (&x.path, x.start).cmp(&(&y.path, y.start)))
            });
        }
        if !ordinary {
            let mut evidence = notes::Evidence::default();
            if task_mode {
                let task = task::Task::new(question);
                task.complement(&mut ranked, |path| {
                    ids_by_path.get(path).is_some_and(|id| {
                        matches!(
                            records[*id].header.kind(),
                            "evaluation" | "architecture-decision" | "design-decision" | "research"
                        )
                    })
                });
                if task.locate {
                    if !loaded {
                        for path in &code_paths {
                            code.extend(task::code_passages(path, &read_blob(commit, path, true)?));
                        }
                        loaded = true;
                    }
                    evidence.add_code(task.code(&code));
                }
            }
            let mut expanded = false;
            for (_, p) in ranked {
                if let Some(id) = ids_by_path.get(p.path.as_str()) {
                    if !expanded {
                        evidence.expand(&records, id);
                        expanded = true;
                    }
                } else {
                    evidence.document(p);
                }
                if structured {
                    break;
                }
            }
            if unified {
                evidence.label_sources();
            }
            emit(evidence.response(repo, commit, original));
            continue;
        }
        let mut remaining = BUDGET;
        let mut hits = Vec::new();
        for (_, p) in ranked {
            if p.bytes > remaining {
                continue;
            }
            let note = &notes[p.path.as_str()];
            hits.push(
                json!({"path":p.path, "start":p.start, "end":p.end, "text":p.text,
                "id":header(note,"ata: "), "status":header(note,"status: ")}),
            );
            remaining -= p.bytes;
            if hits.len() == MAX_HITS {
                break;
            }
        }
        emit(
            json!({"repository":repo, "commit":commit, "question":question,
            "source_bytes":BUDGET-remaining,"hits":hits}),
        );
    }
    Ok(())
}

#[test]
fn unclosed_front_matter_cannot_supply_metadata() {
    let source = "---\nata: UN-00-00-00-040-555\nstatus: accepted\n# Body\n";
    let (_, metadata) = passages::split("note.md", source);
    assert_eq!(header(metadata, "ata: "), None);
    assert_eq!(header(metadata, "status: "), None);
    let (_, metadata) = passages::split(
        "note.md",
        "---\nata: UN-00-00-00-040-001\n---\nstatus: accepted\n",
    );
    assert_eq!(header(metadata, "ata: "), Some("UN-00-00-00-040-001"));
    assert_eq!(header(metadata, "status: "), None);
}
