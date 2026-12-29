//! What the files of a repository take from each other, as their import statements say it. Only a
//! statement that leads to one file of the repository counts, so a package that is called like a
//! file is not mistaken for it.
use crate::{
    graph::module,
    links::{join as from_place, matching},
    related::within,
    symbols::{grammar, symbols},
};
use std::{
    collections::{BTreeSet, HashMap, HashSet},
    ops::Range,
};
use tree_sitter::{Node, Parser};

/// Where an import statement points.
#[derive(Clone, Debug, PartialEq)]
enum Place<'a> {
    /// What JavaScript has between the quotes.
    Text(&'a str),
    /// Dots at the start of a Python path, and its parts.
    Python(usize, Vec<&'a str>),
    /// A path in Rust, with the name that it ends in.
    Rust(Vec<&'a str>),
}

#[derive(Debug, PartialEq)]
struct Import<'a> {
    from: Place<'a>,
    /// Each name there, and what this file calls it.
    names: Vec<(&'a str, &'a str)>,
    /// What this file calls the other file as a whole.
    whole: Option<&'a str>,
    all: bool,
    /// Whether those that import this file can have these names from it.
    passes: bool,
    /// `mod pump;` says that there is such a file, and does not use it yet.
    only_says: bool,
}

/// `water.flow`: what stands before the dot, the name behind it, and whether it is called.
type Member<'a> = (&'a str, &'a str, bool);

#[derive(Default)]
struct Read<'a> {
    imports: Vec<Import<'a>>,
    members: BTreeSet<Member<'a>>,
    /// Longer paths in Rust code, such as `crate::pump::flow`.
    paths: BTreeSet<Vec<&'a str>>,
    /// Constants and variables at the top of the file, which `symbols` leaves out.
    values: Vec<(&'a str, Range<usize>)>,
    /// What the last call calls. Asking a node for its parent goes through the whole tree.
    called: Option<usize>,
    /// Names that a parameter or variable has, and how often. One that is also the name of an
    /// imported file can mean either.
    declared: HashMap<&'a str, usize>,
    /// `export { flow }` without a file, as the name here and the one that others see.
    offers: Vec<(&'a str, &'a str)>,
    /// What an `impl` or a trait has, as its type, the name and the text. Many types have a `new`.
    methods: Vec<(&'a str, &'a str, Range<usize>)>,
    /// `export default Pump`.
    default: Option<&'a str>,
}

fn text<'a>(node: Node, all: &'a str) -> &'a str {
    &all[node.byte_range()]
}

fn children(node: Node) -> Vec<Node> {
    let mut cursor = node.walk();
    node.named_children(&mut cursor).collect()
}

/// The name of a node and the one that it gets here, for `flow` and `flow as run`.
fn renamed<'a>(node: Node, all: &'a str) -> Option<(&'a str, &'a str)> {
    let Some(name) = node.child_by_field_name("name") else {
        return Some((text(node, all), text(node, all)));
    };
    let new = node.child_by_field_name("alias").unwrap_or(name);
    Some((text(name, all), text(new, all)))
}

impl<'a> Read<'a> {
    /// Takes in one node. Whether its inside can hold more.
    fn node(&mut self, node: Node, depth: u32, all: &'a str) -> bool {
        if let Some(function) = node.child_by_field_name("function") {
            self.called = Some(function.id());
        }
        match node.kind() {
            "export_statement" if node.child_by_field_name("source").is_none() => {
                for clause in children(node)
                    .iter()
                    .filter(|c| c.kind() == "export_clause")
                {
                    let names = children(*clause);
                    self.offers
                        .extend(names.iter().filter_map(|n| renamed(*n, all)));
                }
                let mut cursor = node.walk();
                if node.children(&mut cursor).any(|c| c.kind() == "default") {
                    self.values.push(("default", node.byte_range()));
                    let value = node.child_by_field_name("value");
                    let value = value.filter(|v| v.kind() == "identifier");
                    self.default = value.map(|v| text(v, all));
                }
                true
            }
            "impl_item" | "trait_item" => {
                // A type in a module of this file can have the same name as one outside.
                if inside(node) == 0 {
                    self.owned(node, all);
                }
                true
            }
            "token_tree" => {
                self.macro_paths(node, all);
                true
            }
            "required_parameter" | "optional_parameter" => {
                self.declare(node.child_by_field_name("pattern"), all);
                true
            }
            "formal_parameters" | "parameters" | "lambda_parameters" => {
                for part in children(node) {
                    self.declare(Some(part), all);
                }
                true
            }
            "typed_parameter" => {
                self.declare(children(node).into_iter().next(), all);
                true
            }
            "default_parameter" | "typed_default_parameter" => {
                self.declare(node.child_by_field_name("name"), all);
                true
            }
            "shorthand_property_identifier_pattern" => {
                *self.declared.entry(text(node, all)).or_default() += 1;
                false
            }
            // `for (const pump of all)`, `catch (pump)`, `with x() as pump`, `function pump()`.
            "for_in_statement" | "for_statement" | "for_in_clause" => {
                self.declare(node.child_by_field_name("left"), all);
                true
            }
            "catch_clause" => {
                self.declare(node.child_by_field_name("parameter"), all);
                true
            }
            "pair_pattern" => {
                self.declare(node.child_by_field_name("value"), all);
                true
            }
            "assignment_pattern" => {
                self.declare(node.child_by_field_name("left"), all);
                true
            }
            "array_pattern"
            | "rest_pattern"
            | "pattern_list"
            | "tuple_pattern"
            | "list_pattern"
            | "list_splat_pattern"
            | "dictionary_splat_pattern"
            | "as_pattern_target" => {
                for part in children(node) {
                    self.declare(Some(part), all);
                }
                true
            }
            "function_declaration"
            | "generator_function_declaration"
            | "function_expression"
            | "class_declaration"
            | "class"
            | "enum_declaration"
            | "function_definition"
            | "class_definition"
            | "named_expression" => {
                self.declare(node.child_by_field_name("name"), all);
                true
            }
            "arrow_function" => {
                self.declare(node.child_by_field_name("parameter"), all);
                true
            }
            "import_statement" if node.child_by_field_name("source").is_some() => {
                self.script_import(node, all);
                false
            }
            "export_statement" if node.child_by_field_name("source").is_some() => {
                self.script_import(node, all);
                false
            }
            "import_statement"
                if children(node)
                    .iter()
                    .any(|c| c.kind() == "import_require_clause") =>
            {
                true
            }
            // `import pump = require("./pump")`
            "import_require_clause" => {
                let source = node.child_by_field_name("source");
                let name = children(node).into_iter().next();
                if let (Some(source), Some(name)) = (source, name) {
                    self.imports.push(Import {
                        from: Place::Text(text(source, all).trim_matches(['"', '\''])),
                        names: Vec::new(),
                        whole: Some(text(name, all)),
                        all: false,
                        passes: false,
                        only_says: false,
                    });
                }
                false
            }
            "import_statement" => {
                for name in children(node) {
                    if let Some((path, new)) = renamed(name, all) {
                        let path = path.split('.').map(str::trim).collect();
                        self.imports.push(Import {
                            from: Place::Python(0, path),
                            names: Vec::new(),
                            whole: Some(new),
                            all: false,
                            passes: true,
                            only_says: false,
                        });
                    }
                }
                false
            }
            "import_from_statement" => {
                self.python_from(node, all);
                false
            }
            "call_expression" => {
                self.script_call(node, all);
                true
            }
            "use_declaration" => {
                let public = children(node)
                    .iter()
                    .any(|c| c.kind() == "visibility_modifier");
                if let Some(argument) = node.child_by_field_name("argument") {
                    self.rust_use(argument, all, &mut Vec::new(), public, (node, 0));
                }
                false
            }
            "mod_item" if node.child_by_field_name("body").is_none() => {
                if let (Some(name), 0) = (node.child_by_field_name("name"), inside(node)) {
                    let name = text(name, all);
                    self.imports.push(Import {
                        from: Place::Rust(vec!["self", name]),
                        names: vec![(name, name)],
                        whole: None,
                        all: false,
                        passes: false,
                        only_says: true,
                    });
                }
                false
            }
            "scoped_identifier" | "scoped_type_identifier" => {
                let mut path = Vec::new();
                if segments(node, all, &mut path)
                    && let Some(path) = outward(path, node)
                {
                    self.paths.insert(path);
                }
                // `Vec::<crate::pump::Pump>::new` has a path inside of its path.
                true
            }
            "member_expression" => self.member(node, all, "object", "property"),
            "attribute" => self.member(node, all, "object", "attribute"),
            "field_expression" => self.member(node, all, "value", "field"),
            "variable_declarator" | "assignment" => {
                let key = match node.kind() {
                    "assignment" => "left",
                    _ => "name",
                };
                let name = node.child_by_field_name(key);
                self.declare(name, all);
                if let Some(name) =
                    name.filter(|n| n.kind() == "identifier" && depth < 4 && at_top(node))
                {
                    self.values.push((text(name, all), node.byte_range()));
                }
                true
            }
            _ => true,
        }
    }

    /// The functions of an `impl` or a trait.
    fn owned(&mut self, node: Node, all: &'a str) {
        let field = |key| node.child_by_field_name(key);
        let Some(mut owner) = field("type").or_else(|| field("name")) else {
            return;
        };
        if let Some(plain) = owner.child_by_field_name("type") {
            // `Pump<T>` is called `Pump` elsewhere.
            owner = plain;
        }
        let owner = text(owner, all);
        for part in field("body").map(children).unwrap_or_default() {
            let kinds = ["function_item", "function_signature_item", "const_item"];
            let name = part.child_by_field_name("name");
            if let Some(name) = name.filter(|_| kinds.contains(&part.kind())) {
                self.methods
                    .push((owner, text(name, all), part.byte_range()));
            }
        }
    }

    fn declare(&mut self, name: Option<Node>, all: &'a str) {
        if let Some(name) = name.filter(|n| matches!(n.kind(), "identifier" | "type_identifier")) {
            *self.declared.entry(text(name, all)).or_default() += 1;
        }
    }

    /// Paths inside of a macro such as `assert_eq!(crate::pump::flow(), 1)`, whose content is
    /// only a row of words and signs.
    fn macro_paths(&mut self, node: Node, all: &'a str) {
        let mut cursor = node.walk();
        let mut path = Vec::new();
        let mut open = false;
        let mut ends = Vec::new();
        for part in node.children(&mut cursor) {
            match part.kind() {
                "::" if !path.is_empty() => open = true,
                "identifier" | "crate" | "self" | "super" => {
                    if !open {
                        ends.push(std::mem::take(&mut path));
                    }
                    path.push(text(part, all));
                    open = false;
                }
                _ => {
                    ends.push(std::mem::take(&mut path));
                    open = false;
                }
            }
        }
        ends.push(path);
        let paths = ends.into_iter().filter(|p| p.len() > 1);
        self.paths.extend(paths.filter_map(|p| outward(p, node)));
    }

    fn member(&mut self, node: Node, all: &'a str, of: &str, name: &str) -> bool {
        let field = |key| node.child_by_field_name(key).map(|n: Node| text(n, all));
        if let (Some(of), Some(name)) = (field(of), field(name)) {
            let plain = |c: char| c.is_alphanumeric() || matches!(c, '_' | '$' | '.');
            // What is longer is a chain of calls.
            let of = match of.len() < 200 && of.chars().all(plain) {
                true => of,
                false => "",
            };
            let called = self.called == Some(node.id());
            self.members.insert((of, name, called));
        }
        true
    }

    fn script_import(&mut self, node: Node, all: &'a str) {
        let Some(source) = node.child_by_field_name("source") else {
            return;
        };
        let passes = node.kind() == "export_statement";
        let (mut names, mut whole) = (Vec::new(), None);
        let mut star = false;
        for clause in children(node) {
            let parts = match clause.kind() {
                "import_clause" => children(clause),
                "export_clause" | "namespace_export" => vec![clause],
                _ => continue,
            };
            for part in parts {
                match part.kind() {
                    "identifier" => names.push(("default", text(part, all))),
                    "namespace_import" | "namespace_export" => {
                        whole = children(part).first().map(|n| text(*n, all));
                    }
                    _ => names.extend(children(part).iter().filter_map(|n| renamed(*n, all))),
                }
            }
        }
        if passes && names.is_empty() && whole.is_none() {
            star = true;
        }
        self.imports.push(Import {
            from: Place::Text(text(source, all).trim_matches(['"', '\''])),
            names,
            whole,
            all: star,
            passes,
            only_says: false,
        });
    }

    /// `require("./pump")` and `import("./pump")`, with the names that they give.
    fn script_call(&mut self, node: Node, all: &'a str) {
        let function = node.child_by_field_name("function");
        let asks =
            |f: Node| f.kind() == "import" || f.kind() == "identifier" && text(f, all) == "require";
        let arguments = node.child_by_field_name("arguments");
        let (Some(_), Some(arguments)) = (function.filter(|f| asks(*f)), arguments) else {
            return;
        };
        let source = children(arguments).into_iter().next();
        let Some(source) = source.filter(|s| s.kind() == "string") else {
            return;
        };
        let (mut names, mut whole) = (Vec::new(), None);
        let mut up = node.parent();
        while let Some(on) = up.filter(|n| {
            matches!(
                n.kind(),
                "await_expression" | "parenthesized_expression" | "as_expression"
            )
        }) {
            up = on.parent();
        }
        match up {
            Some(on) if on.kind() == "variable_declarator" => {
                match on.child_by_field_name("name") {
                    Some(name) if name.kind() == "identifier" => {
                        let name = text(name, all);
                        whole = Some(name);
                        // This is the variable itself and no other of that name.
                        if let Some(n) = self.declared.get_mut(name) {
                            *n -= 1;
                        }
                    }
                    Some(pattern) => {
                        for part in children(pattern) {
                            match part.kind() {
                                "shorthand_property_identifier_pattern" => {
                                    names.push((text(part, all), text(part, all)));
                                }
                                "pair_pattern" => {
                                    if let Some(key) = part.child_by_field_name("key") {
                                        names.push((text(key, all), text(key, all)));
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    None => {}
                }
            }
            Some(on) if on.kind() == "member_expression" => {
                if let Some(name) = on.child_by_field_name("property") {
                    // `then` belongs to the promise.
                    let name = text(name, all);
                    names.extend((name != "then").then_some((name, name)));
                }
            }
            _ => {}
        }
        self.imports.push(Import {
            from: Place::Text(text(source, all).trim_matches(['"', '\''])),
            names,
            whole,
            all: false,
            passes: false,
            only_says: false,
        });
    }

    fn python_from(&mut self, node: Node, all: &'a str) {
        let Some(from) = node.child_by_field_name("module_name") else {
            return;
        };
        let path = text(from, all);
        let bare = path.trim_start_matches(['.', ' ']);
        let up = path[..path.len() - bare.len()].matches('.').count();
        let parts = bare.split('.').map(str::trim).filter(|p| !p.is_empty());
        let rest = children(node).into_iter().filter(|c| c.id() != from.id());
        let (stars, names): (Vec<_>, Vec<_>) = rest
            .filter(|c| c.kind() != "comment")
            .partition(|c| c.kind() == "wildcard_import");
        self.imports.push(Import {
            from: Place::Python(up, parts.collect()),
            names: names.iter().filter_map(|n| renamed(*n, all)).collect(),
            whole: None,
            all: !stars.is_empty(),
            passes: true,
            only_says: false,
        });
    }

    fn rust_use(
        &mut self,
        node: Node,
        all: &'a str,
        before: &mut Vec<&'a str>,
        passes: bool,
        (top, deep): (Node, usize),
    ) {
        let depth = before.len();
        if depth > DEEP || deep > DEEP {
            return;
        }
        let mut one = |path: Vec<&'a str>, new: Option<&'a str>, star| {
            let Some(path) = outward(path, top) else {
                return;
            };
            let Some(last) = path.last().copied() else {
                return;
            };
            self.imports.push(Import {
                from: Place::Rust(path),
                names: vec![(last, new.unwrap_or(last))],
                whole: None,
                all: star,
                passes,
                only_says: false,
            });
        };
        match node.kind() {
            "use_list" => {
                // Lists right in lists add nothing to the path, so they are counted apart.
                for part in children(node)
                    .into_iter()
                    .filter(|p| p.kind() != "use_list")
                {
                    self.rust_use(part, all, before, passes, (top, deep + 1));
                }
            }
            "scoped_use_list" => {
                let path = node.child_by_field_name("path");
                if path.is_none_or(|p| segments(p, all, before))
                    && let Some(list) = node.child_by_field_name("list")
                {
                    self.rust_use(list, all, before, passes, (top, deep + 1));
                }
            }
            "use_as_clause" => {
                let mut path = before.clone();
                if let Some(from) = node.child_by_field_name("path")
                    && segments(from, all, &mut path)
                {
                    let new = node.child_by_field_name("alias").map(|n| text(n, all));
                    one(path, new, false);
                }
            }
            "use_wildcard" => {
                let mut path = before.clone();
                let from = children(node).into_iter().next();
                if from.is_none_or(|f| segments(f, all, &mut path)) {
                    one(path, None, true);
                }
            }
            // `pump::{self}` is the file itself.
            "self" if depth > 0 => one(before.clone(), None, false),
            _ => {
                let mut path = before.clone();
                if segments(node, all, &mut path) {
                    one(path, None, false);
                }
            }
        }
        before.truncate(depth);
    }
}

/// The parts of `a::b::c`. Whether there is nothing else in it.
fn segments<'a>(node: Node, all: &'a str, out: &mut Vec<&'a str>) -> bool {
    let mut parts = Vec::new();
    let mut next = Some(node);
    while let Some(node) = next {
        let name = match node.kind() {
            "scoped_identifier" | "scoped_type_identifier" => {
                // `::std::fs` begins outside of this crate.
                next = node.child_by_field_name("path");
                if next.is_none() {
                    return false;
                }
                node.child_by_field_name("name")
            }
            _ => {
                next = None;
                Some(node)
            }
        };
        let plain = ["identifier", "type_identifier", "crate", "self", "super"];
        match name.filter(|n| plain.contains(&n.kind()) && parts.len() < DEEP) {
            Some(name) => parts.push(text(name, all)),
            None => return false,
        }
    }
    out.extend(parts.into_iter().rev());
    true
}

/// Parts of a path. What is longer was made to break something.
const DEEP: usize = 100;

/// How many modules within the file are around a node.
fn inside(node: Node) -> usize {
    std::iter::successors(node.parent(), |n| n.parent())
        .filter(|n| n.kind() == "mod_item")
        .count()
}

/// A path as the file would write it outside of its own modules. `None` if it stays in them.
fn outward<'a>(mut path: Vec<&'a str>, node: Node) -> Option<Vec<&'a str>> {
    if !matches!(path.first(), Some(&"self" | &"super")) {
        return Some(path);
    }
    let mut around = inside(node);
    while around > 0 && path.first() == Some(&"super") {
        path.remove(0);
        around -= 1;
    }
    // What is left starts in this file, and only one more `super` leads out of it.
    (around == 0 && matches!(path.first(), Some(&"self" | &"super"))).then_some(path)
}

/// Whether a value belongs to the file and not to a function in it.
fn at_top(node: Node) -> bool {
    std::iter::successors(node.parent(), |n| n.parent()).all(|n| {
        matches!(
            n.kind(),
            "program"
                | "module"
                | "expression_statement"
                | "export_statement"
                | "lexical_declaration"
                | "variable_declaration"
        )
    })
}

fn read<'a>(path: &str, text: &'a str) -> Read<'a> {
    let mut out = Read::default();
    let mut parser = Parser::new();
    let language = grammar(path);
    let ready = language.is_some_and(|l| parser.set_language(&l).is_ok());
    let Some(tree) = ready.then(|| parser.parse(text, None)).flatten() else {
        return out;
    };
    let mut cursor = tree.walk();
    let mut depth = 0;
    'all: loop {
        if out.node(cursor.node(), depth, text) && cursor.goto_first_child() {
            depth += 1;
            continue;
        }
        while !cursor.goto_next_sibling() {
            if !cursor.goto_parent() {
                break 'all;
            }
            depth -= 1;
        }
    }
    // `import { flow } from "./pump"; export { flow }` passes it on in two steps.
    let mut on = Vec::new();
    for (own, new) in &out.offers {
        for import in out.imports.iter().filter(|i| !i.passes) {
            let known = import.names.iter().filter(|(_, here)| here == own);
            on.extend(known.map(|(old, _)| Import {
                from: import.from.clone(),
                names: vec![(*old, *new)],
                whole: None,
                all: false,
                passes: true,
                only_says: false,
            }));
        }
    }
    out.imports.extend(on);
    // A path can begin with a file that is only named further down.
    out.imports.sort_by_key(|i| !i.only_says);
    out
}

/// What a file defines at its top, with its text: functions, types and values.
pub(crate) fn defines(path: &str, text: &str) -> BTreeSet<(String, String)> {
    let lines: Vec<_> = text.lines().collect();
    let body = |(a, b): (usize, usize)| lines.get(a - 1..b).unwrap_or_default().join("\n");
    let found = symbols(path, text).and_then(Result::ok).unwrap_or_default();
    let found = found.into_iter().filter(|s| s.kind != "module");
    let mut out: BTreeSet<_> = found.map(|s| (s.name, body(s.lines))).collect();
    let Read {
        values,
        default,
        methods,
        ..
    } = read(path, text);
    let methods = methods.into_iter();
    out.extend(methods.map(|(of, name, at)| (format!("{of}::{name}"), text[at].into())));
    // Who imports the default gets what has this name.
    let same = out.iter().filter(|(n, _)| Some(&**n) == default);
    let same: Vec<_> = same
        .map(|(_, body)| ("default".into(), body.clone()))
        .collect();
    out.extend(same);
    out.extend(
        values
            .into_iter()
            .map(|(n, at)| (n.into(), text[at].into())),
    );
    out
}

/// An import statement that leads to one file here.
struct Edge<'a> {
    to: usize,
    names: Vec<(&'a str, &'a str)>,
    /// `Pump` and `new` of `Pump::new`.
    method: Option<(&'a str, &'a str)>,
    whole: Option<&'a str>,
    all: bool,
    passes: bool,
    only_says: bool,
}

impl File<'_> {
    /// Whether a name always means the file that was imported by it.
    fn is_clear(&self, name: &str) -> bool {
        self.declared.get(name).is_none_or(|n| *n == 0)
    }
}

#[derive(Default)]
struct File<'a> {
    edges: Vec<Edge<'a>>,
    members: BTreeSet<Member<'a>>,
    declared: HashMap<&'a str, usize>,
    /// Statements that lead to no file for sure, as the end of a path and the names.
    loose: Vec<(String, Vec<&'a str>)>,
}

/// What one file uses of another.
#[derive(Default)]
pub(crate) struct Link<'a> {
    pub from: &'a str,
    /// Empty if only the file as a whole is named.
    pub sure: BTreeSet<&'a str>,
    pub maybe: BTreeSet<&'a str>,
    /// Whether a statement leads here for sure.
    pub leads: bool,
}

/// Names that a file takes from another and offers to others.
#[derive(Clone, Default)]
struct Passed<'a> {
    /// By the name that it offers, the one in the first file.
    names: HashMap<&'a str, &'a str>,
    /// Whether it offers all of them.
    all: bool,
    /// Names that it takes from elsewhere, although it offers all of this.
    but: BTreeSet<&'a str>,
    /// Files of which it offers all too.
    beside: BTreeSet<usize>,
}

impl<'a> Passed<'a> {
    /// Whether the other one adds a name.
    fn grow(&mut self, more: &Self) -> bool {
        let size = |p: &Self| (p.names.len(), p.all);
        let old = size(self);
        self.names.extend(&more.names);
        self.all |= more.all;
        self.but.extend(&more.but);
        self.beside.extend(&more.beside);
        size(self) != old
    }
}

struct Package {
    /// The file that others get by the name alone.
    first: usize,
    folder: String,
}

pub(crate) struct Map<'a> {
    code: Vec<(&'a str, &'a str)>,
    at: HashMap<&'a str, usize>,
    /// Python files by the last part of their module.
    modules: HashMap<&'a str, Vec<usize>>,
    /// The packages here, by whether they are in Rust and their name. One that is there twice
    /// is left out.
    packages: HashMap<(bool, String), Package>,
    /// For each folder with a `package.json`, the packages that it asks for.
    asks: HashMap<&'a str, serde_json::Value>,
    /// Files that have a word by which another file can be named.
    words: HashMap<&'a str, Vec<usize>>,
    files: HashMap<usize, File<'a>>,
    own: HashMap<usize, HashSet<String>>,
    /// Bytes of code that were read, and steps from one file to another.
    size: usize,
    steps: usize,
    /// Files that would have taken too long.
    pub skipped: BTreeSet<usize>,
}

fn folder(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(f, _)| f)
}

/// Bytes of code that one answer reads for this at most, which takes a few seconds.
const MOST: usize = 30_000_000;
/// Files that one answer goes through at most, counted again for each that leads there.
const STEPS: usize = 200_000;

const ENDINGS: [&str; 10] = [
    "ts", "tsx", "js", "jsx", "mts", "mjs", "cts", "cjs", "svelte", "vue",
];

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The longest word of a name such as `pump-room`.
fn longest(name: &str) -> &str {
    let words = name.split(|c| !is_word(c));
    words.max_by_key(|w| w.len()).unwrap_or(name)
}

impl<'a> Map<'a> {
    /// `code` holds each file once. `settings` are files that name packages.
    pub fn new(code: Vec<(&'a str, &'a str)>, settings: &[(&'a str, &'a str)]) -> Self {
        let at: HashMap<_, _> = code.iter().enumerate().map(|(i, (p, _))| (*p, i)).collect();
        let mut modules: HashMap<_, Vec<_>> = HashMap::new();
        for (i, (path, _)) in code.iter().enumerate() {
            if path.ends_with(".py") {
                modules.entry(module(path)).or_default().push(i);
            }
        }
        let (mut packages, mut twice) = (HashMap::new(), HashSet::new());
        let mut asks = HashMap::new();
        for (path, text) in settings {
            let home = folder(path);
            let rust = !path.ends_with("package.json");
            let (name, first): (_, &[&str]) = if rust {
                let doc = text.parse::<toml_edit::DocumentMut>().ok();
                let name = doc.and_then(|d| {
                    let name = d.get("package")?.get("name")?.as_str()?;
                    Some(name.replace('-', "_"))
                });
                (name, &["src/lib.rs"])
            } else {
                let doc: serde_json::Value = serde_json::from_str(text).unwrap_or_default();
                let name = doc.get("name").and_then(|n| n.as_str());
                let name = name.map(str::to_owned);
                let first = &["src/index.", "index.", "src/main.", "src/lib/index."];
                asks.insert(home, doc);
                (name, &first[..])
            };
            let find = |start: &&str| {
                let start = within(home, start);
                if start.ends_with(".rs") {
                    return at.get(&*start).copied();
                }
                ENDINGS
                    .iter()
                    .find_map(|e| at.get(&*format!("{start}{e}")).copied())
            };
            if let (Some(name), Some(entry)) = (name, first.iter().find_map(find)) {
                let package = Package {
                    first: entry,
                    folder: home.to_owned(),
                };
                if packages.insert((rust, name.clone()), package).is_some() {
                    twice.insert((rust, name));
                }
            }
        }
        packages.retain(|key, _| !twice.contains(key));
        let mut map = Self {
            code,
            at,
            modules,
            packages,
            asks,
            words: HashMap::new(),
            files: HashMap::new(),
            own: HashMap::new(),
            size: 0,
            steps: 0,
            skipped: BTreeSet::new(),
        };
        map.find_words();
        map
    }

    /// Words of which a file has at least one if it imports this one.
    fn keys(&self, file: usize) -> Vec<String> {
        let path = self.code[file].0;
        let name = path.rsplit('/').next().unwrap_or(path);
        let mut out = vec![longest(module(path)).to_owned()];
        match name.split('.').next().unwrap_or(name) {
            stem @ ("index" | "__init__") => out.push(stem.to_owned()),
            "lib" | "main" | "mod" => {
                out.extend(
                    [
                        "crate",
                        "super",
                        longest(name.split('.').next().unwrap_or("")),
                    ]
                    .map(str::to_owned),
                );
            }
            _ => {}
        }
        let named = self.packages.iter().filter(|(_, p)| p.first == file);
        out.extend(
            named.map(|((_, name), _)| longest(name.rsplit('/').next().unwrap_or(name)).to_owned()),
        );
        out
    }

    fn find_words(&mut self) {
        let keys: HashSet<String> = (0..self.code.len()).flat_map(|i| self.keys(i)).collect();
        // A path that ends in a folder names its first file without a word.
        const DOTS: [&str; 8] = [
            "'.'", "\".\"", "'..'", "\"..\"", "./'", "./\"", "/..'", "/..\"",
        ];
        let one = |(_, text): &(&'a str, &'a str)| {
            let words = text.split(|c| !is_word(c)).filter(|w| keys.contains(*w));
            let mut words: HashSet<&'a str> = words.collect();
            if DOTS.iter().any(|d| text.contains(d)) {
                words.insert("index");
            }
            if text.contains("from .") {
                words.insert("__init__");
            }
            words
        };
        for (i, words) in parallel(&self.code, one).into_iter().enumerate() {
            for word in words {
                self.words.entry(word).or_default().push(i);
            }
        }
    }

    fn load(&mut self, which: impl Iterator<Item = usize>) {
        let new: BTreeSet<_> = which.filter(|i| !self.files.contains_key(i)).collect();
        let mut left = Vec::new();
        for i in new {
            self.size += self.code[i].1.len();
            if self.size > MOST {
                self.skipped.insert(i);
                self.files.insert(i, File::default());
            } else {
                left.push(i);
            }
        }
        let new = left;
        let files = parallel(&new, |i| self.file(*i));
        self.files.extend(new.into_iter().zip(files));
    }

    fn file(&self, at: usize) -> File<'a> {
        let (path, text) = self.code[at];
        let read = read(path, text);
        let mut out = File {
            edges: Vec::new(),
            members: read.members,
            declared: read.declared,
            loose: Vec::new(),
        };
        for import in read.imports {
            let Import {
                from,
                names,
                whole,
                all,
                passes,
                only_says,
            } = import;
            match from {
                Place::Text(from) => match self.script(path, from) {
                    Some(to) => out.edges.push(Edge {
                        to,
                        names,
                        method: None,
                        whole,
                        all,
                        passes,
                        only_says: false,
                    }),
                    None => {
                        // `@/water/pump` has a meaning that only the settings know.
                        if let Some((_, rest)) = from.split_once('/')
                            && !from.starts_with('.')
                        {
                            let names = names.into_iter().map(|(n, _)| n).collect();
                            out.loose.push((format!("/{rest}"), names));
                        }
                    }
                },
                Place::Python(up, parts) => {
                    let mut left = Vec::new();
                    let found = self.python(path, up, &parts);
                    for (name, new) in names {
                        // `from water import pump` can mean a file.
                        let deeper: Vec<_> = parts.iter().copied().chain([name]).collect();
                        match self.python(path, up, &deeper) {
                            Some(to) => out.edges.push(Edge {
                                to,
                                names: Vec::new(),
                                method: None,
                                whole: Some(new),
                                all: false,
                                passes,
                                only_says: false,
                            }),
                            None => left.push((name, new)),
                        }
                    }
                    match found {
                        Some(to) if !left.is_empty() || whole.is_some() || all => {
                            out.edges.push(Edge {
                                to,
                                names: left,
                                method: None,
                                whole,
                                all,
                                passes,
                                only_says: false,
                            });
                        }
                        None if up == 0 && parts.len() > 1 => {
                            let names = left.into_iter().map(|(n, _)| n).collect();
                            out.loose.push((format!("/{}", parts.join("/")), names));
                        }
                        _ => {}
                    }
                }
                Place::Rust(parts) => {
                    let new = names.first().map(|(_, new)| *new);
                    out.edges
                        .extend(self.rust(path, &parts, &out.edges).and_then(|(to, rest)| {
                            let names = rest.first().map(|n| (*n, new.unwrap_or(n)));
                            let one = to != at || names.is_none();
                            (one && to != at).then(|| Edge {
                                to,
                                whole: new.filter(|_| names.is_none() && !all),
                                all: all && names.is_none(),
                                names: names.into_iter().collect(),
                                method: None,
                                passes,
                                only_says,
                            })
                        }));
                }
            }
        }
        // Only an import gives a name to the rest of the file. A path such as `pump::pump` does not.
        let imports = out.edges.len();
        for parts in read.paths {
            // `Pump::new` after `use crate::pump::Pump`. What stands before `::` is a type or a
            // module, so a file with this name goes before a function.
            let known = &out.edges[..imports];
            let file = known.iter().find(|e| e.whole == Some(parts[0]));
            let known = known.iter().filter(|e| e.whole.is_none());
            let known = known
                .flat_map(|e| e.names.iter().map(|n| (e.to, n)))
                .find(|(_, (_, here))| *here == parts[0]);
            // Two imports have this name, such as a file and a module in another one. Which of them
            // is meant depends on the place in the file. A function there cannot be meant.
            if let (Some((to, (item, _))), Some(file)) = (known, file)
                && file.to != to
                && !defines(self.code[to].0, self.code[to].1)
                    .iter()
                    .any(|(name, _)| name == item)
            {
                continue;
            }
            let (to, item, method) = match known.filter(|_| file.is_none()) {
                Some((to, (item, _))) => (to, *item, parts.get(1)),
                None => match self.rust(path, &parts, &out.edges) {
                    Some((to, [item, rest @ ..])) => (to, *item, rest.first()),
                    _ => continue,
                },
            };
            out.edges.push(Edge {
                to,
                names: vec![(item, item)],
                method: method.map(|m| (item, *m)),
                whole: None,
                all: false,
                passes: false,
                only_says: false,
            });
        }
        out.edges.retain(|e| e.to != at);
        out
    }

    fn script(&self, path: &str, from: &str) -> Option<usize> {
        let from = from.split(['?', '#']).next().filter(|f| !f.is_empty())?;
        let base = if from.starts_with('.') {
            from_place(path, from)?
        } else {
            // The longest name that fits, because `@a/b` and `@a/b/c` can both be packages.
            let mut name = from;
            loop {
                if let Some(package) = self.packages.get(&(false, name.to_owned())) {
                    if !self.is_ours(path, name, package) {
                        return None;
                    }
                    let home = &package.folder;
                    let rest = from[name.len()..].trim_start_matches('/');
                    if rest.is_empty() {
                        return Some(package.first);
                    }
                    let inside = [within(home, rest), within(home, &format!("src/{rest}"))];
                    return inside.iter().find_map(|base| self.script_file(base));
                }
                name = name.rsplit_once('/')?.0;
            }
        };
        self.script_file(&base)
    }

    /// Whether a file gets a package from here. A copy of a public package for a test has the same
    /// name as the one that the project asks for, so only a clear word for the folder counts.
    fn is_ours(&self, path: &str, name: &str, package: &Package) -> bool {
        // A package can import itself by its name.
        let own = package.folder.is_empty() || path.starts_with(&format!("{}/", package.folder));
        if own {
            return true;
        }
        // The first number of `^18.2.0`.
        let first = |v: &str| {
            let v = v.trim_start_matches(|c: char| !c.is_ascii_digit());
            let end = v.find(|c: char| !c.is_ascii_digit()).unwrap_or(v.len());
            v[..end].parse::<u32>().ok()
        };
        let here = self
            .asks
            .get(&*package.folder)
            .and_then(|d| d.get("version")?.as_str());
        let mut home = folder(path);
        loop {
            if let Some(doc) = self.asks.get(home) {
                let lists = [
                    "dependencies",
                    "devDependencies",
                    "peerDependencies",
                    "optionalDependencies",
                ];
                let asked = lists.iter().filter_map(|l| doc.get(l)?.get(name)?.as_str());
                let near = ["workspace:", "file:", "link:", "portal:"];
                let asked: Vec<_> = asked.collect();
                if asked.iter().any(|a| near.iter().any(|n| a.starts_with(n))) {
                    return true;
                }
                // With another version than the one here, it comes from elsewhere.
                let other = |a: &&str| {
                    first(a)
                        .zip(here.and_then(first))
                        .is_some_and(|(a, b)| a != b)
                };
                if asked.iter().any(other) {
                    return false;
                }
                // `"workspaces": ["packages/*"]`, or the same under `packages`.
                let all = doc.get("workspaces");
                let all = all.map(|w| w.get("packages").unwrap_or(w));
                let all = all.and_then(|w| w.as_array()).into_iter().flatten();
                let inside = match home {
                    "" => Some(&*package.folder),
                    _ => package
                        .folder
                        .strip_prefix(home)
                        .and_then(|f| f.strip_prefix('/')),
                };
                let holds = |w: &str| {
                    let w = w.trim_start_matches("./").trim_end_matches('/');
                    inside.is_some_and(|inside| {
                        // Not what is deeper in one of these folders.
                        matching(w, std::iter::once(inside)).contains(&inside)
                            && (w == inside || w.contains('*'))
                    })
                };
                let (not, yes): (Vec<_>, Vec<_>) = all
                    .filter_map(|w| w.as_str())
                    .partition(|w| w.starts_with('!'));
                if yes.iter().any(|w| holds(w)) && !not.iter().any(|w| holds(&w[1..])) {
                    return true;
                }
            }
            if home.is_empty() {
                return false;
            }
            home = folder(home);
        }
    }

    fn script_file(&self, base: &str) -> Option<usize> {
        let get = |path: String| self.at.get(&*path).copied();
        let with = |base: &str| {
            let mut all = ENDINGS.iter();
            all.find_map(|e| get(format!("{base}.{e}")))
        };
        // TypeScript is imported by the name that it will have as JavaScript.
        let written = |(old, new): &(&str, &str)| {
            let stem = base.strip_suffix(old)?;
            get(format!("{stem}{new}"))
        };
        const WRITTEN: [(&str, &str); 5] = [
            (".js", ".ts"),
            (".js", ".tsx"),
            (".jsx", ".tsx"),
            (".mjs", ".mts"),
            (".cjs", ".cts"),
        ];
        get(base.to_owned())
            .or_else(|| WRITTEN.iter().find_map(written))
            .or_else(|| with(base))
            .or_else(|| with(&within(base, "index")))
    }

    fn python(&self, path: &str, up: usize, parts: &[&str]) -> Option<usize> {
        let get = |path: String| self.at.get(&*path).copied();
        let file = |base: &str| match base {
            "" => get("__init__.py".to_owned()),
            _ => get(format!("{base}.py")).or_else(|| get(format!("{base}/__init__.py"))),
        };
        let rest = parts.join("/");
        if up > 0 {
            let mut home = folder(path);
            for _ in 1..up {
                home = Some(home).filter(|h| !h.is_empty()).map(folder)?;
            }
            return file(within(home, &rest).trim_end_matches('/'));
        }
        if let Some(found) = file(&rest).or_else(|| {
            // With this file, the folder is a package itself and no place to look in.
            let top = get("src/__init__.py".to_owned()).is_none();
            top.then(|| file(&format!("src/{rest}"))).flatten()
        }) {
            return Some(found);
        }
        // One word can be a package from elsewhere, such as `logging`.
        let last = parts.last().filter(|_| parts.len() > 1)?;
        let ends = [format!("/{rest}.py"), format!("/{rest}/__init__.py")];
        let root = |i: &&usize| {
            let there = self.code[**i].0;
            let root = ends.iter().find_map(|e| there.strip_suffix(&**e));
            root.is_some_and(|r| {
                let own = path.strip_prefix(r).is_some_and(|p| p.starts_with('/'));
                own && get(format!("{r}/__init__.py")).is_none()
            })
        };
        let mut found = self.modules.get(last)?.iter().filter(root);
        found.next().copied().filter(|_| found.next().is_none())
    }

    /// The file that a path leads to, and the names that are left of it.
    fn rust<'p>(
        &self,
        path: &str,
        parts: &'p [&'a str],
        known: &[Edge<'a>],
    ) -> Option<(usize, &'p [&'a str])> {
        let get = |path: String| self.at.get(&*path).copied();
        let first = |home: &str| {
            let file = |name| get(within(home, name));
            file("lib.rs").or_else(|| file("main.rs"))
        };
        let here = self.at.get(path).copied()?;
        // The folder of the files that a file declares.
        let below = |at: usize| {
            let path = self.code[at].0;
            let (home, name) = path.rsplit_once('/').unwrap_or(("", path));
            match name {
                "lib.rs" | "main.rs" | "mod.rs" => home.to_owned(),
                _ => within(home, name.trim_end_matches(".rs")),
            }
        };
        let above = |at: usize| {
            let home = below(at);
            let up = folder(&home).to_owned();
            let own = matches!(
                self.code[at].0.rsplit('/').next(),
                Some("lib.rs" | "main.rs")
            );
            let up = (!own).then_some(up)?;
            first(&up)
                .or_else(|| get(within(&up, "mod.rs")))
                .or_else(|| get(format!("{up}.rs")))
        };
        let (start, mut rest) = parts.split_first()?;
        let mut on = match *start {
            "self" => here,
            "crate" => {
                let mut home = folder(path);
                let alone = path.ends_with("/main.rs") || home.rsplit('/').next() == Some("bin");
                loop {
                    match first(home) {
                        _ if alone => break here,
                        Some(root) => break root,
                        None if home.is_empty() => break here,
                        None => home = folder(home),
                    }
                }
            }
            "super" => above(here)?,
            name => match known.iter().find(|e| e.whole == Some(name)) {
                Some(edge) => edge.to,
                None => self.packages.get(&(true, name.to_owned()))?.first,
            },
        };
        while let Some((name, more)) = rest.split_first() {
            let home = below(on);
            on = match *name {
                "super" => above(on)?,
                "self" => on,
                _ => {
                    let next = get(within(&home, &format!("{name}.rs")));
                    match next.or_else(|| get(within(&home, &format!("{name}/mod.rs")))) {
                        Some(next) => next,
                        None => break,
                    }
                }
            };
            rest = more;
        }
        Some((on, rest))
    }

    fn defined(&mut self, file: usize, name: &str) -> bool {
        let (path, text) = self.code[file];
        let own = self.own.entry(file).or_insert_with(|| {
            let all = defines(path, text).into_iter();
            all.map(|(name, _)| name).collect()
        });
        own.contains(name)
    }

    /// Reads the files that may use this one, and names those that have a statement about it.
    fn users(&mut self, to: usize) -> Vec<usize> {
        let keys = self.keys(to);
        let found = keys.iter().filter_map(|k| self.words.get(&**k)).flatten();
        let mut found: Vec<_> = found.copied().filter(|i| *i != to).collect();
        found.sort_unstable();
        found.dedup();
        self.load(found.iter().copied());
        let leads = |i: &usize| self.files[i].edges.iter().any(|e| e.to == to);
        found.retain(leads);
        found
    }

    /// What a name that `next` offers is called in `seed`, if it comes from there.
    fn origin(
        &mut self,
        seed: usize,
        next: usize,
        passed: &Passed<'a>,
        about: &BTreeSet<String>,
        name: &'a str,
    ) -> Option<&'a str> {
        if next == seed {
            return Some(name);
        }
        let own = passed.names.get(name).copied();
        // What a file defines itself goes before what it takes from another.
        if own.is_some() {
            return own.filter(|_| !self.defined(next, name));
        }
        if !passed.all || passed.but.contains(name) || self.defined(next, name) {
            return None;
        }
        if !about.contains(name) && !self.defined(seed, name) {
            return None;
        }
        // With two homes, nobody can tell which one it is.
        let mut seen = HashSet::from([seed]);
        let mut beside = passed.beside.iter();
        let other = beside.any(|other| self.offers(*other, name, &mut seen));
        (!other).then_some(name)
    }

    /// Whether others can have a name from a file, except from those that were `seen`.
    fn offers(&mut self, file: usize, name: &str, seen: &mut HashSet<usize>) -> bool {
        let mut open = vec![file];
        while let Some(next) = open.pop() {
            if !seen.insert(next) {
                continue;
            }
            self.steps += 1;
            if self.defined(next, name) {
                return true;
            }
            self.load([next].into_iter());
            let gives = self.files[&next].edges.iter().filter(|e| e.passes);
            for edge in gives {
                if edge.names.iter().any(|(_, new)| *new == name) && !seen.contains(&edge.to) {
                    return true;
                }
                open.extend(edge.all.then_some(edge.to));
            }
        }
        false
    }

    /// The names of `seed` that a file takes from `next`, if it uses that one, and those that it
    /// passes on.
    fn takes(
        &mut self,
        user: usize,
        (seed, about): (usize, &'a BTreeSet<String>),
        next: usize,
        passed: &Passed<'a>,
    ) -> (Option<BTreeSet<&'a str>>, Passed<'a>) {
        let file = &self.files[&user];
        let (mut direct, mut on) = (false, Passed::default());
        // Each name there, and the one under which it is passed on.
        let mut names: Vec<(&str, Option<&str>)> = Vec::new();
        let mut methods = Vec::new();
        for edge in file.edges.iter().filter(|e| e.to == next) {
            direct |= next == seed && !edge.only_says;
            methods.extend(edge.method);
            names.extend(
                edge.names
                    .iter()
                    .map(|(n, new)| (*n, edge.passes.then_some(*new))),
            );
            if let Some(whole) = edge.whole.filter(|w| file.is_clear(w)) {
                let of = file.members.iter().filter(|(of, _, _)| *of == whole);
                names.extend(of.map(|(_, name, _)| (*name, None)));
            }
            on.all |= edge.all && edge.passes && (next == seed || passed.all);
            if edge.all && edge.passes {
                on.names.extend(&passed.names);
                on.but.extend(&passed.but);
                on.beside.extend(&passed.beside);
            }
        }
        if on.all || !on.names.is_empty() {
            for edge in file.edges.iter().filter(|e| e.to != next && e.passes) {
                // What a file names goes before what it takes with all the rest.
                for (_, new) in &edge.names {
                    on.names.remove(new);
                    on.but.insert(new);
                }
                on.beside.extend(edge.all.then_some(edge.to));
            }
        }
        let mut sure = BTreeSet::new();
        for (name, new) in names {
            if let Some(own) = self.origin(seed, next, passed, about, name) {
                sure.insert(own);
                on.names.extend(new.map(|new| (new, own)));
            }
        }
        for (of, name) in methods {
            if let Some(own) = self.origin(seed, next, passed, about, of) {
                let whole = about.get(&*format!("{own}::{name}"));
                sure.extend(whole.map(|w| &**w));
            }
        }
        ((direct || !sure.is_empty()).then_some(sure), on)
    }

    /// Who uses these files, for each of them. `about` are the names in them that count.
    pub fn users_of(&mut self, seeds: &[(&str, &'a BTreeSet<String>)]) -> Vec<Vec<Link<'a>>> {
        // All at once, because several threads can read many files.
        let ours: Vec<_> = seeds.iter().filter_map(|(p, _)| self.at.get(p)).collect();
        let ours: Vec<_> = ours.into_iter().copied().collect();
        let keys: BTreeSet<_> = ours.iter().flat_map(|i| self.keys(*i)).collect();
        let near = keys.iter().filter_map(|k| self.words.get(&**k)).flatten();
        let near: Vec<_> = near.copied().chain(ours).collect();
        self.load(near.into_iter());
        seeds
            .iter()
            .map(|(path, about)| {
                let Some(seed) = self.at.get(path).copied() else {
                    return Vec::new();
                };
                let mut links: HashMap<usize, Link> = HashMap::new();
                // Files that pass on names of this one are asked for their users too, by the
                // names that those know.
                let mut open = vec![(seed, Passed::default())];
                let mut known: HashMap<usize, Passed> = HashMap::new();
                while let Some((next, passed)) = open.pop() {
                    for user in self.users(next) {
                        self.steps += 1;
                        if self.steps > STEPS {
                            self.skipped.insert(user);
                            continue;
                        }
                        let (link, on) = self.takes(user, (seed, about), next, &passed);
                        if let Some(sure) = link {
                            let link = links.entry(user).or_default();
                            link.leads = true;
                            link.sure.extend(sure);
                        }
                        // The same file can pass on more names by another way.
                        if user != seed && known.entry(user).or_default().grow(&on) {
                            open.push((user, known[&user].clone()));
                        }
                    }
                }
                self.guess(seed, about, &mut links);
                let links = links.into_iter().map(|(from, link)| Link {
                    from: self.code[from].0,
                    ..link
                });
                links.collect()
            })
            .collect()
    }

    /// Adds names that a file may mean: `x.flow()` with an unknown `x`, and imports by a path
    /// that only the settings of the project explain.
    fn guess(
        &self,
        seed: usize,
        about: &'a BTreeSet<String>,
        links: &mut HashMap<usize, Link<'a>>,
    ) {
        for (user, link) in links.iter_mut() {
            let file = &self.files[user];
            let wholes: HashSet<_> = file.edges.iter().filter_map(|e| e.whole).collect();
            let wholes: HashSet<_> = wholes
                .into_iter()
                .filter(|w: &&str| file.is_clear(w))
                .collect();
            let known = |of: &str| {
                wholes.contains(of) || matches!(of, "self" | "this" | "cls" | "Self" | "super")
            };
            let calls = file
                .members
                .iter()
                .filter(|(of, _, call)| *call && !known(of));
            let calls = calls.map(|(_, name, _)| *name);
            link.maybe.extend(calls.filter(|n| about.contains(*n)));
            link.maybe.retain(|n| !link.sure.contains(n));
        }
        let path = self.code[seed].0;
        let (home, name) = path.rsplit_once('/').unwrap_or(("", path));
        let stem = name.split_once('.').map_or(name, |(s, _)| s);
        let base = match stem {
            "index" | "__init__" => format!("/{home}"),
            _ => format!("/{}", within(home, stem)),
        };
        let same = |user: usize| (self.code[user].0.ends_with(".py")) == path.ends_with(".py");
        for (user, file) in self.files.iter().filter(|(u, _)| **u != seed && same(**u)) {
            for (end, names) in &file.loose {
                let end = end.rsplit_once('.').map_or(&**end, |(stem, _)| stem);
                if base.ends_with(end) {
                    let link = links.entry(*user).or_default();
                    let new = names.iter().filter(|n| !link.sure.contains(*n));
                    let new: Vec<_> = new.copied().collect();
                    link.maybe.extend(new);
                }
            }
        }
    }

    /// The files that one uses for sure, each with the names.
    pub fn out_of(&mut self, path: &str) -> Vec<(&'a str, BTreeSet<&'a str>)> {
        let Some(at) = self.at.get(path).copied() else {
            return Vec::new();
        };
        self.load([at].into_iter());
        let file = &self.files[&at];
        let mut out: HashMap<usize, BTreeSet<&str>> = HashMap::new();
        for edge in &file.edges {
            let names = out.entry(edge.to).or_default();
            names.extend(edge.names.iter().map(|(n, _)| *n));
            if let Some(whole) = edge.whole.filter(|w| file.is_clear(w)) {
                let of = file.members.iter().filter(|(of, _, _)| *of == whole);
                names.extend(of.map(|(_, name, _)| *name));
            }
        }
        let says = |to: usize| file.edges.iter().all(|e| e.to != to || e.only_says);
        out.into_iter()
            .filter(|(to, names)| !names.is_empty() || !says(*to))
            .map(|(to, n)| (self.code[to].0, n))
            .collect()
    }

    /// How many files depend on some, by any number of steps. Counts none of `without`.
    pub fn further(&mut self, from: &BTreeSet<&str>, without: &dyn Fn(&str) -> bool) -> usize {
        let mut seen: HashSet<_> = from
            .iter()
            .filter_map(|p| self.at.get(p).copied())
            .collect();
        let mut open: Vec<_> = seen.iter().copied().collect();
        let known = seen.len();
        while let Some(next) = open.pop() {
            let keys = self.keys(next);
            let found = keys.iter().filter_map(|k| self.words.get(&**k)).flatten();
            let found: BTreeSet<_> = found.copied().filter(|i| !seen.contains(i)).collect();
            self.load(found.iter().copied());
            for user in found {
                let uses = self.files[&user]
                    .edges
                    .iter()
                    .any(|e| e.to == next && !e.only_says);
                if uses && !without(self.code[user].0) && seen.insert(user) {
                    open.push(user);
                }
            }
        }
        seen.len() - known
    }
}

/// Does the same with each of many, by several threads, and keeps their order.
pub(crate) fn parallel<T: Sync, R: Send>(all: &[T], one: impl Fn(&T) -> R + Sync) -> Vec<R> {
    // Starting threads takes longer than reading a few files.
    if all.len() < 32 {
        return all.iter().map(one).collect();
    }
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let size = all.len().div_ceil(threads.min(8)).max(1);
    let one = &one;
    std::thread::scope(|s| {
        let parts: Vec<_> = all
            .chunks(size)
            .map(|part| s.spawn(move || part.iter().map(one).collect::<Vec<_>>()))
            .collect();
        parts
            .into_iter()
            .flat_map(|p| p.join().expect("a thread that reads files ended early"))
            .collect()
    })
}
