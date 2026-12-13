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
