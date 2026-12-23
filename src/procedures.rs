//! Which runbooks a session followed and which skills it loaded, from the client's own files.
//! Only paths of runbooks and skills in this repository leave this module, never a command.
use crate::{
    client,
    codes::Code,
    links::Source,
    report::{Role, role},
    snapshot::Snapshot,
};
use serde_json::Value;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs::{self, File},
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
};

/// How Claude Code begins the text of a skill, for an agent and for a person who typed its name.
const LOADED: &str = "Base directory for this skill: ";
const SCRIPTS: [&str; 10] = [
    ".py", ".sh", ".bash", ".js", ".mjs", ".cjs", ".ts", ".rb", ".pl", ".ps1",
];
/// Words that can come before a program.
const BEFORE: [&str; 14] = [
    "env", "nohup", "time", "timeout", "sudo", "exec", "command", "uv", "run", "then", "do", "if",
    "!", "{",
];

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// Scripts that commands ran, as they were written there.
    pub scripts: BTreeSet<String>,
    /// Folders of the skills that were loaded.
    pub skills: BTreeSet<PathBuf>,
}

/// Reads the file of a session and those of its helpers.
pub fn read(session: &Path) -> Found {
    let mut out = Found::default();
    for path in client::helpers(session).iter().map(PathBuf::as_path) {
        out.add(path);
    }
    out.add(session);
    out
}

impl Found {
    fn add(&mut self, path: &Path) {
        let Ok(file) = File::open(path) else { return };
        if file.metadata().map_or(true, |m| m.len() > client::LARGEST) {
            return;
        }
        // Calls without an answer yet, because one that was not allowed did not run.
        let mut asked: HashMap<String, BTreeSet<String>> = HashMap::new();
        for line in BufReader::new(file).lines() {
            let Ok(line) = line else { break };
            // Most lines are something else, and are not worth parsing.
            let runs = line.contains("\"tool_use\"") || line.contains("_call\"");
            let runs = runs && SCRIPTS.iter().any(|s| line.contains(s));
            let answers = !asked.is_empty() && line.contains("\"tool_result\"");
            if !runs && !answers && !line.contains(LOADED) {
                continue;
            }
            let Ok(line) = serde_json::from_str::<Value>(&line) else {
                continue;
            };
            let payload = &line["payload"];
            let kind = payload["type"].as_str().unwrap_or_default();
            if matches!(kind, "function_call" | "custom_tool_call") {
                let raw = payload["arguments"].as_str().unwrap_or_default();
                let input = serde_json::from_str(raw).unwrap_or_default();
                self.scripts.extend(called(&input));
            }
            let parts = line["message"]["content"].as_array();
            for part in parts.into_iter().flatten() {
                if part["type"] == "tool_use" {
                    asked.insert(part["id"].to_string(), called(&part["input"]));
                } else if let Some(ran) = asked.remove(&part["tool_use_id"].to_string()) {
                    // A command that ran and failed begins its answer so.
                    let answer = client::text(&part["content"]);
                    if part["is_error"] != true || answer.starts_with("Exit code") {
                        self.scripts.extend(ran);
                    }
                }
                // Only the client marks a line so. Anyone can quote the words.
                let folder = part["text"].as_str().filter(|_| line["isMeta"] == true);
                let folder = folder.and_then(|t| t.strip_prefix(LOADED));
                let folder = folder.and_then(|t| t.lines().next());
                self.skills.extend(folder.map(PathBuf::from));
            }
        }
    }
}

fn called(input: &Value) -> BTreeSet<String> {
    let command = ["command", "cmd"].iter().map(|k| &input[*k]);
    let command = command.into_iter().find(|c| !c.is_null());
    command.map_or_else(BTreeSet::new, |c| scripts(&client::shell(c)))
}

/// The simple commands in a longer one. Quoted text stays whole, except for a command in it, as in
/// `"$(cat x)"`. Left out are comments and the text after `<<`, which is data and can be a script.
fn parts(command: &str) -> Vec<String> {
    let command = command.replace("\\\n", " ");
    let (mut out, mut quote, mut last) = (vec![String::new()], None, ' ');
    let mut end = None;
    let mut rest = command.as_str();
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        let splits = match quote {
            None => "|;&\n()".contains(c),
            Some(q) => q == '"' && "()".contains(c),
        };
        if quote.is_none() && c == '#' && last.is_whitespace() {
            rest = rest.find('\n').map_or("", |at| &rest[at..]);
        } else if splits {
            out.push(String::new());
        } else if let Some(part) = out.last_mut() {
            part.push(c);
        }
        if quote.is_none() && c == '<' && last == '<' {
            let word = rest.trim_start_matches(['-', ' ', '\'', '"', '\\']);
            let word = word
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .next();
            // A number is moved by bits and starts no text.
            let word = word.filter(|w| w.starts_with(|c: char| c.is_alphabetic() || c == '_'));
            end = word.map(str::to_owned).or(end);
        }
        if quote.is_none()
            && c == '\n'
            && let Some(end) = end.take()
        {
            while !rest.is_empty() {
                let (line, below) = rest.split_once('\n').unwrap_or((rest, ""));
                rest = below;
                if line.trim() == end {
                    break;
                }
            }
        }
        let plain = last == '\\' && quote != Some('\'');
        if quote == Some(c) && !plain {
            quote = None;
        } else if quote.is_none() && "'\"".contains(c) && !plain {
            quote = Some(c);
        }
        last = c;
    }
    out
}

/// The scripts that a command runs. One that it only reads or writes does not count.
fn scripts(command: &str) -> BTreeSet<String> {
    parts(command).iter().flat_map(|p| of_part(p)).collect()
}

fn of_part(part: &str) -> BTreeSet<String> {
    let is_script = |w: &str| SCRIPTS.iter().any(|s| w.ends_with(s));
    let words = part.split_whitespace();
    // Output can go to a file without a space before it.
    let words = words.map(|w| w.split(['<', '>']).next().unwrap_or_default());
    let words = words.map(|w| w.trim_matches(['"', '\'', '`']));
    let mut words = words.skip_while(|w| {
        BEFORE.contains(w)
            || w.is_empty()
            || w.contains('=')
            || w.starts_with(|c: char| c == '-' || c.is_ascii_digit())
    });
    let Some(first) = words.next() else {
        return BTreeSet::new();
    };
    let program = first.rsplit(['/', '\\']).next().unwrap_or(first);
    let shell = matches!(program, "sh" | "bash" | "zsh");
    let runs = shell
        || program.starts_with("python")
        || matches!(program, "node" | "bun" | "deno" | "ruby" | "perl" | "pwsh");
    let mut found = Some(first);
    if runs && !is_script(program) {
        found = None;
        let mut option = false;
        for word in words {
            if matches!(word, "-c" | "-lc") && shell {
                let inner = part.split_once(word).map_or("", |(_, rest)| rest.trim());
                return scripts(inner.trim_matches(['"', '\'']));
            }
            if matches!(word, "-c" | "-m" | "-e") {
                break;
            }
            if is_script(word) {
                found = Some(word);
                break;
            }
            // One word after an option can be its value, as in `-W ignore`.
            let value = option || word == "run";
            option = word.starts_with('-');
            if !option && !value {
                break;
            }
        }
    }
    let found = found.map(|w| w.trim_start_matches("./"));
    found
        .filter(|w| is_script(w))
        .map(str::to_owned)
        .into_iter()
        .collect()
}

/// Whether two names can mean the same script, seen from different folders.
fn same(a: &str, b: &str) -> bool {
    Path::new(a).ends_with(b) || Path::new(b).ends_with(a)
}

/// The scripts that the shell examples of a note run.
fn examples(note: &str) -> BTreeSet<String> {
    let (mut out, mut block) = (BTreeSet::new(), None::<String>);
    for line in note.lines() {
        let fence = line.trim_start().strip_prefix("```");
        match (&mut block, fence) {
            (Some(text), Some(_)) => {
                out.extend(scripts(text));
                block = None;
            }
            (Some(text), None) => {
                let line = line.trim_start();
                *text += line.strip_prefix("$ ").unwrap_or(line);
                text.push('\n');
            }
            (None, Some(name)) if matches!(name.trim(), "sh" | "bash" | "shell" | "console") => {
                block = Some(String::new());
            }
            // Another kind of block: its lines are read like text, and its end opens nothing.
            _ => {}
        }
    }
    out
}

/// The current runbooks that say to run one of these scripts, if no other runbook says so too.
/// Ordinary commands such as `cargo test` do not count, because agents run them anyway.
pub fn followed(files: &Snapshot, scripts: &BTreeSet<String>) -> Vec<String> {
    let runbook = |p: &str| Code::of_file(p).is_some_and(|c| c.kind == "110");
    let notes = files
        .texts()
        .filter(|(p, _)| runbook(p) && role(files, p) == Role::Note);
    let own: BTreeMap<_, _> = notes.map(|(path, text)| (path, examples(text))).collect();
    let mut out = BTreeSet::new();
    for script in scripts {
        let mut names = own
            .iter()
            .filter(|(_, own)| own.iter().any(|o| same(o, script)));
        if let (Some((path, _)), None) = (names.next(), names.next()) {
            out.insert((*path).to_owned());
        }
    }
    out.into_iter().collect()
}

/// The path of a skill's text, if it belongs to the repository at `root`. A person's own skills
/// and those of plugins are theirs to name.
pub fn skill(folder: &Path, root: &Path) -> Option<String> {
    // Clients find skills through links in folders of their own.
    let path = fs::canonicalize(folder.join("SKILL.md")).ok()?;
    let path = path.strip_prefix(root).ok()?;
    Some(path.to_string_lossy().replace('\\', "/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn runs(command: &str) -> Vec<String> {
        scripts(command).into_iter().collect()
    }

    #[test]
    fn a_script_counts_only_where_it_runs() {
        for command in [
            "python3 stand-in.py \"$PWD/x.rs\" &",
            "cd a && A=1 nohup /usr/bin/python3.12 -u ./stand-in.py",
            "timeout 60 python3 'stand-in.py'",
            "./stand-in.py --fast",
            "cat > stand-in.py <<'EOF'\nimport json\npython3 other.py\nEOF\npython3 stand-in.py",
            "python3 \\\n  stand-in.py",
            "# don't wait\npython3 stand-in.py",
            "echo \"$(python3 stand-in.py)\"",
            "echo \"use << here\"\npython3 stand-in.py",
            "bash -lc \"cd a; python3 stand-in.py\"",
            "uv run stand-in.py",
            "sudo -E python3 -W ignore stand-in.py>out.log",
        ] {
            assert_eq!(runs(command), ["stand-in.py"], "{command}");
        }
        for command in [
            "cat stand-in.py",
            "grep -n x stand-in.py | head",
            "git add stand-in.py",
            "python3 -c 'print(1)' stand-in.py",
            "python3 -m pytest stand-in.py",
            "bun test stand-in.ts",
            "python3 - <<E\npython3 stand-in.py\nE",
            "cargo test",
            "git commit -m 'a; python3 stand-in.py'",
            "# don't; python3 stand-in.py",
            "git commit -m \"say \\\"hi\\\"; python3 stand-in.py\"",
            "make x > stand-in.sh",
        ] {
            assert!(runs(command).is_empty(), "{command}");
        }
        assert_eq!(runs("echo $((1<<2))\nsh a.sh; sh b.sh"), ["a.sh", "b.sh"]);
    }

    #[test]
    fn a_name_fits_from_another_folder_but_not_in_one() {
        assert!(same("scripts/a.sh", "a.sh"));
        assert!(same("a.sh", "/tmp/x/a.sh"));
        assert!(!same("scripts/a.sh", "tools/a.sh"));
        assert!(!same("a.sh", "extra-a.sh"));
    }

    #[test]
    fn only_shell_examples_of_a_note_name_its_scripts() {
        let note = "Not `sh prose.sh`.\n```python\npython3 no.py\n```\n1. Run:\n   ```sh\n   sh yes.sh\n   ```\n```\nsh plain.sh\n```\n```console\n$ sh typed.sh\n```\n";
        let found: Vec<_> = examples(note).into_iter().collect();
        assert_eq!(found, ["typed.sh", "yes.sh"]);
    }

    /// Codex's form was written from memory, as in client.rs.
    #[test]
    fn a_call_counts_once_it_ran_in_both_clients() {
        use serde_json::json;
        let call = |id: &str, script: &str| json!({ "message": { "content": [{ "type": "tool_use", "id": id, "input": { "command": format!("sh {script}") } }] } });
        let answer = |id: &str, text: &str| json!({ "message": { "content": [{ "type": "tool_result", "tool_use_id": id, "is_error": true, "content": text }] } });
        let codex = json!({ "cmd": ["bash", "-lc", "sh codex.sh"] }).to_string();
        let lines = [
            call("1", "failed.sh"),
            call("2", "denied.sh"),
            answer("1", "Exit code 1"),
            answer("2", "Permission to use Bash was denied"),
            json!({ "payload": { "type": "function_call", "arguments": codex } }),
        ];
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("session.jsonl");
        fs::write(&path, lines.map(|l| l.to_string()).join("\n")).unwrap();
        let found: Vec<_> = read(&path).scripts.into_iter().collect();
        assert_eq!(found, ["codex.sh", "failed.sh"]);
    }
}
