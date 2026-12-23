//! Counts in the client's own files of a session what cost an agent time, and which models used how
//! many tokens. Only numbers leave this module, and names of models and missing programs. A client can change the format of that file, so what
//! cannot be read is skipped.
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::File,
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

/// Characters of one output that count as long, about 2,500 tokens.
const LONG: usize = 10_000;
/// An error that came back in this many commands means that the agent was stuck on it.
const STUCK: usize = 3;
/// Commands that test or build.
const BUILDS: [&str; 14] = [
    "cargo test",
    "cargo nextest",
    "cargo build",
    "cargo check",
    "cargo clippy",
    "pytest",
    "npm test",
    "npm run",
    "pnpm ",
    "yarn ",
    "bun test",
    "go test",
    "go build",
    "make ",
];
/// A larger file is not read, because the agent waits meanwhile.
pub(crate) const LARGEST: u64 = 100 * 1024 * 1024;

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub commands: usize,
    pub long: usize,
    /// Those of the long ones that a test or a build wrote.
    pub built: usize,
    pub stuck: usize,
    pub libraries: usize,
    pub missing: BTreeSet<String>,
    /// Searches with Undercar whose answer the agent saw from its start.
    pub searches: usize,
    /// The results of all searches together.
    pub results: usize,
    /// Searches without a result, those where the agent opened one within the next calls, and
    /// those where it searched again within them instead.
    pub empty: usize,
    pub opened: usize,
    pub again: usize,
    /// Calls of tools that failed, by tool and kind.
    pub failed: BTreeMap<String, usize>,
}

pub const COMMANDS: &str = "commands";
pub const LONG_OUTPUTS: &str = "long outputs";
pub const BUILT: &str = "long outputs of a test or build";
pub const REPEATED: &str = "errors seen in 3 commands or more";
pub const LIBRARIES: &str = "lookups in a library";
pub const MISSING: &str = "missing programs";
/// Starts the name of each kind of failed call.
pub const FAILED: &str = "failed ";

/// A shell command that has no answer yet.
struct Asked {
    builds: bool,
    /// It searches with Undercar.
    searches: bool,
    /// How many calls came before it.
    at: usize,
}

/// The last search with Undercar.
#[derive(Default)]
struct Search {
    results: Vec<String>,
    opened: bool,
    /// How many calls the agent had made when the answer came.
    at: usize,
}

/// How many calls after a search can still come from it.
const SOON: usize = 5;

impl Counts {
    /// Each number with its name, and what may stay on this machine only.
    pub fn list(&self) -> Vec<(String, usize, String)> {
        let names: Vec<_> = self.missing.iter().map(String::as_str).collect();
        let plain = [
            (COMMANDS, self.commands),
            (LONG_OUTPUTS, self.long),
            (BUILT, self.built),
            (REPEATED, self.stuck),
            (LIBRARIES, self.libraries),
            ("searches", self.searches),
            ("searches, results of all", self.results),
            ("searches without a result", self.empty),
            (
                "searches with a result that one of the next 5 calls opened",
                self.opened,
            ),
            (
                "searches with another one in the next 5 calls instead",
                self.again,
            ),
        ];
        let plain = plain.map(|(what, n)| (what.into(), n, String::new()));
        let failed = self.failed.iter();
        let failed = failed.map(|(what, n)| (format!("{FAILED}{what}"), *n, String::new()));
        let missing = (MISSING.into(), self.missing.len(), names.join(" "));
        plain.into_iter().chain([missing]).chain(failed).collect()
    }
}

/// `None` if there is nothing to count, also because the format is not known.
pub fn count(path: &Path) -> Option<Counts> {
    let file = File::open(path).ok()?;
    if file.metadata().ok()?.len() > LARGEST {
        return None;
    }
    let mut out = Counts::default();
    let (mut shell, mut names) = (HashMap::new(), HashMap::new());
    let (mut search, mut calls) = (None, 0);
    let mut errors: BTreeMap<String, usize> = BTreeMap::new();
    let mut found = false;
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        // Most lines are something else, and are not worth parsing.
        if !line.contains("tool_") && !line.contains("_call") {
            continue;
        }
        let Ok(line) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let claude = line["message"]["content"].as_array();
        let codex = line["payload"].is_object().then_some(&line["payload"]);
        for part in claude.into_iter().flatten().chain(codex) {
            match part["type"].as_str().unwrap_or_default() {
                "tool_use" => {
                    found = true;
                    names.insert(part["id"].to_string(), part["name"].clone());
                    calls += 1;
                    out.follows(&part["input"], calls, &mut search);
                    out.called(
                        &part["id"],
                        &part["name"],
                        &part["input"],
                        calls,
                        &mut shell,
                    );
                }
                "function_call" | "custom_tool_call" => {
                    found = true;
                    let raw = part["arguments"].as_str().unwrap_or_default();
                    let input = serde_json::from_str(raw).unwrap_or_default();
                    calls += 1;
                    out.follows(&input, calls, &mut search);
                    out.called(&part["call_id"], &part["name"], &input, calls, &mut shell);
                }
                "tool_result" => {
                    let name = names.remove(&part["tool_use_id"].to_string());
                    if let Some(name) = name.filter(|_| part["is_error"] == true)
                        && let Some(what) = failure(&name, &text(&part["content"]))
                    {
                        *out.failed.entry(what).or_default() += 1;
                    }
                    out.answered(
                        &part["tool_use_id"],
                        &part["content"],
                        &mut shell,
                        &mut errors,
                        (calls, &mut search),
                    );
                }
                "function_call_output" | "custom_tool_call_output" => {
                    let (id, output) = (&part["call_id"], &part["output"]);
                    out.answered(id, output, &mut shell, &mut errors, (calls, &mut search));
                }
                _ => {}
            }
        }
    }
    out.stuck = errors.values().filter(|n| **n >= STUCK).count();
    found.then_some(out)
}

impl Counts {
    /// Whether a call opens a result of the last search.
    fn follows(&mut self, input: &Value, at: usize, search: &mut Option<Search>) {
        let Some(search) = search.as_mut().filter(|s| !s.opened && at <= s.at + SOON) else {
            return;
        };
        let place = input["file_path"].as_str().or(input["path"].as_str());
        let command = ["command", "cmd"].iter().find(|k| !input[**k].is_null());
        let command = command.map(|k| input[*k].to_string());
        // Git names files that the agent worked on anyway.
        let command = command.filter(|c| !c.contains("git "));
        let Some(names) = place.or(command.as_deref()) else {
            return;
        };
        search.opened = search.results.iter().any(|r| names.contains(r.as_str()));
        self.opened += usize::from(search.opened);
    }

    fn searched(&mut self, text: &str, asked: usize, calls: usize, search: &mut Option<Search>) {
        let Some((_, found)) = text.split_once("\nsearch for \"") else {
            return;
        };
        // Two at the same time are no second try.
        let again = |s: Search| !s.opened && asked > s.at && asked <= s.at + SOON;
        self.again += usize::from(search.take().is_some_and(again));
        let (n, results) = results(found);
        self.searches += 1;
        self.results += n;
        // An answer that was cut says nothing about the rest.
        self.empty += usize::from(n == 0 && found.contains("\nno match"));
        *search = Some(Search {
            results,
            opened: false,
            at: calls,
        });
    }

    fn called(
        &mut self,
        id: &Value,
        name: &Value,
        input: &Value,
        at: usize,
        shell: &mut HashMap<String, Asked>,
    ) {
        let command = ["command", "cmd"].iter().map(|k| &input[*k]);
        if let Some(command) = command.into_iter().find(|c| !c.is_null())
            && let Some(id) = id.as_str()
        {
            // Older versions of Codex give a list of words.
            let words = command.to_string().replace("\",\"", " ");
            let builds = BUILDS.iter().any(|b| words.contains(b));
            let searches = searches(command);
            shell.insert(
                id.into(),
                Asked {
                    builds,
                    searches,
                    at,
                },
            );
        }
        // What a tool writes can name such a folder without looking into it.
        let keys = ["command", "cmd", "file_path", "path", "url"];
        let asked: String = keys.iter().map(|k| input[*k].to_string() + " ").collect();
        let places = ["registry/src/", "site-packages/", "docs.rs/"];
        let docs = name.as_str().is_some_and(|n| n.ends_with("query-docs"));
        let node = asked.contains("node_modules/") && !asked.contains("node_modules/.bin/");
        self.libraries += usize::from(docs || node || places.iter().any(|p| asked.contains(p)));
    }

    fn answered(
        &mut self,
        id: &Value,
        output: &Value,
        shell: &mut HashMap<String, Asked>,
        errors: &mut BTreeMap<String, usize>,
        (calls, search): (usize, &mut Option<Search>),
    ) {
        // A session that goes on elsewhere can hold the same answer twice.
        let Some(Asked {
            builds,
            searches,
            at,
        }) = id.as_str().and_then(|id| shell.remove(id))
        else {
            return;
        };
        let text = text(output);
        self.commands += 1;
        if searches {
            self.searched(&text, at, calls, search);
        }
        // Claude Code puts an even longer one into a file and shows its start.
        let cut = text.starts_with("<persisted-output>");
        let long = cut || text.chars().count() > LONG;
        self.long += usize::from(long);
        self.built += usize::from(long && builds);
        self.missing.extend(text.lines().filter_map(missing));
        let new: BTreeSet<_> = text.lines().filter_map(error).collect();
        for line in new {
            *errors.entry(line).or_default() += 1;
        }
    }
}

/// What one model used.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tokens {
    /// Without what came from or went into the cache.
    pub input: u64,
    pub output: u64,
    pub read: u64,
    pub write: u64,
}

impl Tokens {
    const NAMES: [&str; 4] = ["input", "output", "cache_read", "cache_write"];

    fn each(self) -> [u64; 4] {
        [self.input, self.output, self.read, self.write]
    }

    fn of([input, output, read, write]: [u64; 4]) -> Self {
        Self {
            input,
            output,
            read,
            write,
        }
    }

    pub fn plus(self, other: Self) -> Self {
        let (a, b) = (self.each(), other.each());
        Self::of(std::array::from_fn(|i| a[i].saturating_add(b[i])))
    }

    /// As one field of the log, such as `input=1 output=2 cache_read=3 cache_write=4`.
    pub fn write(self) -> String {
        let parts = Self::NAMES.iter().zip(self.each());
        let parts: Vec<_> = parts.map(|(name, n)| format!("{name}={n}")).collect();
        parts.join(" ")
    }

    /// A number that is missing counts as 0.
    pub fn parse(raw: &str) -> Self {
        let find = |name: &str| {
            let mut parts = raw.split(' ').filter_map(|p| p.split_once('='));
            let (_, n) = parts.find(|(key, _)| *key == name)?;
            n.parse().ok()
        };
        Self::of(Self::NAMES.map(|name| find(name).unwrap_or_default()))
    }
}

/// What each model used, first in the session itself and then in all its helpers together. Claude
/// Code keeps the files of helpers in a folder beside the session's own.
pub fn tokens(path: &Path) -> [BTreeMap<String, Tokens>; 2] {
    let mut sums = BTreeMap::new();
    for (model, more) in helpers(path).iter().flat_map(|p| used(p)) {
        let sum: &mut Tokens = sums.entry(model).or_default();
        *sum = sum.plus(more);
    }
    [used(path), sums]
}

/// The files of a session's helpers.
pub(crate) fn helpers(session: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut folders = vec![session.with_extension("").join("subagents")];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if entry.file_type().is_ok_and(|t| t.is_dir()) {
                folders.push(path);
            } else if path.extension().is_some_and(|e| e == "jsonl") {
                out.push(path);
            }
        }
    }
    out
}

fn used(path: &Path) -> BTreeMap<String, Tokens> {
    let mut out: BTreeMap<String, Tokens> = BTreeMap::new();
    let Ok(file) = File::open(path) else {
        return out;
    };
    if file.metadata().map_or(true, |m| m.len() > LARGEST) {
        return out;
    }
    // Claude Code repeats the numbers of an answer for each of its parts.
    let mut answers: HashMap<String, (String, Tokens)> = HashMap::new();
    // Codex names the model once per turn, and then counts up over the whole session.
    let (mut model, mut before) = (String::new(), Tokens::default());
    for line in BufReader::new(file).lines() {
        let Ok(line) = line else { break };
        if !["\"usage\"", "\"token_count\"", "\"turn_context\""]
            .iter()
            .any(|w| line.contains(w))
        {
            continue;
        }
        let Ok(line) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        let (message, payload) = (&line["message"], &line["payload"]);
        if let (Some(id), Some(name)) = (message["id"].as_str(), message["model"].as_str())
            && message["usage"].is_object()
        {
            let n = |key: &str| message["usage"][key].as_u64().unwrap_or_default();
            let tokens = Tokens {
                input: n("input_tokens"),
                output: n("output_tokens"),
                read: n("cache_read_input_tokens"),
                write: n("cache_creation_input_tokens"),
            };
            answers.insert(id.into(), (plain(name), tokens));
        } else if line["type"] == "turn_context" {
            model = plain(payload["model"].as_str().unwrap_or_default());
        } else if payload["type"] == "token_count" && payload["info"].is_object() {
            let total = &payload["info"]["total_token_usage"];
            let n = |key: &str| total[key].as_u64().unwrap_or_default();
            let (read, write) = (n("cached_input_tokens"), n("cache_write_input_tokens"));
            let now = Tokens {
                // Codex counts what came from or went into the cache as input too.
                input: n("input_tokens").saturating_sub(read + write),
                output: n("output_tokens"),
                read,
                write,
            };
            let (a, b) = (now.each(), before.each());
            let new = Tokens::of(std::array::from_fn(|i| a[i].saturating_sub(b[i])));
            before = now;
            let sum = out.entry(model.clone()).or_default();
            *sum = sum.plus(new);
        }
    }
    for (name, tokens) in answers.into_values() {
        let sum = out.entry(name).or_default();
        *sum = sum.plus(tokens);
    }
    // Claude Code writes some answers itself, and they cost nothing.
    out.retain(|_, tokens| *tokens != Tokens::default());
    out
}

/// The name of a model, as `provider/name@version` or shorter. An address with an account in it
/// stays out, because logs can be public.
fn plain(name: &str) -> String {
    let fine = |c: char| c.is_ascii_alphanumeric() || "-_.[]:@/".contains(c);
    let address = name.starts_with("arn:") || name.matches('/').count() > 1;
    // Dates have 8 digits, and the accounts of AWS and Google 12.
    let mut numbers = name.split(|c: char| !c.is_ascii_digit());
    let account = numbers.any(|n| n.len() > 9);
    match !name.is_empty() && name.len() < 80 && name.chars().all(fine) && !address && !account {
        true => name.into(),
        false => "unknown".into(),
    }
}

/// A command as one text. Older versions of Codex give a list of words.
pub(crate) fn shell(command: &Value) -> String {
    match command {
        // As in `["bash", "-lc", "cargo test"]`.
        Value::Array(words) if words.len() == 3 && words[1] == "-lc" => {
            words[2].as_str().unwrap_or_default().to_owned()
        }
        Value::Array(words) => {
            let words: Vec<_> = words.iter().filter_map(Value::as_str).collect();
            words.join(" ")
        }
        other => other.as_str().unwrap_or_default().to_owned(),
    }
}

/// Whether a command searches with Undercar, and does not only name such a command.
fn searches(command: &Value) -> bool {
    shell(command)
        .split(['|', ';', '&', '\n', '('])
        .any(|part| {
            let mut words = part.split_whitespace().skip_while(|w| w.contains('='));
            let program = words.next().unwrap_or_default().rsplit('/').next();
            program == Some("undercar") && words.next() == Some("search")
        })
}

/// How many results an answer of `undercar search` lists, and their files and codes.
fn results(found: &str) -> (usize, Vec<String>) {
    let (mut n, mut out) = (0, Vec::new());
    let mut lines = found.lines().peekable();
    while let Some(line) = lines.next() {
        let Some((number, rest)) = line.split_once(". ") else {
            continue;
        };
        if number.is_empty() || !number.chars().all(|c| c.is_ascii_digit()) {
            continue;
        }
        n += 1;
        let place = |text: &str| {
            let first = text.trim().split([' ', ':']).next().unwrap_or_default();
            // A shorter word could stand in any command.
            (first.len() > 3).then(|| first.to_owned())
        };
        out.extend(place(rest));
        // The file of a note is on the line below its code.
        let below = lines
            .peek()
            .filter(|l| l.starts_with("   ") && l.contains('/'));
        out.extend(below.and_then(|l| place(l)).filter(|p| p.contains('/')));
    }
    (n, out)
}

/// Which tool failed and how, in fixed words. The exit code of a command says little, because
/// `grep` fails without a match and a pipe hides failures, so it does not count.
fn failure(name: &Value, text: &str) -> Option<String> {
    let kinds = [
        ("timed out", "timed out"),
        ("has not been read", "file not read first"),
        ("modified since read", "file changed since it was read"),
        ("String to replace not found", "text to replace not found"),
        (
            "matches of the string to replace",
            "text to replace not unique",
        ),
        ("InputValidationError", "wrong input"),
        ("No such tool", "no such tool"),
        ("Unknown skill", "no such skill"),
        ("does not exist", "no such file"),
        ("exceeds maximum", "too large"),
        ("ermission", "not allowed"),
        ("doesn't want to", "stopped by the person"),
        ("hook error", "stopped by a hook"),
    ];
    // Only the start is the client's own message.
    let start = &text[..text.floor_char_boundary(400)];
    let kind = kinds.iter().find(|(words, _)| start.contains(words));
    // It never ran, because another one failed.
    if start.contains("Cancelled: parallel tool call") {
        return None;
    }
    let name = name.as_str().unwrap_or_default();
    if matches!(name, "Bash" | "PowerShell") {
        let own = text.starts_with("<tool_use_error>") || !text.starts_with("Exit code");
        let slow = start.contains("ommand timed out");
        return (own || slow).then(|| format!("{name}: {}", kind.map_or("other", |k| k.1)));
    }
    let plain = name.len() < 30 && name.chars().all(|c| c.is_ascii_alphanumeric());
    // The names of a person's connectors are theirs.
    let name = if plain { name } else { "a connector" };
    Some(format!("{name}: {}", kind.map_or("other", |k| k.1)))
}

/// Codex wraps some outputs in JSON, and both clients can split one into parts.
pub(crate) fn text(output: &Value) -> String {
    match output {
        Value::String(s) => match serde_json::from_str::<Value>(s) {
            Ok(inner) if inner["output"].is_string() => text(&inner["output"]),
            _ => s.clone(),
        },
        Value::Array(parts) => {
            let parts = parts.iter().filter_map(|p| p["text"].as_str());
            parts.collect::<Vec<_>>().join("\n")
        }
        _ => String::new(),
    }
}

/// The program that a shell did not find.
fn missing(line: &str) -> Option<String> {
    let line = line.trim();
    let name = match line.strip_suffix("command not found") {
        Some(start) => start.trim_end().strip_suffix(':')?,
        // As dash and zsh say it.
        None => match line.split_once("command not found: ") {
            Some((shell, name)) if shell.starts_with("zsh") => name,
            _ => return None,
        },
    };
    let name = name.rsplit(' ').next()?;
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_.+".contains(c);
    (!name.is_empty() && name.len() < 40 && name.chars().all(plain)).then(|| name.into())
}

/// A line that names one error, without its numbers, which differ from run to run.
fn error(line: &str) -> Option<String> {
    // These end every failed run and do not say what failed.
    const ENDS: [&str; 4] = [
        "error: could not compile",
        "error: test failed",
        "error: aborting",
        "error: process didn't",
    ];
    let line = line.trim();
    let first = line.split(' ').next().unwrap_or_default();
    let known = ["error:", "fatal:", "FAILED"].contains(&first)
        || first.starts_with("error[")
        || ["Error:", "Exception:"].iter().any(|e| first.ends_with(e))
        || line.starts_with("npm error ")
        || line.starts_with("test ") && line.ends_with("... FAILED");
    let known = known && first != line && !ENDS.iter().any(|e| line.starts_with(e));
    let words = line.chars().filter(|c| !c.is_ascii_digit());
    known.then(|| words.take(200).collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::fmt::Write;

    fn counted(lines: &[Value]) -> Option<Counts> {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("session.jsonl");
        let mut text = String::from("not JSON, tool_use\n");
        for line in lines {
            let _ = writeln!(text, "{line}");
        }
        std::fs::write(&path, text).unwrap();
        count(&path)
    }

    fn claude(id: &str, command: &str, output: &str) -> [Value; 2] {
        let call = json!({ "type": "tool_use", "id": id, "name": "Bash", "input": { "command": command } });
        let answer = json!({ "type": "tool_result", "tool_use_id": id, "content": [{ "type": "text", "text": output }] });
        [call, answer].map(|part| json!({ "message": { "content": [part] } }))
    }

    #[test]
    fn it_counts_what_cost_time() {
        let red = |n: u32| {
            format!("test pump::starts ... FAILED\nerror: test failed, to rerun pass {n}\n")
        };
        let mut lines: Vec<_> = (0..3)
            .flat_map(|n| claude(&n.to_string(), "cargo test", &red(n)))
            .collect();
        // The same answer again, as in a session that was continued.
        lines.push(lines[1].clone());
        lines.extend(claude("a", "cargo build", &"x".repeat(LONG + 1)));
        lines.extend(claude(
            "b",
            "typos",
            "bash: line 1: typos: command not found",
        ));
        lines.extend(claude("c", "ls ~/.cargo/registry/src/x/serde", "lib.rs"));
        let counts = counted(&lines).unwrap();
        let missing = BTreeSet::from(["typos".into()]);
        let expected = Counts {
            commands: 6,
            long: 1,
            built: 1,
            stuck: 1,
            libraries: 1,
            missing,
            ..Counts::default()
        };
        assert_eq!(counts, expected);
    }

    #[test]
    fn it_counts_what_became_of_a_search_and_which_calls_failed() {
        let found = "x files read\nsearch for \"pump\"\n\n1. WA-01-01-01-220-001 [current] Why?\n   undercar/01/WA-01-01-01-220-001-slow.md:7-9\n   7| 1. Text\n\n2. src/pump.rs:1-3\n    1| fn\n";
        let none = "x\nsearch for \"x\"\n\nno match. Use other words\n";
        let read = |id: &str, path: &str| json!({ "message": { "content": [{ "type": "tool_use", "id": id, "name": "Read", "input": { "file_path": path } }] } });
        let error = |id: &str, text: &str| json!({ "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "is_error": true, "content": text }] } });
        let mut lines = Vec::new();
        // Used, then not used and followed by one without a result.
        lines.extend(claude("1", "cd x && undercar search pump | head", found));
        lines.push(read("2", "/x/src/pump.rs"));
        lines.push(error(
            "2",
            "<tool_use_error>File does not exist.</tool_use_error>",
        ));
        lines.extend(claude("3", "/bin/undercar search pump", found));
        lines.push(read("4", "/x/src/valve.rs"));
        lines.extend(claude("5", "undercar search x", none));
        // Only names it, and fails as `grep` does without a match.
        lines.extend(claude("6", "echo 'undercar search'", found));
        lines.push(claude("7", "grep x y", "")[0].clone());
        lines.push(error("7", "Exit code 1"));
        let mail =
            json!({ "type": "tool_use", "id": "8", "name": "mcp__Secret__send", "input": {} });
        lines.push(json!({ "message": { "content": [mail] } }));
        lines.push(read("9", "/x/y"));
        lines.push(error(
            "9",
            "<tool_use_error>Cancelled: parallel tool call Bash(x) errored",
        ));
        // An answer that was cut is not one without a result.
        lines.extend(claude(
            "10",
            "undercar search y | head -3",
            "x\nsearch for \"y\"\n",
        ));
        lines.push(error("8", "Permission denied for hunter2"));
        let counts = counted(&lines).unwrap();
        let searches = [counts.searches, counts.opened, counts.again, counts.empty];
        assert_eq!((searches, counts.results), ([4, 1, 2, 1], 4));
        let failed = [("Read: no such file", 1), ("a connector: not allowed", 1)];
        assert_eq!(counts.failed, failed.map(|(k, n)| (k.into(), n)).into());
    }

    #[test]
    fn it_reads_codex_and_says_nothing_about_an_unknown_format() {
        let call = json!({ "payload": { "type": "function_call", "call_id": "1", "name": "exec_command", "arguments": "{\"cmd\":\"jq .\"}" } });
        let answer = json!({ "payload": { "type": "function_call_output", "call_id": "1", "output": "{\"output\":\"sh: jq: command not found\"}" } });
        let counts = counted(&[call, answer]).unwrap();
        assert_eq!((counts.commands, counts.missing.len()), (1, 1));
        assert_eq!(counted(&[json!({ "tool_use": "new" })]), None);
        assert_eq!(count(Path::new("/nowhere")), None);
    }

    #[test]
    fn it_adds_up_tokens_by_model_with_those_of_helpers_apart() {
        let folder = tempfile::tempdir().unwrap();
        let write = |at: &str, lines: &[Value]| {
            let path = folder.path().join(at);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            let lines: Vec<_> = lines.iter().map(ToString::to_string).collect();
            std::fs::write(&path, lines.join("\n")).unwrap();
            path
        };
        let answer = |id: &str, model: &str, n: u64| json!({ "message": { "id": id, "model": model, "usage": { "input_tokens": n, "output_tokens": n * 2, "cache_read_input_tokens": n * 3, "cache_creation_input_tokens": n * 4 } } });
        let of = |n: u64| Tokens::of([n, n * 2, n * 3, n * 4]);
        // One answer in two parts, one that the client wrote, and a name with an account.
        let own = write(
            "s.jsonl",
            &[
                answer("1", "opus", 1),
                answer("1", "opus", 1),
                answer("2", "opus", 10),
                answer("3", "<synthetic>", 0),
                answer("4", "arn:aws:bedrock:eu:123456:x", 5),
            ],
        );
        write("s/subagents/a.jsonl", &[answer("5", "haiku", 1)]);
        write("s/subagents/more/b.jsonl", &[answer("6", "haiku", 2)]);
        let [main, helpers] = tokens(&own);
        let expected = [("opus", of(11)), ("unknown", of(5))].map(|(m, t)| (m.into(), t));
        assert_eq!(main, BTreeMap::from(expected));
        assert_eq!(helpers, BTreeMap::from([("haiku".into(), of(3))]));
        assert_eq!(Tokens::parse(&of(7).write()), of(7));

        let turn = |model: &str| json!({ "type": "turn_context", "payload": { "model": model } });
        let total = |n: u64| json!({ "type": "event_msg", "payload": { "type": "token_count", "info": { "total_token_usage": { "input_tokens": n * 10, "cached_input_tokens": n * 3, "cache_write_input_tokens": n * 4, "output_tokens": n * 2 } } } });
        // The same total again adds nothing.
        let codex = write(
            "c.jsonl",
            &[turn("gpt-a"), total(1), total(1), turn("gpt-b"), total(3)],
        );
        let of = |n: u64| Tokens::of([n * 3, n * 2, n * 3, n * 4]);
        let expected = [("gpt-a", of(1)), ("gpt-b", of(2))].map(|(m, t)| (m.into(), t));
        assert_eq!(tokens(&codex)[0], BTreeMap::from(expected));
        assert!(tokens(Path::new("/nowhere"))[0].is_empty());

        for name in [
            "some-model-1[1m]",
            "us.anthropic.claude-sonnet-4-5-20250929-v1:0",
            "claude-sonnet-4-5@20250929",
            "anthropic/claude-sonnet-4.5",
        ] {
            assert_eq!(plain(name), name);
        }
        for name in [
            "arn:aws:bedrock:eu-west-1::x",
            "profile/123456789012",
            "projects/mine/models/x",
            "two words",
        ] {
            assert_eq!(plain(name), "unknown");
        }
    }
}
