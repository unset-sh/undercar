//! What a tool call is about to change in a file, so that the notes about that function come first.
//! The call holds the old and the new text, and the file on disk still has the old one.
use crate::{
    links::Lines,
    report::overlap,
    symbols::{self, Symbol},
};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

/// One place that a call changes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Change {
    /// These lines get another text or go away.
    Lines(Lines),
    /// New lines come right below the first of these. The second is the nearest line above that has
    /// less indentation than they have, or 0.
    Below(usize, usize),
}

impl Change {
    /// Whether it is in something with these lines. What is added between two functions is in
    /// neither, but without closing braces a function can grow at its end.
    pub(crate) fn within(self, lines: Lines) -> bool {
        match self {
            Self::Lines(own) => overlap(own, lines),
            Self::Below(line, _) if line < lines.1 => lines.0 <= line,
            Self::Below(line, above) => line == lines.1 && lines.0 <= above,
        }
    }
}

/// The old and the new text of each place that a call names in the file of this name.
fn places(input: &Value, is_file: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if input["file_path"].as_str().is_some_and(&is_file) {
        let more = input["edits"].as_array().into_iter().flatten();
        for edit in std::iter::once(input).chain(more) {
            if let (Some(old), Some(new)) =
                (edit["old_string"].as_str(), edit["new_string"].as_str())
            {
                out.push((old.replace("\r\n", "\n"), new.replace("\r\n", "\n")));
            }
        }
    }
    let patch = input["command"].as_str();
    let patch = patch.and_then(|c| c.split_once("*** Begin Patch"));
    let mut here = false;
    for line in patch.map_or("", |(_, p)| p).lines() {
        if let Some(mark) = line.strip_prefix("*** ") {
            // A new name can follow the line with the file, and the same file is meant.
            if !mark.starts_with("Move to: ") {
                let file = mark.strip_prefix("Update File: ");
                here = file.is_some_and(|f| is_file(f.trim()));
                out.push(Default::default());
            }
        } else if line.starts_with("@@") {
            out.push(Default::default());
        } else if here && let Some((old, new)) = out.last_mut() {
            let (kind, rest) = line.split_at_checked(1).unwrap_or((" ", ""));
            if kind != "+" {
                *old += rest;
                *old += "\n";
            }
            if kind != "-" {
                *new += rest;
                *new += "\n";
            }
        }
    }
    out.retain(|(old, new)| !old.is_empty() && old != new);
    out
}

fn indentation(line: &str) -> usize {
    line.len() - line.trim_start().len()
}

/// The nearest of these lines that has less indentation than the first new one, counted from 1.
fn above(lines: &[&str], new: &[&str]) -> usize {
    let filled = |l: &&&str| !l.trim().is_empty();
    let own = new.iter().find(filled).map_or(0, |l| indentation(l));
    if own == 0 {
        return 0;
    }
    let less = |l: &&str| filled(&l) && indentation(l) < own;
    lines.iter().rposition(less).map_or(0, |at| at + 1)
}

/// Where the lines differ, without the same ones before and after them that only say where it is.
fn changed(text: &str, lines: &[&str], breaks: &[usize], old: &str, new: &str) -> Vec<Change> {
    let (was, now): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let same = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
    let left = was.len().min(now.len()) - same;
    let ends = was.iter().rev().zip(now.iter().rev());
    let after = ends.take(left).take_while(|(a, b)| a == b).count();
    let at = |(at, _)| {
        let before = breaks.partition_point(|b| *b < at);
        let line = before + same;
        match same + after == was.len() {
            true => {
                let added = &now[same..now.len() - after];
                Change::Below(line, above(&lines[..line.min(lines.len())], added))
            }
            false => Change::Lines((line + 1, before + was.len() - after)),
        }
    };
    text.match_indices(old).map(at).collect()
}

/// The name of each function and type with those around it, such as `Tank.drain`, because two types
/// can have a function of the same name.
fn full_names(all: &[Symbol]) -> Vec<(String, Lines, bool)> {
    let mut around: Vec<usize> = Vec::new();
    let mut out: Vec<(String, Lines, bool)> = Vec::new();
    // They come in the order of their first lines.
    for (i, one) in all.iter().enumerate() {
        around.retain(|&o| all[o].lines.1 >= one.lines.1 && all[o].lines != one.lines);
        for &o in &around {
            out[o].2 = true;
        }
        let names = around.iter().map(|&o| all[o].name.as_str());
        let names: Vec<_> = names.chain([one.name.as_str()]).collect();
        out.push((names.join("."), one.lines, false));
        around.push(i);
    }
    out
}

/// The lines of each function and type, with one line for each that it holds, because those are
/// told by themselves. The number is where the line stands.
fn own_lines<'a>(
    lines: &[&'a str],
    all: &'a [(String, Lines, bool)],
) -> Vec<Vec<(usize, &'a str)>> {
    let mut out = Vec::new();
    for (i, (_, own, holds)) in all.iter().enumerate() {
        let mut mine = Vec::new();
        let mut next = own.0;
        let mut push = |from: usize, to: usize| {
            let part = lines.iter().enumerate().take(to).skip(from - 1);
            mine.extend(
                part.filter(|(_, l)| !l.trim().is_empty())
                    .map(|(n, l)| (n + 1, *l)),
            );
        };
        let mut held = Vec::new();
        let inner = all[i + 1..]
            .iter()
            .take_while(|(_, l, _)| *holds && l.0 <= own.1);
        for (name, inner, _) in inner {
            if inner.0 >= next && inner.1 <= own.1 {
                push(next, inner.0 - 1);
                held.push((own.0, name.as_str()));
                next = inner.1 + 1;
            }
        }
        push(next, own.1);
        mine.extend(held);
        out.push(mine);
    }
    out
}

/// Where a whole new text for a file differs from the old one, told by the functions, because one
/// new line at the top moves all others.
fn rewritten(path: &str, old: &[&str], all: &[(String, Lines, bool)], new: &str) -> Vec<Change> {
    let Some(Ok(now)) = symbols::symbols(path, new) else {
        return Vec::new();
    };
    let now = full_names(&now);
    let new: Vec<_> = new.lines().collect();
    let mut there: BTreeMap<&str, Vec<Vec<(usize, &str)>>> = BTreeMap::new();
    for ((name, ..), own) in now.iter().zip(own_lines(&new, &now)) {
        there.entry(name).or_default().push(own);
    }
    let mut out = Vec::new();
    for ((name, lines, holds), own) in all.iter().zip(own_lines(old, all)) {
        let others = there.get(name.as_str()).map_or(&[][..], Vec::as_slice);
        if others
            .iter()
            .any(|o| o.len() == own.len() && o.iter().zip(&own).all(|(a, b)| a.1 == b.1))
        {
            continue;
        }
        // Only its own lines differ, not what it holds.
        let first = others.first().map_or(0, |o| {
            o.iter().zip(&own).take_while(|(a, b)| a.1 == b.1).count()
        });
        let at = own.get(first).map_or(lines.0, |(n, _)| *n);
        out.push(Change::Lines(if *holds { (at, at) } else { *lines }));
    }
    out
}

/// The innermost functions and types that a call is about to change in a file, and the places.
pub(crate) fn functions(
    path: &str,
    text: &str,
    input: &Value,
    is_file: impl Fn(&str) -> bool,
) -> (BTreeSet<String>, BTreeSet<Change>) {
    let none = Default::default();
    let mut text = text.replace("\r\n", "\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let places = places(input, &is_file);
    let whole = input["file_path"].as_str().is_some_and(&is_file);
    let whole = whole.then(|| input["content"].as_str()).flatten();
    // Serena names the function instead of its text.
    let body = input["relative_path"].as_str().is_some_and(&is_file) && input["body"].is_string();
    let named = input["name_path"].as_str().filter(|_| body);
    if places.is_empty() && whole.is_none() && named.is_none() {
        return none;
    }
    let Some(Ok(all)) = symbols::symbols(path, &text) else {
        return none;
    };
    let all = full_names(&all);
    let breaks: Vec<_> = text.match_indices('\n').map(|(at, _)| at).collect();
    let lines: Vec<_> = text.lines().collect();
    let mut changes: BTreeSet<Change> = BTreeSet::new();
    for (old, new) in places {
        changes.extend(changed(&text, &lines, &breaks, &old, &new));
    }
    if let Some(new) = whole {
        changes.extend(rewritten(path, &lines, &all, &new.replace("\r\n", "\n")));
    }
    if let Some(name) = named {
        // It gives the `impl` of a Rust function, which has no name of its own here.
        let parts = name
            .split('/')
            .filter(|p| !p.is_empty() && !p.starts_with("impl ") && !p.starts_with("impl<"));
        let name = parts.collect::<Vec<_>>().join(".");
        let own = |full: &str| full == name || full.ends_with(&format!(".{name}"));
        let own = all.iter().filter(|(full, ..)| own(full));
        changes.extend(own.map(|(_, lines, _)| Change::Lines(*lines)));
    }
    let mut names = BTreeSet::new();
    for change in &changes {
        let hit: Vec<_> = all.iter().filter(|(_, l, _)| change.within(*l)).collect();
        for (name, lines, holds) in &hit {
            // Whoever changes a method does not change all of its type.
            let around = *holds && hit.iter().any(|(_, other, _)| {
                let inside = lines.0 <= other.0 && other.1 <= lines.1 && other != lines;
                inside
                    && !matches!(change, Change::Lines(own) if own.0 < other.0 || other.1 < own.1)
            });
            if !around {
                names.insert(name.clone());
            }
        }
    }
    (names, changes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = "use x;\n\nfn one() {\n    a();\n}\n\nstruct S;\n\nimpl S {\n    fn two() {\n        b();\n    }\n\n    fn three() {\n        b();\n    }\n}\n";

    fn found_in(path: &str, text: &str, input: Value) -> Vec<String> {
        let (names, _) = functions(path, text, &input, |f| f == path);
        names.into_iter().collect()
    }

    fn found(input: Value) -> Vec<String> {
        found_in("a.rs", TEXT, input)
    }

    fn edit(old: &str, new: &str) -> Vec<String> {
        found(json!({ "file_path": "a.rs", "old_string": old, "new_string": new }))
    }

    #[test]
    fn an_edit_is_in_the_function_whose_lines_differ() {
        assert_eq!(edit("a();", "c();"), ["one"]);
        assert_eq!(edit("        b();", "        c();"), ["three", "two"]);
        // The lines around it only say where it is.
        let old = "    a();\n}\n\nstruct S;\n\nimpl S {\n    fn two() {\n        b();";
        assert_eq!(edit(old, &old.replace("a();", "c();")), ["one"]);
        assert_eq!(edit(old, &old.replace("b();", "c();")), ["two"]);
        assert_eq!(edit("    a();\n}", "    a();\n    c();\n}"), ["one"]);
        assert!(edit("use x;", "use y;").is_empty());
        assert!(edit("not there", "c();").is_empty());
        assert!(edit("", "c();").is_empty());
        let other = json!({ "file_path": "b.rs", "old_string": "a();", "new_string": "c();" });
        assert!(found(other).is_empty());
        let two = json!({ "file_path": "a.rs", "edits": [
            { "old_string": "a();", "new_string": "c();" },
            { "old_string": "fn three() {", "new_string": "fn four() {" }
        ] });
        assert_eq!(found(two), ["one", "three"]);
    }

    #[test]
    fn a_patch_names_the_functions_of_each_hunk() {
        let patch = |body: &str| json!({ "command": format!("apply_patch <<'E'\n*** Begin Patch\n{body}\n*** End Patch\nE") });
        let body = "*** Update File: b.rs\n@@\n-    a();\n+    c();\n*** Update File: a.rs\n@@ fn three\n     fn three() {\n-        b();\n+        c();\n     }";
        assert_eq!(found(patch(body)), ["three"]);
        let body = "*** Update File: a.rs\n*** Move to: c.rs\n@@\n fn one() {\n+    c();\n     a();\n@@\n     fn two() {\n         b();\n+        c();";
        assert_eq!(found(patch(body)), ["one", "two"]);
    }

    #[test]
    fn equal_names_and_places_between_functions_are_told_apart() {
        let text = "class A:\n    x = 1\n    def go(self):\n        a()\n\nclass B:\n    def go(self):\n        b()\n";
        let edit = |old: &str, new: &str| {
            let input = json!({ "file_path": "a.py", "old_string": old, "new_string": new });
            found_in("a.py", text, input)
        };
        assert_eq!(edit("a()", "c()"), ["A.go"]);
        assert_eq!(edit("b()", "c()"), ["B.go"]);
        assert_eq!(edit("x = 1", "x = 2"), ["A"]);
        // What is new before a function does not change it.
        let new = "fn new() {}\n\nfn one() {";
        let input = json!({ "file_path": "a.rs", "old_string": "fn one() {", "new_string": new });
        assert!(found(input).is_empty());
    }

    #[test]
    fn line_ends_do_not_matter() {
        let text = TEXT.replace('\n', "\r\n");
        let input = json!({ "file_path": "a.rs", "old_string": "fn one() {\n    a();", "new_string": "fn one() {\n    c();" });
        assert_eq!(found_in("a.rs", &text, input), ["one"]);
        let patch = "*** Begin Patch\n*** Update File: a.rs\n@@\n-fn last() {}\n+fn last() { a() }\n*** End Patch";
        let input = json!({ "command": patch });
        assert_eq!(
            found_in("a.rs", "fn first() {}\nfn last() {}", input),
            ["last"]
        );
    }

    #[test]
    fn a_whole_new_text_and_a_named_function_count_too() {
        let new = format!("use y;\n\n{}", TEXT.replace("a();", "c();"));
        let input = json!({ "file_path": "a.rs", "content": new });
        assert_eq!(found(input), ["one"]);
        let input = json!({ "relative_path": "a.py", "name_path": "B/go", "body": "x" });
        let text = "class A:\n    def go(self):\n        a()\n\nclass B:\n    def go(self):\n        b()\n";
        assert_eq!(found_in("a.py", text, input), ["B.go"]);
        let input = json!({ "relative_path": "a.rs", "name_path": "impl S/two", "body": "x" });
        assert_eq!(found(input), ["two"]);
    }

    #[test]
    fn a_function_without_a_closing_brace_grows_at_its_end() {
        let text = "class A:\n    def go(self):\n        a()\n\nclass B:\n    def go(self):\n        b()\n";
        let edit = |old: &str, new: &str| {
            let input = json!({ "file_path": "a.py", "old_string": old, "new_string": new });
            found_in("a.py", text, input)
        };
        assert_eq!(edit("        a()", "        a()\n        c()"), ["A.go"]);
        assert_eq!(edit("b()\n", "b()\n\n        c()\n"), ["B.go"]);
        assert_eq!(edit("b()", "b()\n\n    def new(self):\n        c()"), ["B"]);
        assert!(edit("b()", "b()\n\ndef new():\n    c()").is_empty());
    }

    #[test]
    fn a_whole_new_text_changes_the_own_lines_of_what_holds_others() {
        let write = |path: &str, old: &str, new: &str| {
            let input = json!({ "file_path": path, "content": new });
            found_in(path, old, input)
        };
        let text = "class A:\n    x = 1\n\n    def go(self):\n        a()\n\nclass B:\n    def go(self):\n        b()\n";
        assert!(write("a.py", text, &format!("import x\n\n{text}")).is_empty());
        assert_eq!(write("a.py", text, &text.replace("x = 1", "x = 2")), ["A"]);
        assert_eq!(write("a.py", text, &text.replace("b()", "c()")), ["B.go"]);
        let new = format!("{text}\n    def new(self):\n        c()\n");
        assert_eq!(write("a.py", text, &new), ["B"]);
        let text = "function App() {\n  const onClick = () => {\n    go();\n  };\n  return render(0);\n}\n";
        assert_eq!(
            write("a.js", text, &text.replace("render(0)", "render(1)")),
            ["App"]
        );
    }
}
