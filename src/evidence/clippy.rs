//! Normalize one caller-selected, single-line warning. Never retain diagnostic text.
use serde_json::Value;
use std::io::BufRead;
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

pub fn test_anchor(commit: &str, at: &str) -> Result<String> {
    let (path, line) = location(at)?;
    let file = read_blob(commit, path, true)?;
    let mut lines = file.lines().skip(line.saturating_sub(2));
    if line < 2 || lines.next().map(str::trim) != Some("#[test]") {
        return Err("expected a function immediately after #[test]".into());
    }
    let name = lines
        .next()
        .and_then(|s| s.trim_start().strip_prefix("fn "))
        .and_then(|s| s.split_once("()"))
        .map(|(name, _)| name)
        .filter(|s| {
            !s.is_empty()
                && s.len() <= 128
                && s.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')
        })
        .ok_or("expected a simple test function")?;
    Ok(name.into())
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
