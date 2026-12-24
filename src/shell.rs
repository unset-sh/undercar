//! Tells the commands in a shell text from what only looks like one.

/// The single commands in a longer one, as they are written there. Quoted text stays whole, and a
/// command inside of it or of another one stands alone, as in `"$(cat x)"`. Left out are comments
/// and the text after `<<`, which is data and can be a script.
pub(crate) fn commands(text: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    // The quote around this place, and where the text goes.
    let (mut quote, mut at) = (None, 0);
    // The same for what is around each open bracket. Without a place, a new command follows it.
    let mut around: Vec<(Option<char>, Option<usize>)> = Vec::new();
    let (mut last, mut end) = (' ', None);
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        let before = std::mem::replace(&mut last, c);
        let mut next = None;
        match (quote, c) {
            (None | Some('"'), '\\') => {
                // It joins two lines.
                if let Some(below) = rest.strip_prefix('\n') {
                    out[at].push(' ');
                    rest = below;
                    last = ' ';
                    continue;
                }
                out[at].push(c);
                if let Some(c) = rest.chars().next() {
                    out[at].push(c);
                    rest = &rest[c.len_utf8()..];
                }
                // It opens and closes nothing.
                last = 'x';
                continue;
            }
            (None, '#') if before.is_whitespace() => {
                rest = rest.find('\n').map_or("", |at| &rest[at..]);
                continue;
            }
            (None | Some('"'), '(') if quote.is_none() || before == '$' => {
                around.push((quote.take(), (before == '$').then_some(at)));
                next = Some(out.len());
            }
            (None, ')') => {
                let (outer, place) = around.pop().unwrap_or_default();
                quote = outer;
                next = Some(place.unwrap_or(out.len()));
            }
            (None, '|' | ';' | '&' | '\n') => next = Some(out.len()),
            (None, '\'' | '"') => quote = Some(c),
            (Some(q), c) if q == c => quote = None,
            // As in `<<< text`, which is one word and no data below.
            (None, '<') if before == '<' && rest.starts_with('<') => {
                out[at].push(c);
                rest = &rest[1..];
                last = 'x';
            }
            (None, '<') if before == '<' => {
                let word = rest.trim_start_matches(['-', ' ', '\'', '"', '\\']);
                let gap = |c: char| c.is_whitespace() || "'\";|&<>()".contains(c);
                let word = word.split(gap).next().unwrap_or_default();
                // A number is moved by bits and starts no text.
                if word.starts_with(|c: char| c.is_alphabetic() || c == '_') {
                    end = Some(word.to_owned());
                }
            }
            _ => {}
        }
        match next {
            Some(place) => at = place,
            None => out[at].push(c),
        }
        if at == out.len() {
            out.push(String::new());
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
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn commands_are_told_from_text_that_looks_like_one() {
        for (text, want) in [
            ("# don't\ngit add a", &["git add a"][..]),
            (
                "say \"a \\\"b\\\"; c\"; ls",
                &["say \"a \\\"b\\\"; c\"", "ls"],
            ),
            (
                "cat <<'E' > m && ls\nEnd\n E x\nE\npwd",
                &["cat <<'E' > m", "ls", "pwd"],
            ),
            ("cat <<A-1\nx\nA-1\npwd", &["cat <<A-1", "pwd"]),
            ("# a \\\nls \\\n -a", &["ls   -a"]),
            ("cat <<'E'\na \\\nE\nls", &["cat <<'E'", "ls"]),
            ("say \"a << b\"\nls", &["say \"a << b\"", "ls"]),
            ("cat <<< b\nls", &["cat <<< b", "ls"]),
            ("grep \"class A(\" x; ls", &["grep \"class A(\" x", "ls"]),
            ("say \"$(cat a) b; c\"", &["say \"$ b; c\"", "cat a"]),
            (
                "git commit -m \"$(cat <<'E'\n\"it's\nls\nE\n)\" && pwd",
                &["git commit -m \"$\"", "cat <<'E'", "pwd"],
            ),
            ("case x in a) ls;; esac", &["case x in a", "ls", "esac"]),
            ("find \\( -name a \\) -o b", &["find \\( -name a \\) -o b"]),
            ("a ((( b", &["a", "b"]),
        ] {
            let all = commands(text);
            let all = all.iter().map(|c| c.trim()).filter(|c| !c.is_empty());
            assert_eq!(all.collect::<Vec<_>>(), want, "{text}");
        }
    }
}
