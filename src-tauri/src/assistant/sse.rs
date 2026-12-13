use serde_json::Value;

#[derive(Default)]
pub struct SseParser {
    buf: Vec<u8>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum SseItem {
    Data(String),
    Done,
}

impl SseParser {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn push(&mut self, bytes: &[u8]) -> Vec<SseItem> {
        self.buf.extend_from_slice(bytes);
        let mut items = Vec::new();
        while let Some((end, sep_len)) = find_boundary(&self.buf) {
            let block: Vec<u8> = self.buf.drain(..end + sep_len).take(end).collect();
            if let Some(item) = parse_block(&String::from_utf8_lossy(&block)) {
                items.push(item);
            }
        }
        items
    }

    pub fn buffered(&self) -> usize {
        self.buf.len()
    }

    pub fn finish(&mut self) -> Vec<SseItem> {
        let rest = std::mem::take(&mut self.buf);
        parse_block(&String::from_utf8_lossy(&rest)).into_iter().collect()
    }
}

fn find_boundary(buf: &[u8]) -> Option<(usize, usize)> {
    let mut i = 0;
    while i < buf.len() {
        if buf[i] == b'\n' {
            if buf.get(i + 1) == Some(&b'\n') {
                return Some((i, 2));
            }
            if buf.get(i + 1) == Some(&b'\r') && buf.get(i + 2) == Some(&b'\n') {
                return Some((i, 3));
            }
        } else if buf[i] == b'\r' && buf.get(i + 1) == Some(&b'\n') {
            if buf.get(i + 2) == Some(&b'\r') && buf.get(i + 3) == Some(&b'\n') {
                return Some((i, 4));
            }
            if buf.get(i + 2) == Some(&b'\n') {
                return Some((i, 3));
            }
        }
        i += 1;
    }
    None
}

fn parse_block(block: &str) -> Option<SseItem> {
    let mut data: Vec<&str> = Vec::new();
    for line in block.lines() {
        if line.is_empty() || line.starts_with(':') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("data:") {
            data.push(rest.strip_prefix(' ').unwrap_or(rest));
        }
    }
    if data.is_empty() {
        return None;
    }
    let joined = data.join("\n");
    if joined.trim() == "[DONE]" {
        Some(SseItem::Done)
    } else {
        Some(SseItem::Data(joined))
    }
}

pub fn extract_delta(data: &str) -> Option<String> {
    let v: Value = serde_json::from_str(data).ok()?;
    let text = v
        .get("choices")?
        .get(0)?
        .get("delta")?
        .get("content")?
        .as_str()?;
    if text.is_empty() {
        None
    } else {
        Some(text.to_string())
    }
}

pub(crate) fn extract_stream_error(data: &str) -> Option<String> {
    let v: Value = serde_json::from_str(data).ok()?;
    match v.get("error")? {
        Value::Null | Value::Bool(false) => None,
        Value::String(s) if s.trim().is_empty() => None,
        Value::String(s) => Some(s.clone()),
        Value::Object(o) if o.is_empty() => None,
        Value::Array(a) if a.is_empty() => None,
        err => match err.get("message").and_then(|m| m.as_str()) {
            Some(m) if !m.trim().is_empty() => Some(m.to_string()),
            _ => Some(err.to_string()),
        },
    }
}

pub(crate) fn has_finish_reason(data: &str) -> bool {
    serde_json::from_str::<Value>(data)
        .ok()
        .and_then(|v| {
            v.get("choices")?
                .get(0)?
                .get("finish_reason")?
                .as_str()
                .map(|s| !s.is_empty())
        })
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn data(items: Vec<SseItem>) -> Vec<String> {
        items
            .into_iter()
            .filter_map(|i| match i {
                SseItem::Data(d) => Some(d),
                SseItem::Done => None,
            })
            .collect()
    }

    #[test]
    fn parses_single_event() {
        let mut p = SseParser::new();
        let out = p.push(b"data: {\"a\":1}\n\n");
        assert_eq!(out, vec![SseItem::Data("{\"a\":1}".into())]);
    }

    #[test]
    fn handles_partial_chunks() {
        let mut p = SseParser::new();
        assert!(p.push(b"data: {\"a\"").is_empty());
        assert!(p.push(b":1}\n").is_empty());
        let out = p.push(b"\ndata: [DONE]\n\n");
        assert_eq!(out, vec![SseItem::Data("{\"a\":1}".into()), SseItem::Done]);
    }

    #[test]
    fn handles_crlf_boundaries() {
        let mut p = SseParser::new();
        let out = p.push(b"data: one\r\n\r\ndata: two\r\n\r\n");
        assert_eq!(data(out), vec!["one".to_string(), "two".to_string()]);
    }

    #[test]
    fn ignores_keepalive_comments_and_other_fields() {
        let mut p = SseParser::new();
        let out = p.push(b": keep-alive\n\nevent: message\ndata: x\n\n");
        assert_eq!(out, vec![SseItem::Data("x".into())]);
    }

    #[test]
    fn splits_multibyte_characters_across_chunks() {
        let full = "data: {\"t\":\"\u{43f}\u{440}\"}\n\n".as_bytes().to_vec();
        let cut = full.iter().position(|b| *b >= 0x80).unwrap() + 1;
        let mut p = SseParser::new();
        assert!(p.push(&full[..cut]).is_empty());
        let out = p.push(&full[cut..]);
        assert_eq!(out, vec![SseItem::Data("{\"t\":\"\u{43f}\u{440}\"}".into())]);
    }

    #[test]
    fn finish_flushes_trailing_event() {
        let mut p = SseParser::new();
        assert!(p.push(b"data: tail").is_empty());
        assert_eq!(p.finish(), vec![SseItem::Data("tail".into())]);
    }

    #[test]
    fn extracts_delta_text() {
        let d = r#"{"choices":[{"delta":{"content":"Hi"}}]}"#;
        assert_eq!(extract_delta(d), Some("Hi".to_string()));
        assert_eq!(extract_delta(r#"{"choices":[{"delta":{"role":"assistant"}}]}"#), None);
        assert_eq!(extract_delta(r#"{"choices":[{"delta":{"content":""}}]}"#), None);
        assert_eq!(extract_delta("not json"), None);
        assert_eq!(extract_delta(r#"{"choices":[]}"#), None);
    }

    #[test]
    fn detects_stream_errors() {
        assert_eq!(
            extract_stream_error(r#"{"error":{"message":"boom"}}"#),
            Some("boom".to_string())
        );
        assert_eq!(extract_stream_error(r#"{"choices":[]}"#), None);
    }

    #[test]
    fn null_and_empty_stream_errors_are_ignored() {
        assert_eq!(extract_stream_error(r#"{"error":null,"choices":[]}"#), None);
        assert_eq!(extract_stream_error(r#"{"error":""}"#), None);
        assert_eq!(extract_stream_error(r#"{"error":{}}"#), None);
        assert_eq!(extract_stream_error(r#"{"error":false}"#), None);
        assert_eq!(extract_stream_error(r#"{"error":"bad"}"#), Some("bad".to_string()));
        assert!(extract_stream_error(r#"{"error":{"code":5}}"#).is_some());
    }

    #[test]
    fn finish_reason_detection() {
        assert!(has_finish_reason(r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#));
        assert!(!has_finish_reason(r#"{"choices":[{"delta":{},"finish_reason":null}]}"#));
        assert!(!has_finish_reason(r#"{"choices":[{"delta":{"content":"a"}}]}"#));
    }

    #[test]
    fn parser_reports_buffered_bytes() {
        let mut p = SseParser::new();
        p.push(b"data: abc");
        assert_eq!(p.buffered(), 9);
    }
}
