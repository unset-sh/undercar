#[cfg(feature = "mcp")]
mod mcp;
mod notes;
mod task;

use clap::{ArgAction, Command, arg};
use serde_json::json;
use std::collections::{BTreeMap, BTreeSet};
use std::io::IsTerminal;
use std::path::Path;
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
    connect, graph, hook, hooks, import, install, passages,
    passages::Passage,
    read_blob, records, report, setup,
    snapshot::{self, Snapshot},
    tools, trace,
};

const MAX_HITS: usize = 3;

/// What `undercar` alone prints. Each command is in it, except those that only clients run.
const HELP: &str = "\
Usage: undercar COMMAND, or undercar help COMMAND

Work on the code
  show        What is known about a file, function or record
  trace       Run a failing test, and show which functions ran
  check       What a change made untrue, and broken links

Records
  list        Open work, what waits for a person, and all topics
  new         Write a rule, decision, handoff or other record
  approve     Accept a proposed record, only for people
  move        Give a record another topic or type
  archive     Put a record away
  restore     Bring it back

Set up a project
  init        Add Undercar to this repository
  status      What works, what is on, and what is connected
  upgrade     Bring the setup up to this version

Add or remove parts
  install     Get tools, or turn hooks on
  import      Take over the tools or hooks of another repository
  remove      Take out tools, hooks, or Undercar itself

Other repositories
  connect     Let agents read another repository, or GitHub issues
  disconnect  Stop that
  sync        Fetch what is new there
";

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
    let yes = || arg!(--yes "Do not ask");
    let code = || arg!(<CODE> "The record's code");
    Command::new("undercar")
        .subcommand_required(true)
        .subcommand(
            Command::new("show")
                .about("Show the rules, decisions, tests, links and history of a file or function, or a record")
                .arg(arg!([TARGET] "PATH, PATH#function, PATH:START-END, PATH@COMMIT, a record's code, a tool, or '#7' for an issue"))
                .arg(arg!(--agent "Only what an agent gets by itself when it opens the file").conflicts_with_all(["to", "graph", "tag", "depth"]))
                .arg(arg!(--to <TARGET> "Show how it reaches this place instead").id("to"))
                .arg(arg!(--graph "Print a graph in DOT, with calls. Without a target, of the whole repository"))
                .arg(arg!(--depth <N> "Steps from the target in the graph").default_value("1").value_parser(clap::value_parser!(usize)))
                .arg(arg!(--tag <TAG> ... "Only links with this kind, source or state, such as calls, note or outdated"))
                .arg(arg!(--at <COMMIT> "Read that commit instead of the checkout")),
        )
        .subcommand(
            Command::new("trace")
                .about("Run a failing test, and show which functions ran that fit its error best")
                .arg(arg!(--limit <N> "Functions to show").default_value("10").value_parser(clap::value_parser!(usize)))
                .arg(arg!(--timeout <SECONDS> "How long the test may run, without building it").default_value("60").value_parser(clap::value_parser!(u64)))
                .arg(arg!(<COMMAND> ... "The test's command, after --").last(true)),
        )
        .subcommand(
            Command::new("check")
                .about("Find broken names and links, and citations whose text has changed")
                .arg(arg!(--since <COMMIT> "Report only what is new since that commit"))
                .arg(arg!(--at <COMMIT> "Read that commit instead of the checkout").conflicts_with("fix"))
                .arg(arg!(--fix "First correct what needs no judgement: citations whose text only moved, and CODES.md"))
                .arg(arg!([PATH] ... "Correct only these files, even if they record results").requires("fix")),
        )
        .subcommand(
            Command::new("list")
                .about("Show open work, what waits for a person and all topics, or the records that some words name")
                .arg(arg!([WORD] ... "In the title, or a topic, type, status or start of a code")),
        )
        .subcommand(
            Command::new("new")
                .about("Create a proposed record and print its code and path. Alone, list the components and types")
                .arg(arg!([COMPONENT] "Component from CODES.md, such as 01-02-01").requires("TITLE"))
                .arg(arg!([TYPE] "Type number or name, such as 040 or design"))
                .arg(arg!([TITLE] "The question or claim that it answers"))
                .arg(arg!(--related <CODE> "Code of a related record").action(ArgAction::Append))
                .arg(
                    arg!(--cite <LINES> "PATH:START-END or PATH#function, pinned to a commit with that text")
                        .action(ArgAction::Append),
                ),
        )
        .subcommand(
            Command::new("approve")
                .about("Accept a proposed record. Only a person at a terminal can")
                .arg(code()),
        )
        .subcommand(
            Command::new("move")
                .about("Give a record a new code and update every mention of the old one")
                .arg(arg!(<CODE> "Current code"))
                .arg(arg!(<COMPONENT> "New component"))
                .arg(arg!([TYPE] "New type, if it changes")),
        )
        .subcommand(
            Command::new("archive")
                .about("Put a record away, so that agents no longer see it. Links to it keep working")
                .arg(code())
                .arg(arg!(--reason <TEXT> "Why it no longer applies")),
        )
        .subcommand(
            Command::new("restore")
                .about("Give an archived record its earlier status back")
                .arg(code()),
        )
        .subcommand(
            Command::new("init")
                .about("Add Undercar to this repository, after showing the changes and asking")
                .arg(yes())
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
            Command::new("status")
                .about("Show whether Undercar works here, its tools and hooks, and the connected repositories"),
        )
        .subcommand(
            Command::new("upgrade")
                .about("Bring the setup up to this version, after showing the changes and asking")
                .arg(yes()),
        )
        .subcommand(
            Command::new("install")
                .about("Get the tools that agents need, or turn hooks on, after showing the changes and asking")
                .arg(arg!(<WHAT> "What to add").value_parser(["tools", "hooks"]))
                .arg(arg!([NAME] ... "Only these, as undercar status names them"))
                .arg(yes()),
        )
        .subcommand(
            Command::new("import")
                .about("Show the hooks or tools of another repository, and add those you agree to")
                .arg(arg!(<WHAT> "What to take over").value_parser(["hooks", "tools", "all"]))
                .arg(arg!(<REPOSITORY> "A folder, a connected OWNER/NAME, or github.com/OWNER/NAME")),
        )
        .subcommand(
            Command::new("remove")
                .about("Take out tools, hooks or Undercar itself, after showing the changes and asking")
                .arg(arg!(<WHAT> "What to take out").value_parser(["tools", "hooks", "undercar"]))
                .arg(arg!([NAME] ... "Only these tools or hooks"))
                .arg(arg!(--notes "With undercar, delete the notes too"))
                .arg(yes()),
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
            Command::new("sync")
                .about("Fetch connected repositories and GitHub texts, without touching branches or files"),
        )
        .subcommand(
            Command::new("hook")
                .hide(true)
                .about("Answer a hook of an agent's client. Reads its JSON from stdin"),
        )
        .subcommand(
            Command::new("mcp")
                .hide(true)
                .about("Serve show and check over stdio"),
        )
}

/// Shows changes to files, asks unless `yes` is set, and makes them. Returns whether it did.
fn carry_out(plan: &setup::Plan, yes: bool) -> Result<bool> {
    if plan.is_empty() {
        print!("{}", plan.preview());
        return Ok(false);
    }
    if yes {
        println!("{}\n{REVIEW}", plan.apply()?);
        return Ok(true);
    }
    print!("{}", plan.preview());
    if !agreed("Make these changes?")? {
        return Ok(false);
    }
    plan.apply()?;
    println!("Done. {REVIEW}");
    Ok(true)
}

/// Adds or takes out tools without a name: what is usual in this repository, and the programs on
/// this machine. Both are shown together and take one answer.
fn all_tools(add: bool, yes: bool) -> Result<()> {
    // The programs help outside a repository too, for a machine that has none yet.
    let files = Snapshot::worktree().ok().filter(|f| f.config.is_some());
    let config = files.as_ref().and_then(|f| f.config.as_ref());
    let plan = match (&files, config) {
        (Some(files), Some(config)) => {
            let all = tools::TOOLS.iter().filter(|t| match add {
                true => t.usual && t.chosen(config).is_none() && !t.fits(files).is_empty(),
                false => t.chosen(config).is_some(),
            });
            let names: Vec<_> = all.map(|t| t.name).collect();
            match names.is_empty() {
                true => None,
                false => Some(setup::choose(files, &names, !add)?),
            }
        }
        _ => None,
    };
    let programs = match add {
        true => install::missing(config)?.is_some(),
        false => install::any()?,
    };
    if !yes || (plan.is_none() && !programs) {
        if let Some(plan) = &plan {
            println!("in this repository:\n{}", plan.preview());
        }
        println!("on this machine:");
        match add {
            true => print!("{}", install::list(config)?),
            false => print!("{}", install::installed()?),
        }
    }
    let question = match (add, programs) {
        (true, true) => "Do this, and get the missing programs from GitHub?",
        _ => "Do this?",
    };
    if (plan.is_none() && !programs) || !(yes || agreed(question)?) {
        return Ok(());
    }
    if let Some(plan) = &plan {
        println!("{}\n{REVIEW}", plan.apply()?);
    }
    if programs {
        match add {
            true => print!("{}", install::install(config)?),
            false => print!("{}", install::remove()?),
        }
    }
    Ok(())
}

/// `install` and `remove`, for tools and hooks.
fn parts(add: bool, args: &clap::ArgMatches) -> Result<()> {
    let what = args.get_one::<String>("WHAT").unwrap().as_str();
    let yes = args.get_flag("yes");
    let names = args.get_many::<String>("NAME").into_iter().flatten();
    let mut names: Vec<_> = names.map(String::as_str).collect();
    if !add {
        if what == "undercar" {
            if !names.is_empty() {
                return Err("undercar remove undercar takes no names".into());
            }
            let files = Snapshot::worktree()?;
            carry_out(&setup::remove(&files, args.get_flag("notes"))?, yes)?;
            return Ok(());
        }
        if args.get_flag("notes") {
            return Err("--notes goes with undercar remove undercar".into());
        }
    }
    if what == "tools" {
        if names.is_empty() {
            return all_tools(add, yes);
        }
        let plan = setup::choose(&Snapshot::worktree()?, &names, !add)?;
        carry_out(&plan, yes)?;
        return Ok(());
    }
    let files = Snapshot::worktree()?;
    let config = files.config.as_ref();
    let config = config.ok_or("Undercar is not set up here. Run undercar init")?;
    if names.is_empty() && add {
        if yes {
            return Err("name the hooks, such as undercar install hooks pre_commit".into());
        }
        // Each one runs something else, so a person picks.
        print!("{}", hooks::list(&files, config)?);
        return Ok(());
    }
    if names.is_empty() {
        names = hooks::on(&files, config)?;
    }
    carry_out(&hooks::choose(&files, &names, !add)?, yes)?;
    Ok(())
}

fn run(args: &clap::ArgMatches) -> Result<()> {
    let (name, args) = args.subcommand().unwrap();
    let word = |key: &str| args.get_one::<String>(key).unwrap().as_str();
    match name {
        #[cfg(feature = "mcp")]
        "mcp" => mcp::serve(),
        #[cfg(not(feature = "mcp"))]
        "mcp" => Err("this Undercar was built without its mcp feature".into()),
        "hook" => {
            if let Some(text) = hook::answer(&std::io::read_to_string(std::io::stdin())?)? {
                println!("{text}");
            }
            Ok(())
        }
        "trace" => {
            let command = args.get_many::<String>("COMMAND").into_iter().flatten();
            let options = trace::Options {
                limit: *args.get_one("limit").unwrap(),
                timeout: std::time::Duration::from_secs(*args.get_one("timeout").unwrap()),
            };
            let text = trace::run(&command.cloned().collect::<Vec<_>>(), &options)?;
            print!("{text}");
            Ok(())
        }
        "show" => show(args),
        "check" => check(args),
        "list" => {
            let words = args.get_many::<String>("WORD").into_iter().flatten();
            let words: Vec<_> = words.cloned().collect();
            print!("{}", records::list(&Snapshot::worktree()?, &words)?);
            Ok(())
        }
        "install" => parts(true, args),
        "remove" => parts(false, args),
        "import" => {
            let here = Snapshot::worktree()?;
            print!("{}", import::run(&here, word("WHAT"), word("REPOSITORY"))?);
            Ok(())
        }
        "status" => status(),
        "init" => {
            let clients = args.get_many::<String>("client").into_iter().flatten();
            let clients: Vec<_> = clients.map(String::as_str).collect();
            let product = args.get_one::<String>("product").map(String::as_str);
            let folder = word("folder").trim_matches('/');
            let plan = setup::init(&Snapshot::worktree()?, product, folder, &clients)?;
            let yes = args.get_flag("yes");
            if carry_out(&plan, yes)? {
                offer(yes)?;
            }
            Ok(())
        }
        "upgrade" => {
            carry_out(
                &setup::upgrade(&Snapshot::worktree()?)?,
                args.get_flag("yes"),
            )?;
            Ok(())
        }
        "connect" | "disconnect" | "sync" => {
            let here = Snapshot::worktree()?;
            let text = match name {
                "connect" => connect::connect(&here, word("REPOSITORY"))?,
                "disconnect" => connect::disconnect(&here, word("NAME"))?,
                _ => {
                    let (text, good) = connect::sync(&here)?;
                    print!("{text}");
                    std::process::exit(if good { 0 } else { 1 });
                }
            };
            print!("{text}");
            Ok(())
        }
        _ => edit(name, args),
    }
}

/// Whether Undercar works here, what it uses, and what it can read besides this repository.
fn status() -> Result<()> {
    print!("{}", setup::status(&snapshot::root(Path::new("."))?));
    // A broken config stops these parts, and the first part has said why.
    let mut here = match Snapshot::worktree() {
        Ok(here) => here,
        Err(e) => {
            println!("\ntools, hooks and connected repositories cannot be listed: {e}");
            return Ok(());
        }
    };
    if let Some(config) = &here.config {
        print!("\nTOOLS\n{}", tools::list(&here, config));
        print!("\nHOOKS\n{}", hooks::list(&here, config)?);
    }
    match connect::list(&mut here) {
        Ok(text) => print!("\nOTHER REPOSITORIES\n{text}"),
        Err(e) => println!("\nconnected repositories cannot be listed: {e}"),
    }
    Ok(())
}

/// The commands that change records.
fn edit(name: &str, args: &clap::ArgMatches) -> Result<()> {
    let checkout = Checkout::open()?;
    let text = |key: &str| args.get_one::<String>(key).map(String::as_str);
    let list = |key: &str| -> Vec<&str> {
        let values = args.get_many::<String>(key).into_iter().flatten();
        values.map(String::as_str).collect()
    };
    let must = |key: &str| text(key).unwrap();
    match name {
        "new" => {
            let (Some(component), Some(kind), Some(title)) =
                (text("COMPONENT"), text("TYPE"), text("TITLE"))
            else {
                print!("{}", checkout.config.list());
                return Ok(());
            };
            let (code, path) =
                checkout.create(component, kind, title, &list("related"), &list("cite"))?;
            println!("{code} {path}");
            if let Some(codes) = checkout.update_codes()? {
                eprintln!("updated {codes}");
            }
            if kind.starts_with('2') && checkout.has_rules() {
                println!(
                    "If the shape of code can break this, add an ast-grep rule whose message names {code}. undercar check then says when the rule and the note part"
                );
            }
        }
        "approve" => {
            let code = must("CODE");
            let waiting = checkout.waiting(code)?;
            print!("{waiting}");
            // An agent that could approve its own rules would make the status worthless.
            let mut person = import::Person::new().map_err(|_| {
                format!("Nothing has changed. Only a person at a terminal can run undercar approve {code}")
            })?;
            match person.agrees("\nAccept this?")? {
                true => print!("{}", checkout.approve(code)?),
                false => println!("Nothing has changed"),
            }
        }
        "move" => print!(
            "{}",
            checkout.relocate(must("CODE"), must("COMPONENT"), text("TYPE"))?
        ),
        "archive" => print!("{}", checkout.archive(must("CODE"), text("reason"))?),
        _ => print!("{}", checkout.restore(must("CODE"))?),
    }
    Ok(())
}

/// The files of the checkout or of a commit, with the connected repositories.
fn files(args: &clap::ArgMatches) -> Result<Snapshot> {
    let mut files = match args.get_one::<String>("at") {
        Some(commit) => Snapshot::at(commit)?,
        None => Snapshot::worktree()?,
    };
    connect::attach(&mut files)?;
    Ok(files)
}

fn show(args: &clap::ArgMatches) -> Result<()> {
    let files = files(args)?;
    let text = |key: &str| args.get_one::<String>(key).map(String::as_str);
    let tags = args.get_many::<String>("tag").into_iter().flatten();
    let tags = graph::Tags::parse(&tags.cloned().collect::<Vec<_>>())?;
    let depth = *args.get_one("depth").unwrap();
    let answer = match (text("TARGET"), text("to"), args.get_flag("graph")) {
        (None, None, true) => graph::whole(&files, &tags)?,
        (None, ..) => {
            return Err("name a TARGET, or use --graph for the whole repository".into());
        }
        (Some(path), ..) if args.get_flag("agent") => {
            let path = path.strip_prefix("./").unwrap_or(path);
            if !files.files.contains_key(path) {
                return Err(format!("no file {path:?} here. --agent takes a path").into());
            }
            let nothing = || format!("An agent that opens {path} gets nothing by itself\n");
            hook::package(&files, path).unwrap_or_else(nothing)
        }
        (_, Some(_), true) => return Err("use --to or --graph, not both".into()),
        (Some(from), Some(to), _) => graph::way(&files, from, to, &tags)?,
        (Some(at), None, true) => graph::near(&files, at, depth, &tags)?,
        (Some(at), None, false) => report::show(&files, at, &tags)?,
    };
    print!("{answer}");
    Ok(())
}

fn check(args: &clap::ArgMatches) -> Result<()> {
    if args.get_flag("fix") {
        let paths = args.get_many::<String>("PATH").into_iter().flatten();
        let paths: Vec<_> = paths.map(String::as_str).collect();
        let files = files(args)?;
        print!("{}", report::repin(&files, &paths)?);
        if files.config.is_some()
            && let Some(codes) = Checkout::open()?.update_codes()?
        {
            println!("updated  {codes}");
        }
        println!();
    }
    let since = args.get_one::<String>("since").map(String::as_str);
    let result = report::check_since(&files(args)?, since)?;
    print!("{}", result.text);
    std::process::exit(i32::from(result.failed));
}

fn main() -> Result<()> {
    let words: Vec<_> = std::env::args().skip(1).collect();
    let first = words.first().map_or("help", String::as_str);
    if words.len() < 2 && matches!(first, "help" | "--help" | "-h") {
        print!("{HELP}");
        return Ok(());
    }
    // The older search over chosen files has flags and no command.
    if !words.iter().any(|w| w.starts_with("--repo")) {
        return run(&checkout_command().get_matches());
    }
    let command = Command::new("undercar")
        .about("Search explicitly selected Markdown at a local Git commit")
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
