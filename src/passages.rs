use pulldown_cmark::{Event, Options, Parser, Tag};

// A search result shows a few lines of a passage, so this only groups what is ranked together.
const GROUP_BYTES: usize = 4096;

pub struct Passage {
    pub path: String,
    pub start: usize,
    pub end: usize,
    pub text: String,
    pub heading: String,
    pub bytes: usize,
}

// Keep source lines verbatim. Only top-level blocks and list items can start a passage.
pub fn split(path: &str, source: &str) -> Vec<Passage> {
    let mut offsets = vec![0];
    offsets.extend(source.match_indices('\n').map(|(i, _)| i + 1));
    if offsets.last() != Some(&source.len()) {
        offsets.push(source.len());
    }
    let mut boundaries = vec![(0, None)];
    let mut depth = 0;
    let mut list = false;
    for (event, span) in Parser::new_ext(
        source,
        Options::ENABLE_TABLES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS,
    )
    .into_offset_iter()
    {
        match event {
            Event::Start(tag) => {
                if depth == 0 || (depth == 1 && list && matches!(tag, Tag::Item)) {
                    let line = offsets.partition_point(|&n| n <= span.start) - 1;
                    let heading = match tag {
                        Tag::Heading { level, .. } => {
                            Some((level as usize, source[span.clone()].trim()))
                        }
                        _ => None,
                    };
                    boundaries.push((line, heading));
                }
                if depth == 0 {
                    list = matches!(tag, Tag::List(_))
                        && source[span.clone()].lines().map(str::len).sum::<usize>() > GROUP_BYTES;
                }
                depth += 1;
            }
            Event::End(_) => depth -= 1,
            _ => {}
        }
    }
    boundaries.push((offsets.len() - 1, None));

    let mut out: Vec<Passage> = Vec::new();
    let mut headings = Vec::new();
    let mut fresh = true;
    for pair in boundaries.windows(2) {
        let (first, heading) = pair[0];
        let last = pair[1].0;
        if let Some((level, title)) = heading {
            headings.retain(|&(n, _)| n < level);
            headings.push((level, title));
            fresh = true;
        }
        let text = &source[offsets[first]..offsets[last]];
        if text.is_empty() {
            continue;
        }
        let bytes = text.lines().map(str::len).sum::<usize>();
        if !fresh
            && let Some(prev) = out.last_mut()
            && prev.bytes + bytes <= GROUP_BYTES
        {
            prev.text.push_str(text);
            prev.end = last;
            prev.bytes += bytes;
        } else {
            out.push(Passage {
                path: path.to_owned(),
                start: first + 1,
                end: last,
                text: text.to_owned(),
                heading: headings
                    .iter()
                    .map(|&(_, s)| s)
                    .collect::<Vec<_>>()
                    .join(" / "),
                bytes,
            });
        }
        fresh = false;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn list_splits_between_items_and_preserves_nested_content() {
        let input = format!(
            "# Policy\r\n- {}\r\n- purge\r\n  - nested\r\n",
            "a".repeat(4080)
        );
        let p = split("a.md", &input);
        assert_eq!(p.len(), 2);
        assert_eq!((p[1].start, p[1].end), (3, 4));
        assert!(p[1].heading.contains("Policy"));
        assert_eq!(p[0].text.clone() + &p[1].text, input);
    }

    #[test]
    fn a_block_that_cannot_be_split_stays_whole() {
        let input = "é".repeat(4096);
        let passages = split("a.md", &input);
        assert_eq!(passages.len(), 1);
        assert_eq!(passages[0].text, input);
    }
}
