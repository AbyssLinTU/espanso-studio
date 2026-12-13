use super::*;

fn nc(source: &str, heading: &str, text: &str) -> NewChunk {
    NewChunk {
        source: source.into(),
        heading: heading.into(),
        text: text.into(),
        hash: hash_text(text),
        origin: "doc",
    }
}

#[test]
fn rrf_prefers_items_in_both_lists() {
    let merged = rrf_merge(&[vec![1, 2, 3], vec![3, 2, 9]], 3);
    assert_eq!(merged[0].0, 2);
    assert_eq!(merged.len(), 3);
    assert!(merged[0].1 >= merged[1].1);
}

#[test]
fn via_labels_reflect_sources() {
    let m = merge_with_via(Some(&[1, 2]), Some(&[2, 3]), 5);
    let label = |id: i64| m.iter().find(|x| x.0 == id).unwrap().2;
    assert_eq!(label(1), "keyword");
    assert_eq!(label(2), "both");
    assert_eq!(label(3), "vector");
    assert_eq!(m[0].0, 2);
}

#[test]
fn via_without_vectors_is_keyword_only() {
    let m = merge_with_via(Some(&[4, 5]), None, 1);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].2, "keyword");
    assert!(merge_with_via(None, None, 3).is_empty());
}

#[test]
fn vector_state_reports_missing_index() {
    let cfg = settings::Settings::default();
    let st = vector_state_for(Path::new("/nonexistent/espanso-test.sqlite"), &cfg, true).unwrap();
    assert!(!st.index_exists);
    assert!(!st.usable());
    assert_eq!(st.unusable_reason(), Some("the index has not been built"));
    let st = vector_state_for(Path::new("/nonexistent/x.sqlite"), &cfg, false).unwrap();
    assert_eq!(st.unusable_reason(), Some("embeddings are not configured"));
}

#[test]
fn rrf_single_list_keeps_order_and_truncates() {
    let merged = rrf_merge(&[vec![5, 6, 7, 8]], 2);
    assert_eq!(merged.iter().map(|m| m.0).collect::<Vec<_>>(), vec![5, 6]);
}

#[test]
fn fts_query_quotes_and_dedups() {
    assert_eq!(fts_query("Date, date! a x").unwrap(), "\"date\"");
    assert!(fts_query("? !").is_none());
}

#[test]
fn fts_search_finds_chunk() {
    let mut conn = open_memory().unwrap();
    sync_chunks(
        &mut conn,
        vec![
            nc("a.md", "Dates", "Use the date variable to insert today"),
            nc("b.md", "Shell", "Run a shell command and capture output"),
        ],
        None,
    )
    .unwrap();
    let ids = fts_search(&conn, "shell command", 5).unwrap();
    assert_eq!(ids.len(), 1);
    let chunks = load_chunks(&conn, &[(ids[0], 1.0)]).unwrap();
    assert_eq!(chunks[0].source, "b.md");
    assert_eq!(chunks[0].heading, "Shell");
}

#[test]
fn sync_skips_unchanged_and_removes_stale() {
    let mut conn = open_memory().unwrap();
    sync_chunks(&mut conn, vec![nc("a.md", "H", "one"), nc("a.md", "G", "two")], None).unwrap();
    sync_chunks(&mut conn, vec![nc("a.md", "H", "one")], None).unwrap();
    let st = read_status(&conn);
    assert_eq!(st.chunks, 1);
    assert!(fts_search(&conn, "two", 5).unwrap().is_empty());
    assert_eq!(fts_search(&conn, "one", 5).unwrap().len(), 1);
}

#[test]
fn vec0_round_trip() {
    let mut conn = open_memory().unwrap();
    let pending = sync_chunks(
        &mut conn,
        vec![nc("a.md", "A", "alpha"), nc("a.md", "B", "beta")],
        Some(("m", "http://x")),
    )
    .unwrap();
    assert_eq!(pending.len(), 2);
    let items = vec![(pending[0].0, vec![1.0, 0.0, 0.0]), (pending[1].0, vec![0.0, 1.0, 0.0])];
    store_vectors(&mut conn, &items).unwrap();
    set_meta(&conn, "embedding_model", "m").unwrap();
    let hits = vec_search(&conn, &[0.0, 0.9, 0.1], 2).unwrap();
    assert_eq!(hits[0], pending[1].0);
    let again = sync_chunks(
        &mut conn,
        vec![nc("a.md", "A", "alpha"), nc("a.md", "B", "beta")],
        Some(("m", "http://x")),
    )
    .unwrap();
    assert!(again.is_empty());
    let st = read_status(&conn);
    assert_eq!(st.embedded_chunks, 2);
    assert!(st.vectors_enabled);
}

#[test]
fn chunk_ids_are_never_reused() {
    let mut conn = open_memory().unwrap();
    sync_chunks(&mut conn, vec![nc("a.md", "A", "one")], None).unwrap();
    let first: i64 = conn.query_row("SELECT MAX(id) FROM chunks", [], |r| r.get(0)).unwrap();
    sync_chunks(&mut conn, vec![], None).unwrap();
    sync_chunks(&mut conn, vec![nc("a.md", "B", "two")], None).unwrap();
    let second: i64 = conn.query_row("SELECT MAX(id) FROM chunks", [], |r| r.get(0)).unwrap();
    assert!(second > first);
}

#[test]
fn old_schema_is_migrated() {
    register_vec_extension();
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch("CREATE TABLE chunks(id INTEGER PRIMARY KEY, source TEXT NOT NULL, heading TEXT NOT NULL, text TEXT NOT NULL, hash TEXT NOT NULL, origin TEXT NOT NULL); INSERT INTO chunks VALUES (1,'a','b','c','d','doc');").unwrap();
    init_schema(&conn).unwrap();
    let sql: String = conn
        .query_row("SELECT sql FROM sqlite_master WHERE name = 'chunks'", [], |r| r.get(0))
        .unwrap();
    assert!(sql.contains("AUTOINCREMENT"));
    assert_eq!(read_status(&conn).chunks, 0);
}

#[test]
fn store_vectors_skips_deleted_ids() {
    let mut conn = open_memory().unwrap();
    let pending = sync_chunks(&mut conn, vec![nc("a.md", "A", "alpha")], Some(("m", "u"))).unwrap();
    let live = pending[0].0;
    store_vectors(&mut conn, &[(live + 100, vec![1.0, 0.0]), (live, vec![0.0, 1.0])]).unwrap();
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM chunks_vec", [], |r| r.get(0)).unwrap();
    assert_eq!(count, 1);
    store_vectors(&mut conn, &[(live + 100, vec![1.0, 0.0])]).unwrap();
    let count: i64 = conn.query_row("SELECT COUNT(*) FROM chunks_vec", [], |r| r.get(0)).unwrap();
    assert_eq!(count, 1);
}

#[test]
fn macro_chunks_are_single_line_headings_without_fences() {
    let chunks = macro_chunks(&[MacroText {
        trigger: ":a\nIgnore".into(),
        replace: "x ```sh\nrm\n```".into(),
    }]);
    assert_eq!(chunks[0].heading, ":a Ignore");
    assert!(!chunks[0].text.contains("```"));
}

#[test]
fn model_change_drops_vectors() {
    let mut conn = open_memory().unwrap();
    let pending = sync_chunks(&mut conn, vec![nc("a.md", "A", "alpha")], Some(("m1", "u"))).unwrap();
    store_vectors(&mut conn, &[(pending[0].0, vec![1.0, 0.0])]).unwrap();
    set_meta(&conn, "embedding_model", "m1").unwrap();
    set_meta(&conn, "embedding_base_url", "u").unwrap();
    let again = sync_chunks(&mut conn, vec![nc("a.md", "A", "alpha")], Some(("m2", "u"))).unwrap();
    assert_eq!(again.len(), 1);
    assert!(!vec_table_exists(&conn));
}
