//! Normalize one caller-selected, single-line warning. Never retain diagnostic text.
use serde_json::Value;
use std::io::BufRead;
use syn::visit::Visit;
use undercar::{Result, read_blob};

pub const RULE: &str = "clippy::unwrap_used";

pub fn location(at: &str) -> Result<(&str, usize)> {
    let (path, n) = at.rsplit_once(':').ok_or("expected path.rs:line")?;
    let line = n.parse::<usize>()?;
    if !path.ends_with(".rs") || line == 0 || n != line.to_string() || at.len() > 512 {
        return Err("invalid Rust location".into());
    }
    Ok((path, line))
}

// Parse the pinned file without compiling it or expanding macros. A syntax
// match does not establish that the test is enabled or covers this warning.
struct TestAt {
    line: usize,
    names: Vec<String>,
}

impl<'ast> Visit<'ast> for TestAt {
    fn visit_item_fn(&mut self, item: &'ast syn::ItemFn) {
        let sig = &item.sig;
        if sig.fn_token.span.start().line == self.line
            && sig.inputs.is_empty()
            && item
                .attrs
                .iter()
                .any(|attr| matches!(&attr.meta, syn::Meta::Path(p) if p.is_ident("test")))
        {
            self.names.push(sig.ident.to_string());
        }
        syn::visit::visit_item_fn(self, item);
    }
}

pub fn test_anchor(commit: &str, at: &str) -> Result<String> {
    let (path, line) = location(at)?;
    let source = read_blob(commit, path, true)?;
    let file = syn::parse_file(&source).map_err(|_| "cannot parse pinned Rust test file")?;
    let mut search = TestAt {
        line,
        names: Vec::new(),
    };
    search.visit_file(&file);
    match search.names.as_slice() {
        [name] if name.len() <= 128 => Ok(name.clone()),
        _ => Err("expected one #[test] function at the specified line".into()),
    }
}

pub fn verify(commit: &str, at: &str, input: impl BufRead) -> Result<()> {
    let (path, line) = location(at)?;
    let file = read_blob(commit, path, true)?;
    let source = file.lines().nth(line - 1).ok_or("missing source line")?;
    let mut found = false;
    let mut finished = false;
    for row in input.lines() {
        if finished {
            return Err("unexpected output after build-finished".into());
        }
        let event: Value = serde_json::from_str(&row?).map_err(|_| "invalid Cargo JSON")?;
        match event["reason"].as_str() {
            Some("build-finished") if event["success"] == true => finished = true,
            Some("compiler-artifact" | "build-script-executed") => (),
            Some("compiler-message") => {
                let msg = &event["message"];
                if msg["level"] == "error" {
                    return Err("compiler error".into());
                }
                if msg["code"]["code"] != RULE || msg["level"] != "warning" {
                    continue;
                }
                for s in msg["spans"].as_array().ok_or("missing spans")? {
                    if s["is_primary"] == true && s["file_name"] == path && s["line_start"] == line
                    {
                        if found
                            || s["line_end"] != line
                            || s["text"][0]["text"] != source
                            || !s["expansion"].is_null()
                        {
                            return Err("ambiguous or mismatched diagnostic".into());
                        }
                        found = true;
                    }
                }
            }
            _ => return Err("invalid or failed Cargo stream".into()),
        }
    }
    if !finished || !found {
        return Err("need a successful build and one matching warning".into());
    }
    Ok(())
}
