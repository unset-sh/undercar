//! Finds functions and types in source files with tree-sitter. No model and no guessing.
use crate::Result;
use std::{cell::RefCell, collections::HashMap, rc::Rc};
use tree_sitter_tags::{TagsConfiguration, TagsContext};

#[derive(Debug, PartialEq)]
pub struct Symbol {
    pub name: String,
    /// `function`, `class` or another word from the language's own tag query.
    pub kind: String,
    /// First and last line, counted from 1.
    pub lines: (usize, usize),
}

/// The grammar's own query leaves these out.
const RUST_MORE: &str = "
(const_item name: (identifier) @name) @definition.constant
(static_item name: (identifier) @name) @definition.constant
(call_expression function: (scoped_identifier name: (identifier) @name)) @reference.call
";

thread_local! {
    /// Building a query takes longer than reading a file with it.
    static LANGUAGES: RefCell<HashMap<String, Rc<TagsConfiguration>>> = RefCell::default();
}

fn language(path: &str) -> Option<Result<Rc<TagsConfiguration>>> {
    let ending = path.rsplit_once('.')?.1;
    if let Some(known) = LANGUAGES.with_borrow(|all| all.get(ending).cloned()) {
        return Some(Ok(known));
    }
    let new = build(ending)?.map(Rc::new);
    if let Ok(new) = &new {
        LANGUAGES.with_borrow_mut(|all| all.insert(ending.to_owned(), new.clone()));
    }
    Some(new)
}

/// The grammar alone, which takes no time to get.
pub(crate) fn grammar(path: &str) -> Option<tree_sitter::Language> {
    Some(match path.rsplit_once('.')?.1 {
        "rs" => tree_sitter_rust::LANGUAGE.into(),
        "py" => tree_sitter_python::LANGUAGE.into(),
        "js" | "jsx" | "mjs" | "cjs" => tree_sitter_javascript::LANGUAGE.into(),
        "ts" | "mts" | "cts" => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
        "tsx" => tree_sitter_typescript::LANGUAGE_TSX.into(),
        _ => return None,
    })
}

fn build(ending: &str) -> Option<Result<TagsConfiguration>> {
    use tree_sitter_typescript as ts;
    let (language, query) = match ending {
        "rs" => (
            tree_sitter_rust::LANGUAGE.into(),
            [tree_sitter_rust::TAGS_QUERY, RUST_MORE],
        ),
        "py" => (
            tree_sitter_python::LANGUAGE.into(),
            [tree_sitter_python::TAGS_QUERY, ""],
        ),
        "js" | "jsx" | "mjs" | "cjs" => (
            tree_sitter_javascript::LANGUAGE.into(),
            [tree_sitter_javascript::TAGS_QUERY, ""],
        ),
        // The TypeScript query only covers what JavaScript does not have.
        "ts" | "mts" | "cts" => (
            ts::LANGUAGE_TYPESCRIPT.into(),
            [tree_sitter_javascript::TAGS_QUERY, ts::TAGS_QUERY],
        ),
        "tsx" => (
            ts::LANGUAGE_TSX.into(),
            [tree_sitter_javascript::TAGS_QUERY, ts::TAGS_QUERY],
        ),
        _ => return None,
    };
    Some(TagsConfiguration::new(language, &query.join("\n"), "").map_err(Into::into))
}

/// A place where code calls or names something.
#[derive(Debug, PartialEq)]
pub struct Use {
    pub name: String,
    pub line: usize,
    /// What stands before a dot or `::`. Empty if that is no plain word, such as `f().name`.
    pub of: Option<String>,
}

/// The word before a name, if a dot or `::` connects them.
fn owner(before: &str) -> Option<String> {
    let before = before.trim_end();
    let rest = before
        .strip_suffix("::")
        .or_else(|| before.strip_suffix("?."))
        .or_else(|| before.strip_suffix('.'))?;
    let word = |c: char| c.is_alphanumeric() || c == '_';
    let start = rest.trim_end().trim_end_matches(word).len();
    Some(rest[start..].trim_end().to_owned())
}

/// The definitions in a file, in order. `None` if the language is not supported.
pub fn symbols(path: &str, text: &str) -> Option<Result<Vec<Symbol>>> {
    Some(names(path, text)?.map(|(found, _)| found))
}

/// The definitions in a file and the names it uses, both in order.
#[allow(clippy::type_complexity)]
pub fn names(path: &str, text: &str) -> Option<Result<(Vec<Symbol>, Vec<Use>)>> {
    Some(language(path)?.and_then(|config| {
        let mut context = TagsContext::new();
        let (tags, _) = context.generate_tags(&config, text.as_bytes(), None)?;
        let (mut out, mut uses) = (Vec::new(), Vec::new());
        let breaks: Vec<_> = text.match_indices('\n').map(|(at, _)| at).collect();
        let line = |at: usize| breaks.partition_point(|b| *b < at) + 1;
        for tag in tags {
            let tag = tag?;
            let name = text[tag.name_range.clone()].to_owned();
            if tag.is_definition {
                out.push(Symbol {
                    name,
                    kind: config.syntax_type_name(tag.syntax_type_id).to_owned(),
                    lines: (line(tag.range.start), line(tag.range.end.max(1) - 1)),
                });
            } else if matches!(
                config.syntax_type_name(tag.syntax_type_id),
                "call" | "class"
            ) {
                let line = line(tag.name_range.start);
                let of = owner(&text[..tag.name_range.start]);
                uses.push(Use { name, line, of });
            }
        }
        out.sort_by(|a, b| (a.lines, &a.name, &a.kind).cmp(&(b.lines, &b.name, &b.kind)));
        // One method can match both the function and the method pattern.
        out.dedup_by(|a, b| a.lines == b.lines && a.name == b.name);
        Ok((out, uses))
    }))
}

/// Whether a path is a test. A folder named only `test` can be part of a product, such as
/// django/test.
pub(crate) fn is_test(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let stem = name.split('.').next().unwrap_or(name);
    folder.split('/').any(|f| {
        // Names such as test-support and test_utils hold helpers of tests.
        let mut parts = f.split(['-', '_', '.']);
        matches!(f, "tests" | "__tests__")
            || f.contains(['-', '_']) && parts.any(|p| matches!(p, "test" | "tests" | "testing"))
    }) || path.starts_with("test/")
        || stem.starts_with("test_")
        || stem.ends_with("_test")
        || matches!(stem, "tests" | "conftest")
        || name.contains(".test.")
        || name.contains(".spec.")
}

/// Whether a file surely belongs to tests. A folder such as `test-runner` can hold the program.
pub(crate) fn surely_test(path: &str) -> bool {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let folders = folder
        .split('/')
        .filter(|f| !f.contains(['-', '_']) || *f == "__tests__");
    let mut path: String = folders.map(|f| format!("{f}/")).collect();
    path += name;
    is_test(&path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_definitions_in_every_supported_language() {
        for (path, text, names) in [
            (
                "a.rs",
                "const A: u8 = 1;\nfn b() {\n}\nstruct C;\nimpl C { fn d() {} }\n",
                "A b C d",
            ),
            ("a.py", "class A:\n    def b(self):\n        pass\n", "A b"),
            ("a.js", "function a() {}\nconst b = () => 1;\n", "a b"),
            (
                "a.ts",
                "interface A {}\nexport function b(): void {}\n",
                "A b",
            ),
            ("a.tsx", "export function A() { return <p/>; }\n", "A"),
        ] {
            let found = symbols(path, text).unwrap().unwrap();
            let found: Vec<_> = found.iter().map(|s| s.name.as_str()).collect();
            assert_eq!(found.join(" "), names, "{path}");
        }
        assert!(symbols("a.md", "# A").is_none());
        let b = &symbols("a.rs", "\nfn b() {\n}\n\n").unwrap().unwrap()[0];
        assert_eq!(b.lines, (2, 3));
    }
}
