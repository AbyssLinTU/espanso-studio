pub use crate::types::chunker::DocChunk;

pub const MAX_CHARS: usize = 3200;
pub const OVERLAP_CHARS: usize = 400;
const BODY_CHARS: usize = MAX_CHARS - OVERLAP_CHARS;

fn is_fence(line: &str) -> bool {
    let t = line.trim_start();
    t.starts_with("```") || t.starts_with("~~~")
}

pub fn chunk_markdown(md: &str) -> Vec<DocChunk> {
    let mut title = String::new();
    let mut heading: Option<String> = None;
    let mut body = String::new();
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut in_fence = false;

    for line in md.lines() {
        if is_fence(line) {
            in_fence = !in_fence;
        }
        if !in_fence {
            if let Some(h) = line.strip_prefix("## ") {
                let name = heading.take().unwrap_or_else(|| {
                    if title.is_empty() {
                        "Introduction".to_string()
                    } else {
                        title.clone()
                    }
                });
                sections.push((name, std::mem::take(&mut body)));
                heading = Some(h.trim().to_string());
                continue;
            }
            if heading.is_none() && title.is_empty() {
                if let Some(t) = line.strip_prefix("# ") {
                    title = t.trim().to_string();
                }
            }
        }
        body.push_str(line);
        body.push('\n');
    }
    let name = heading.unwrap_or_else(|| {
        if title.is_empty() {
            "Introduction".to_string()
        } else {
            title.clone()
        }
    });
    sections.push((name, body));

    let mut out = Vec::new();
    for (name, text) in sections {
        if text.trim().is_empty() {
            continue;
        }
        for piece in split_text(&text) {
            out.push(DocChunk {
                heading: name.clone(),
                text: piece,
            });
        }
    }
    out
}

fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        if is_fence(line) {
            in_fence = !in_fence;
        }
        if !in_fence && line.trim().is_empty() {
            if !cur.trim().is_empty() {
                out.push(std::mem::take(&mut cur));
            } else {
                cur.clear();
            }
            continue;
        }
        cur.push_str(line);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

fn split_hard(p: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    for line in p.lines() {
        let mut rest = line;
        while rest.chars().count() > BODY_CHARS {
            let idx = rest
                .char_indices()
                .nth(BODY_CHARS)
                .map(|(i, _)| i)
                .unwrap_or(rest.len());
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
            out.push(rest[..idx].to_string());
            rest = &rest[idx..];
        }
        if cur.chars().count() + rest.chars().count() + 1 > BODY_CHARS && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
        }
        cur.push_str(rest);
        cur.push('\n');
    }
    if !cur.trim().is_empty() {
        out.push(cur);
    }
    out
}

pub fn split_text(text: &str) -> Vec<String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    if trimmed.chars().count() <= MAX_CHARS {
        return vec![trimmed.to_string()];
    }
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    for p in paragraphs(text) {
        let parts = if p.chars().count() > BODY_CHARS {
            split_hard(&p)
        } else {
            vec![p]
        };
        for part in parts {
            if !cur.is_empty() && cur.chars().count() + part.chars().count() + 1 > BODY_CHARS {
                out.push(cur.trim().to_string());
                cur.clear();
            }
            if !cur.is_empty() {
                cur.push('\n');
            }
            cur.push_str(&part);
        }
    }
    if !cur.trim().is_empty() {
        out.push(cur.trim().to_string());
    }
    with_overlap(out)
}

fn overlap_tail(piece: &str) -> &str {
    let total = piece.chars().count();
    if total <= OVERLAP_CHARS {
        return piece;
    }
    let start = piece
        .char_indices()
        .nth(total - OVERLAP_CHARS)
        .map(|(i, _)| i)
        .unwrap_or(0);
    let tail = &piece[start..];
    match tail.find('\n') {
        Some(i) if i + 1 < tail.len() => &tail[i + 1..],
        _ => tail,
    }
}

fn with_overlap(pieces: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(pieces.len());
    for (i, piece) in pieces.iter().enumerate() {
        if i == 0 {
            out.push(piece.clone());
        } else {
            let tail = overlap_tail(&pieces[i - 1]).trim();
            if tail.is_empty() {
                out.push(piece.clone());
            } else {
                out.push(format!("{}\n{}", tail, piece));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_on_h2_and_keeps_heading() {
        let md = "# Title\n\nintro text\n\n## First\n\nalpha\n\n## Second\n\nbeta\n";
        let c = chunk_markdown(md);
        assert_eq!(c.len(), 3);
        assert_eq!(c[0].heading, "Title");
        assert!(c[0].text.contains("intro text"));
        assert_eq!(c[1].heading, "First");
        assert!(c[1].text.contains("alpha"));
        assert_eq!(c[2].heading, "Second");
        assert!(c[2].text.contains("beta"));
    }

    #[test]
    fn ignores_h2_inside_code_fence() {
        let md = "## One\n\n```\n## not a heading\n```\n\ntail\n";
        let c = chunk_markdown(md);
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].heading, "One");
        assert!(c[0].text.contains("not a heading"));
    }

    #[test]
    fn long_section_is_split_by_paragraph() {
        let para = "word ".repeat(300);
        let md = format!("## Big\n\n{0}\n\n{0}\n\n{0}\n\n{0}\n", para.trim());
        let c = chunk_markdown(&md);
        assert!(c.len() > 1);
        assert!(c.iter().all(|x| x.heading == "Big"));
        assert!(c.iter().all(|x| x.text.chars().count() <= MAX_CHARS));
    }

    #[test]
    fn single_huge_paragraph_is_hard_split() {
        let md = format!("## Huge\n\n{}\n", "x".repeat(MAX_CHARS * 2 + 10));
        let c = chunk_markdown(&md);
        assert!(c.len() >= 3);
        assert!(c.iter().all(|x| x.text.chars().count() <= MAX_CHARS + 1));
    }

    #[test]
    fn consecutive_pieces_share_overlap() {
        let lines: Vec<String> = (0..400).map(|i| format!("line number {i:04} with some text")).collect();
        let pieces = split_text(&lines.join("\n\n"));
        assert!(pieces.len() > 1);
        for pair in pieces.windows(2) {
            let last = pair[0].lines().last().unwrap();
            assert!(pair[1].contains(last));
        }
        assert!(pieces.iter().all(|p| p.chars().count() <= MAX_CHARS));
    }

    #[test]
    fn overlap_tail_is_bounded_and_starts_at_a_line() {
        let piece = format!("{}\n{}", "a".repeat(600), "b".repeat(300));
        let tail = overlap_tail(&piece);
        assert!(tail.chars().count() <= OVERLAP_CHARS);
        assert!(tail.starts_with('b'));
    }

    #[test]
    fn short_text_has_no_overlap() {
        assert_eq!(split_text("one\n\ntwo"), vec!["one\n\ntwo".to_string()]);
    }

    #[test]
    fn empty_sections_are_skipped() {
        let c = chunk_markdown("## A\n\n## B\n\ntext\n");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].heading, "B");
    }
}
