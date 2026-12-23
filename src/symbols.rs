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
const RUST_CONSTANTS: &str = "
(const_item name: (identifier) @name) @definition.constant
(static_item name: (identifier) @name) @definition.constant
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

fn build(ending: &str) -> Option<Result<TagsConfiguration>> {
    use tree_sitter_typescript as ts;
    let (language, query) = match ending {
        "rs" => (
            tree_sitter_rust::LANGUAGE.into(),
            [tree_sitter_rust::TAGS_QUERY, RUST_CONSTANTS],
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

/// The definitions in a file, in order. `None` if the language is not supported.
pub fn symbols(path: &str, text: &str) -> Option<Result<Vec<Symbol>>> {
    Some(language(path)?.and_then(|config| {
        let mut context = TagsContext::new();
        let (tags, _) = context.generate_tags(&config, text.as_bytes(), None)?;
        let mut out = Vec::new();
        let breaks: Vec<_> = text.match_indices('\n').map(|(at, _)| at).collect();
        let line = |at: usize| breaks.partition_point(|b| *b < at) + 1;
        for tag in tags {
            let tag = tag?;
            if tag.is_definition {
                out.push(Symbol {
                    name: text[tag.name_range].to_owned(),
                    kind: config.syntax_type_name(tag.syntax_type_id).to_owned(),
                    lines: (line(tag.range.start), line(tag.range.end.max(1) - 1)),
                });
            }
        }
        out.sort_by(|a, b| (a.lines, &a.name, &a.kind).cmp(&(b.lines, &b.name, &b.kind)));
        // One method can match both the function and the method pattern.
        out.dedup_by(|a, b| a.lines == b.lines && a.name == b.name);
        Ok(out)
    }))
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
