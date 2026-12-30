//! Which functions a tool call is about to change, so that the notes about them come first. The
//! call holds the old and the new text, and the file on disk still has the old one.
use crate::{links::Lines, symbols};
use serde_json::Value;

/// The old and the new text of each place that a call changes in the file of this name.
fn places(input: &Value, is_file: impl Fn(&str) -> bool) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if input["file_path"].as_str().is_some_and(&is_file) {
        let more = input["edits"].as_array().into_iter().flatten();
        for edit in std::iter::once(input).chain(more) {
            if let (Some(old), Some(new)) =
                (edit["old_string"].as_str(), edit["new_string"].as_str())
            {
                out.push((old.to_owned(), new.to_owned()));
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

/// The lines that differ, without the same ones before and after them that only say where it is.
fn changed(text: &str, old: &str, new: &str) -> Vec<Lines> {
    let (was, now): (Vec<_>, Vec<_>) = (old.lines().collect(), new.lines().collect());
    let same = was.iter().zip(&now).take_while(|(a, b)| a == b).count();
    let left = was.len().min(now.len()) - same;
    let ends = was.iter().rev().zip(now.iter().rev());
    let after = ends.take(left).take_while(|(a, b)| a == b).count();
    let mut out = Vec::new();
    for (at, _) in text.match_indices(old) {
        let first = text[..at].matches('\n').count() + 1;
        let last = (was.len() - after).max(same + 1).min(was.len());
        // Where lines are only added, the one before them says in which function.
        let from = match same + after >= was.len() {
            true => same.max(1),
            false => same + 1,
        };
        out.push((first + from - 1, first + last.max(from) - 1));
    }
    out
}

/// The innermost functions and types that a call is about to change in a file, with their lines.
pub(crate) fn names(
    path: &str,
    text: &str,
    input: &Value,
    is_file: impl Fn(&str) -> bool,
) -> Vec<(String, Lines)> {
    let places = places(input, is_file);
    if places.is_empty() {
        return Vec::new();
    }
    let Some(Ok(all)) = symbols::symbols(path, text) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (old, new) in places {
        for (first, last) in changed(text, &old, &new) {
            let hit = all
                .iter()
                .filter(|s| s.lines.0 <= last && first <= s.lines.1);
            let hit: Vec<_> = hit.collect();
            for one in &hit {
                // Whoever changes a method does not change all of its type.
                let around = hit.iter().any(|other| {
                    let (a, b) = (one.lines, other.lines);
                    a != b && a.0 <= b.0 && b.1 <= a.1 && b.0 <= first && last <= b.1
                });
                let found = (one.name.clone(), one.lines);
                if !around && !out.contains(&found) {
                    out.push(found);
                }
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    const TEXT: &str = "use x;\n\nfn one() {\n    a();\n}\n\nstruct S;\n\nimpl S {\n    fn two() {\n        b();\n    }\n\n    fn three() {\n        b();\n    }\n}\n";

    fn found(input: Value) -> Vec<String> {
        let all = names("a.rs", TEXT, &input, |f| f == "a.rs");
        all.into_iter().map(|(name, _)| name).collect()
    }

    fn edit(old: &str, new: &str) -> Vec<String> {
        found(json!({ "file_path": "a.rs", "old_string": old, "new_string": new }))
    }

    #[test]
    fn an_edit_is_in_the_function_whose_lines_differ() {
        assert_eq!(edit("a();", "c();"), ["one"]);
        assert_eq!(edit("        b();", "        c();"), ["two", "three"]);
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
}
