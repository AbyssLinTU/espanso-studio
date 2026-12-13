use super::*;

#[test]
fn error_body_is_summarized_without_secrets() {
    let m = error_message_from_body(401, r#"{"error":{"message":"Invalid key"}}"#);
    assert!(m.contains("401"));
    assert!(m.contains("Invalid key"));
    assert!(m.contains("Settings"));
}

#[test]
fn request_body_contains_system_and_history() {
    let h = vec![ChatMessage { role: "user".into(), content: "hello".into() }];
    let b = build_request_body("m", "sys", &h);
    assert_eq!(b["stream"], true);
    assert_eq!(b["messages"][0]["role"], "system");
    assert_eq!(b["messages"][1]["content"], "hello");
}

#[test]
fn history_is_filtered_and_capped() {
    let mut msgs = Vec::new();
    for i in 0..30 {
        msgs.push(ChatMessage {
            role: if i % 2 == 0 { "user".into() } else { "assistant".into() },
            content: format!("m{}", i),
        });
    }
    msgs.push(ChatMessage { role: "system".into(), content: "x".into() });
    msgs.push(ChatMessage { role: "user".into(), content: "  ".into() });
    let out = sanitize_history(msgs);
    assert_eq!(out.len(), 12);
    assert_eq!(out.last().unwrap().content, "m29");
}

fn run_items(items: Vec<SseItem>, ok_sends: usize) -> (Result<(), String>, StreamState, Vec<AssistantEvent>) {
    let mut sent = Vec::new();
    let mut state = StreamState::default();
    let mut result = Ok(());
    {
        let mut sink = |ev: AssistantEvent| {
            if sent.len() >= ok_sends {
                return false;
            }
            sent.push(ev);
            true
        };
        for item in items {
            result = handle_item(item, &mut sink, &mut state);
            if result.is_err() || state.finished {
                break;
            }
        }
    }
    (result, state, sent)
}

#[test]
fn done_marker_completes_stream() {
    let (r, st, sent) = run_items(
        vec![
            SseItem::Data(r#"{"choices":[{"delta":{"content":"Hi"}}]}"#.into()),
            SseItem::Done,
        ],
        10,
    );
    assert!(r.is_ok());
    assert!(finalize(&st).is_ok());
    assert_eq!(sent.len(), 1);
}

#[test]
fn finish_reason_completes_stream() {
    let (_, st, _) = run_items(
        vec![SseItem::Data(r#"{"choices":[{"delta":{},"finish_reason":"stop"}]}"#.into())],
        10,
    );
    assert!(finalize(&st).is_ok());
}

#[test]
fn stream_without_marker_is_cut_off() {
    let (_, st, _) = run_items(
        vec![SseItem::Data(r#"{"choices":[{"delta":{"content":"Hi"}}]}"#.into())],
        10,
    );
    assert_eq!(finalize(&st).unwrap_err(), "The response was cut off");
}

#[test]
fn failed_send_stops_streaming() {
    let (r, _, _) = run_items(
        vec![SseItem::Data(r#"{"choices":[{"delta":{"content":"Hi"}}]}"#.into())],
        0,
    );
    assert!(r.is_err());
}

#[test]
fn stream_error_event_is_reported() {
    let (r, _, _) = run_items(vec![SseItem::Data(r#"{"error":{"message":"boom"}}"#.into())], 10);
    assert!(r.unwrap_err().contains("boom"));
}

#[test]
fn stalled_stream_times_out() {
    let mut s = futures_util::stream::pending::<u8>();
    let r = tauri::async_runtime::block_on(next_with_timeout(&mut s, Duration::from_millis(30)));
    assert!(r.unwrap_err().contains("stopped responding"));
}

#[test]
fn ready_stream_item_is_returned() {
    let mut s = futures_util::stream::iter(vec![7u8]);
    let r = tauri::async_runtime::block_on(next_with_timeout(&mut s, Duration::from_secs(1)));
    assert_eq!(r.unwrap(), Some(7));
}

#[test]
fn new_ask_cancels_previous_and_cancel_stops_current() {
    let st = AssistantState::default();
    let (id1, rx1) = st.begin();
    let (id2, rx2) = st.begin();
    assert!(id2 > id1);
    tauri::async_runtime::block_on(wait_cancelled(rx1));
    assert!(!*rx2.borrow());
    st.cancel();
    tauri::async_runtime::block_on(wait_cancelled(rx2));
    st.finish(id2);
}

#[test]
fn finish_of_stale_id_keeps_current() {
    let st = AssistantState::default();
    let (id1, _rx1) = st.begin();
    let (_id2, rx2) = st.begin();
    st.finish(id1);
    st.cancel();
    tauri::async_runtime::block_on(wait_cancelled(rx2));
}
