use super::*;
use crate::index::Chunk;

fn sample(question: &str) -> Trace {
    let mut d = TraceDraft::new();
    d.question = question.into();
    d.finish("ok", None)
}

#[test]
fn store_keeps_last_fifty_newest_first() {
    let s = TraceStore::default();
    for i in 0..60 {
        s.push(sample(&format!("q{}", i)));
    }
    let list = s.list();
    assert_eq!(list.len(), 50);
    assert_eq!(list[0].question, "q59");
    assert_eq!(list[49].question, "q10");
    assert!(list[0].id > list[1].id);
    s.clear();
    assert!(s.list().is_empty());
    let id = s.push(sample("again"));
    assert_eq!(id, 61);
}

#[test]
fn draft_records_first_token_and_truncates_answer() {
    let mut d = TraceDraft::new();
    d.on_delta(&"a".repeat(3000));
    d.on_delta(&"\u{43f}".repeat(2000));
    let t = d.finish("ok", None);
    assert_eq!(t.output_chars, 5000);
    assert_eq!(t.answer.chars().count(), MAX_ANSWER_CHARS);
    assert!(t.first_token_ms.is_some());
}

#[test]
fn draft_without_tokens_has_no_first_token() {
    let t = TraceDraft::new().finish("error", Some("boom".into()));
    assert!(t.first_token_ms.is_none());
    assert_eq!(t.status, "error");
    assert_eq!(t.error.as_deref(), Some("boom"));
}

#[test]
fn draft_copies_hits_with_via() {
    let outcome = SearchOutcome {
        chunks: vec![Chunk {
            source: "a.md".into(),
            heading: "H".into(),
            text: "body".into(),
            score: 0.5,
        }],
        via: vec!["both".into()],
        vectors_used: true,
    };
    let mut d = TraceDraft::new();
    d.set_hits(&outcome);
    let t = d.finish("ok", None);
    assert!(t.vectors_used);
    assert_eq!(t.hits[0].via, "both");
    assert_eq!(t.hits[0].source, "a.md");
}

#[test]
fn trace_serializes_camel_case_without_text_of_chunks() {
    let v = serde_json::to_value(sample("q")).unwrap();
    for k in ["startedAt", "vectorsUsed", "firstTokenMs", "totalMs", "outputChars"] {
        assert!(v.get(k).is_some(), "missing {}", k);
    }
}

#[test]
fn redaction_hides_keys_and_limits_length() {
    let r = redact_all("bad sk-secret and sk-other".into(), &["sk-secret", "", "sk-other"]);
    assert!(!r.contains("sk-secret") && !r.contains("sk-other"));
    let long = redact_all("x".repeat(2000), &[]);
    assert!(long.chars().count() <= MAX_DETAIL_CHARS + 3);
}

#[test]
fn settings_detail_reports_presence_not_value() {
    let cfg = ProviderConfig::default();
    let (ok, d) = settings_detail("Agent", &cfg, true);
    assert!(ok);
    assert!(d.contains("api.openai.com"));
    assert!(d.contains("key present: yes"));
    let (ok, d) = settings_detail("Agent", &cfg, false);
    assert!(!ok);
    assert!(d.contains("key present: no"));
    assert!(d.contains("API key is not set"));
}

#[test]
fn probe_state_measures_stream() {
    let start = Instant::now();
    let mut st = ProbeState::default();
    st.consume(SseItem::Data(r#"{"choices":[{"delta":{"content":"po"}}]}"#.into()), start).unwrap();
    st.consume(SseItem::Data(r#"{"choices":[{"delta":{"content":"ng"}}]}"#.into()), start).unwrap();
    assert!(describe_probe(&st, Duration::from_millis(5)).is_err());
    st.consume(SseItem::Done, start).unwrap();
    let d = describe_probe(&st, Duration::from_millis(5)).unwrap();
    assert!(d.contains("reply: pong"));
    assert!(d.contains("total: 5 ms"));
}

#[test]
fn probe_state_surfaces_errors_and_empty_replies() {
    let start = Instant::now();
    let mut st = ProbeState::default();
    let e = st
        .consume(SseItem::Data(r#"{"error":{"message":"quota"}}"#.into()), start)
        .unwrap_err();
    assert!(e.contains("quota"));
    st.consume(SseItem::Done, start).unwrap();
    assert!(describe_probe(&st, Duration::from_millis(1)).unwrap_err().contains("empty"));
}

#[test]
fn hit_lines_use_source_heading_score_format() {
    let outcome = SearchOutcome {
        chunks: vec![Chunk {
            source: "a.md".into(),
            heading: "Dates".into(),
            text: String::new(),
            score: 0.016393,
        }],
        via: vec!["keyword".into()],
        vectors_used: false,
    };
    assert_eq!(hit_lines(&outcome, 3), vec!["a.md > Dates (0.0164)".to_string()]);
}

#[test]
fn index_detail_flags_mismatch_and_missing_vectors() {
    let cfg = settings::Settings::default();
    let mut status = crate::index::IndexStatus {
        chunks: 10,
        embedded_chunks: 10,
        updated_at: None,
        embedding_model: Some("old-model".into()),
        embedding_base_url: Some("https://api.openai.com/v1".into()),
        vectors_enabled: true,
    };
    let state = index::VectorState {
        index_exists: true,
        status: status.clone(),
        matches_settings: false,
        can_embed: true,
    };
    let (ok, d) = index_detail(&state, &cfg);
    assert!(!ok);
    assert!(d.contains("Mismatch"));
    status.embedding_model = Some(cfg.embeddings.model.clone());
    let state = index::VectorState {
        index_exists: true,
        status: status.clone(),
        matches_settings: true,
        can_embed: true,
    };
    assert!(index_detail(&state, &cfg).0);
    status.vectors_enabled = false;
    status.embedded_chunks = 0;
    let state = index::VectorState {
        index_exists: true,
        status,
        matches_settings: false,
        can_embed: false,
    };
    let (ok, d) = index_detail(&state, &cfg);
    assert!(ok);
    assert!(d.contains("keyword search only"));
}
