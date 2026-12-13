use crate::chunker;
use crate::embeddings;
use crate::prompt;
use crate::settings;
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::Duration;
use tauri::path::BaseDirectory;
use tauri::{AppHandle, Manager, State};

const RRF_K: f64 = 60.0;
const CANDIDATES: usize = 20;
const QUERY_EMBED_TIMEOUT: Duration = Duration::from_secs(6);
const INDEX_EMBED_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Default)]
pub struct IndexLock(pub tokio::sync::Mutex<()>);

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct IndexStatus {
    pub chunks: u32,
    pub embedded_chunks: u32,
    pub updated_at: Option<String>,
    pub embedding_model: Option<String>,
    pub embedding_base_url: Option<String>,
    pub vectors_enabled: bool,
}

#[derive(Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct MacroText {
    pub trigger: String,
    pub replace: String,
}

#[derive(Serialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct Chunk {
    pub source: String,
    pub heading: String,
    pub text: String,
    pub score: f64,
}

struct NewChunk {
    source: String,
    heading: String,
    text: String,
    hash: String,
    origin: &'static str,
}

fn register_vec_extension() {
    static INIT: Once = Once::new();
    INIT.call_once(|| unsafe {
        rusqlite::ffi::sqlite3_auto_extension(Some(std::mem::transmute(
            sqlite_vec::sqlite3_vec_init as *const (),
        )));
    });
}

fn open_db(path: &Path) -> Result<Connection, String> {
    register_vec_extension();
    let conn = Connection::open(path).map_err(|e| format!("Cannot open index: {}", e))?;
    init_schema(&conn)?;
    Ok(conn)
}

#[cfg(test)]
fn open_memory() -> Result<Connection, String> {
    register_vec_extension();
    let conn = Connection::open_in_memory().map_err(|e| e.to_string())?;
    init_schema(&conn)?;
    Ok(conn)
}

fn migrate_schema(conn: &Connection) -> Result<(), String> {
    let sql: Option<String> = conn
        .query_row("SELECT sql FROM sqlite_master WHERE type = 'table' AND name = 'chunks'", [], |r| r.get(0))
        .optional()
        .map_err(|e| e.to_string())?;
    if let Some(sql) = sql {
        if !sql.to_uppercase().contains("AUTOINCREMENT") {
            conn.execute_batch(
                "DROP TABLE IF EXISTS chunks_vec;
                DROP TABLE IF EXISTS chunks_fts;
                DROP TABLE IF EXISTS chunks;
                DROP TABLE IF EXISTS meta;",
            )
            .map_err(|e| format!("Cannot upgrade index: {}", e))?;
        }
    }
    Ok(())
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    migrate_schema(conn)?;
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS chunks(
            id INTEGER PRIMARY KEY AUTOINCREMENT,
            source TEXT NOT NULL,
            heading TEXT NOT NULL,
            text TEXT NOT NULL,
            hash TEXT NOT NULL,
            origin TEXT NOT NULL
        );
        CREATE TABLE IF NOT EXISTS meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
        CREATE VIRTUAL TABLE IF NOT EXISTS chunks_fts USING fts5(
            source, heading, text, content='chunks', content_rowid='id'
        );
        CREATE TRIGGER IF NOT EXISTS chunks_ai AFTER INSERT ON chunks BEGIN
            INSERT INTO chunks_fts(rowid, source, heading, text) VALUES (new.id, new.source, new.heading, new.text);
        END;
        CREATE TRIGGER IF NOT EXISTS chunks_ad AFTER DELETE ON chunks BEGIN
            INSERT INTO chunks_fts(chunks_fts, rowid, source, heading, text) VALUES ('delete', old.id, old.source, old.heading, old.text);
        END;",
    )
    .map_err(|e| format!("Cannot prepare index: {}", e))
}

fn get_meta(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()
        .ok()
        .flatten()
}

fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<(), String> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )
    .map(|_| ())
    .map_err(|e| e.to_string())
}

fn vec_table_exists(conn: &Connection) -> bool {
    conn.query_row(
        "SELECT 1 FROM sqlite_master WHERE name = 'chunks_vec'",
        [],
        |_| Ok(()),
    )
    .optional()
    .map(|o| o.is_some())
    .unwrap_or(false)
}

fn drop_vectors(conn: &Connection) -> Result<(), String> {
    conn.execute_batch("DROP TABLE IF EXISTS chunks_vec;")
        .map_err(|e| e.to_string())?;
    conn.execute(
        "DELETE FROM meta WHERE key IN ('embedding_model', 'embedding_base_url', 'dimension')",
        [],
    )
    .map_err(|e| e.to_string())?;
    Ok(())
}

fn ensure_vec_table(conn: &Connection, dim: usize) -> Result<(), String> {
    if let Some(existing) = get_meta(conn, "dimension").and_then(|d| d.parse::<usize>().ok()) {
        if existing != dim {
            return Err(format!(
                "Embedding dimension changed from {} to {}. Rebuild the index.",
                existing, dim
            ));
        }
    }
    conn.execute_batch(&format!(
        "CREATE VIRTUAL TABLE IF NOT EXISTS chunks_vec USING vec0(embedding float[{}]);",
        dim
    ))
    .map_err(|e| format!("Cannot create vector table: {}", e))?;
    set_meta(conn, "dimension", &dim.to_string())
}

fn vec_bytes(v: &[f32]) -> Vec<u8> {
    v.iter().flat_map(|f| f.to_le_bytes()).collect()
}

fn store_vectors(conn: &mut Connection, items: &[(i64, Vec<f32>)]) -> Result<(), String> {
    let mut live: Vec<&(i64, Vec<f32>)> = Vec::new();
    for item in items {
        let exists = conn
            .query_row("SELECT 1 FROM chunks WHERE id = ?1", [item.0], |_| Ok(()))
            .optional()
            .map_err(|e| e.to_string())?
            .is_some();
        if exists {
            live.push(item);
        }
    }
    let Some(first) = live.first() else {
        return Ok(());
    };
    ensure_vec_table(conn, first.1.len())?;
    let tx = conn.transaction().map_err(|e| e.to_string())?;
    {
        let mut del = tx
            .prepare("DELETE FROM chunks_vec WHERE rowid = ?1")
            .map_err(|e| e.to_string())?;
        let mut ins = tx
            .prepare("INSERT INTO chunks_vec(rowid, embedding) VALUES (?1, ?2)")
            .map_err(|e| e.to_string())?;
        for (id, v) in live {
            del.execute([id]).map_err(|e| e.to_string())?;
            ins.execute(params![id, vec_bytes(v)]).map_err(|e| e.to_string())?;
        }
    }
    tx.commit().map_err(|e| e.to_string())
}

fn hash_text(text: &str) -> String {
    let mut h = Sha256::new();
    h.update(text.as_bytes());
    h.finalize().iter().map(|b| format!("{:02x}", b)).collect()
}

fn chunk_key(source: &str, heading: &str, hash: &str, origin: &str) -> String {
    format!("{}\u{1f}{}\u{1f}{}\u{1f}{}", origin, source, heading, hash)
}

fn insert_chunk(conn: &Connection, c: &NewChunk) -> Result<i64, String> {
    conn.execute(
        "INSERT INTO chunks(source, heading, text, hash, origin) VALUES (?1, ?2, ?3, ?4, ?5)",
        params![c.source, c.heading, c.text, c.hash, c.origin],
    )
    .map_err(|e| e.to_string())?;
    Ok(conn.last_insert_rowid())
}

fn sync_chunks(
    conn: &mut Connection,
    wanted: Vec<NewChunk>,
    embedding: Option<(&str, &str)>,
) -> Result<Vec<(i64, String)>, String> {
    let tx = conn.transaction().map_err(|e| e.to_string())?;

    if let Some((model, base_url)) = embedding {
        let same = get_meta(&tx, "embedding_model").as_deref() == Some(model)
            && get_meta(&tx, "embedding_base_url").as_deref() == Some(base_url);
        if !same {
            drop_vectors(&tx)?;
        }
    }

    let mut seen = HashSet::new();
    let wanted: Vec<NewChunk> = wanted
        .into_iter()
        .filter(|c| seen.insert(chunk_key(&c.source, &c.heading, &c.hash, c.origin)))
        .collect();
    let keep: HashSet<String> = wanted
        .iter()
        .map(|c| chunk_key(&c.source, &c.heading, &c.hash, c.origin))
        .collect();

    let existing: Vec<(i64, String)> = {
        let mut stmt = tx
            .prepare("SELECT id, source, heading, hash, origin FROM chunks")
            .map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let (id, s, h, ha, o): (i64, String, String, String, String) =
                    (r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?);
                Ok((id, chunk_key(&s, &h, &ha, &o)))
            })
            .map_err(|e| e.to_string())?;
        rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())?
    };
    let has_vec = vec_table_exists(&tx);
    let mut present = HashSet::new();
    for (id, key) in &existing {
        if keep.contains(key) {
            present.insert(key.clone());
        } else {
            tx.execute("DELETE FROM chunks WHERE id = ?1", [id])
                .map_err(|e| e.to_string())?;
            if has_vec {
                tx.execute("DELETE FROM chunks_vec WHERE rowid = ?1", [id])
                    .map_err(|e| e.to_string())?;
            }
        }
    }
    for c in &wanted {
        if !present.contains(&chunk_key(&c.source, &c.heading, &c.hash, c.origin)) {
            insert_chunk(&tx, c)?;
        }
    }

    let mut pending = Vec::new();
    if embedding.is_some() {
        let sql = if vec_table_exists(&tx) {
            "SELECT id, heading, text FROM chunks WHERE id NOT IN (SELECT rowid FROM chunks_vec)"
        } else {
            "SELECT id, heading, text FROM chunks"
        };
        let mut stmt = tx.prepare(sql).map_err(|e| e.to_string())?;
        let rows = stmt
            .query_map([], |r| {
                let id: i64 = r.get(0)?;
                let h: String = r.get(1)?;
                let t: String = r.get(2)?;
                Ok((id, format!("{}\n\n{}", h, t)))
            })
            .map_err(|e| e.to_string())?;
        for r in rows {
            pending.push(r.map_err(|e| e.to_string())?);
        }
    }
    tx.commit().map_err(|e| e.to_string())?;
    Ok(pending)
}

fn read_status(conn: &Connection) -> IndexStatus {
    let chunks: i64 = conn
        .query_row("SELECT COUNT(*) FROM chunks", [], |r| r.get(0))
        .unwrap_or(0);
    let has_vec = vec_table_exists(conn);
    let embedded: i64 = if has_vec {
        conn.query_row("SELECT COUNT(*) FROM chunks_vec", [], |r| r.get(0))
            .unwrap_or(0)
    } else {
        0
    };
    let model = get_meta(conn, "embedding_model");
    IndexStatus {
        chunks: chunks as u32,
        embedded_chunks: embedded as u32,
        updated_at: get_meta(conn, "updated_at"),
        vectors_enabled: has_vec && model.is_some(),
        embedding_base_url: get_meta(conn, "embedding_base_url"),
        embedding_model: model,
    }
}

fn empty_status() -> IndexStatus {
    IndexStatus {
        chunks: 0,
        embedded_chunks: 0,
        updated_at: None,
        embedding_model: None,
        embedding_base_url: None,
        vectors_enabled: false,
    }
}

fn db_path(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir.join("assistant-index.sqlite"))
}

fn docs_dir(app: &AppHandle) -> Option<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    for rel in ["docs", "_up_/docs"] {
        if let Ok(p) = app.path().resolve(rel, BaseDirectory::Resource) {
            candidates.push(p);
        }
    }
    candidates.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("docs"));
    candidates.into_iter().find(|p| p.is_dir())
}

fn load_doc_chunks(dir: &Path) -> Vec<NewChunk> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir)
        .map(|rd| {
            rd.filter_map(|e| e.ok())
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "md").unwrap_or(false))
                .collect()
        })
        .unwrap_or_default();
    files.sort();
    let mut out = Vec::new();
    for f in files {
        let Ok(content) = fs::read_to_string(&f) else {
            continue;
        };
        let name = f
            .file_name()
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_default();
        for c in chunker::chunk_markdown(&content) {
            out.push(NewChunk {
                hash: hash_text(&c.text),
                source: name.clone(),
                heading: c.heading,
                text: c.text,
                origin: "doc",
            });
        }
    }
    out
}

fn macro_chunks(macros: &[MacroText]) -> Vec<NewChunk> {
    let mut out = Vec::new();
    for m in macros {
        if m.trigger.trim().is_empty() {
            continue;
        }
        let full = prompt::neutralise_fences(&format!(
            "Trigger: {}\nReplacement:\n{}",
            prompt::one_line(&m.trigger),
            m.replace
        ));
        for piece in chunker::split_text(&full) {
            out.push(NewChunk {
                hash: hash_text(&piece),
                source: "my macros".to_string(),
                heading: prompt::one_line(&m.trigger),
                text: piece,
                origin: "macro",
            });
        }
    }
    out
}

fn blocking<T, F>(f: F) -> impl std::future::Future<Output = Result<T, String>>
where
    T: Send + 'static,
    F: FnOnce() -> Result<T, String> + Send + 'static,
{
    let handle = tauri::async_runtime::spawn_blocking(f);
    async move { handle.await.map_err(|e| e.to_string())? }
}

#[tauri::command]
pub async fn index_status(app: AppHandle) -> Result<IndexStatus, String> {
    let path = db_path(&app)?;
    blocking(move || {
        if !path.exists() {
            return Ok(empty_status());
        }
        let conn = open_db(&path)?;
        Ok(read_status(&conn))
    })
    .await
}

#[tauri::command]
pub async fn rebuild_index(
    app: AppHandle,
    lock: State<'_, IndexLock>,
    macros: Vec<MacroText>,
) -> Result<IndexStatus, String> {
    let _guard = lock.0.lock().await;
    rebuild_locked(&app, macros).await
}

pub async fn ensure_index(app: &AppHandle) -> Result<(), String> {
    let path = db_path(app)?;
    if path.exists() {
        return Ok(());
    }
    let lock = app.state::<IndexLock>();
    let _guard = lock.0.lock().await;
    if path.exists() {
        return Ok(());
    }
    rebuild_locked(app, Vec::new()).await.map(|_| ())
}

async fn rebuild_locked(app: &AppHandle, macros: Vec<MacroText>) -> Result<IndexStatus, String> {
    let path = db_path(app)?;
    let cfg = settings::load_settings(app);
    let key = settings::api_key_async("embeddings").await?;
    let mut wanted = match docs_dir(app) {
        Some(dir) => load_doc_chunks(&dir),
        None => Vec::new(),
    };
    if cfg.include_macros {
        wanted.extend(macro_chunks(&macros));
    }
    let embed_cfg = if key.is_some() || settings::allows_empty_key(&cfg.embeddings.preset) {
        Some(cfg.embeddings.clone())
    } else {
        None
    };

    let model = embed_cfg.as_ref().map(|c| c.model.clone());
    let base = embed_cfg.as_ref().map(|c| c.base_url.trim().to_string());
    let (m2, b2) = (model.clone(), base.clone());
    let p2 = path.clone();
    let pending = blocking(move || {
        let mut conn = open_db(&p2)?;
        let emb = match (&m2, &b2) {
            (Some(m), Some(b)) => Some((m.as_str(), b.as_str())),
            _ => None,
        };
        let pending = sync_chunks(&mut conn, wanted, emb)?;
        if emb.is_none() {
            set_meta(&conn, "updated_at", &now(&conn))?;
        }
        Ok(pending)
    })
    .await?;

    if let Some(ecfg) = embed_cfg {
        if !pending.is_empty() {
            let inputs: Vec<String> = pending.iter().map(|(_, t)| t.clone()).collect();
            let vectors = embeddings::embed_all(
                &ecfg.base_url,
                &ecfg.model,
                key.as_deref(),
                &inputs,
                INDEX_EMBED_TIMEOUT,
            )
            .await
            .map_err(|e| format!("Text search index is ready, but embeddings failed: {}", e))?;
            let items: Vec<(i64, Vec<f32>)> = pending.iter().map(|(id, _)| *id).zip(vectors).collect();
            let (m, b) = (ecfg.model.clone(), ecfg.base_url.trim().to_string());
            let p3 = path.clone();
            blocking(move || {
                let mut conn = open_db(&p3)?;
                store_vectors(&mut conn, &items)?;
                set_meta(&conn, "embedding_model", &m)?;
                set_meta(&conn, "embedding_base_url", &b)?;
                set_meta(&conn, "updated_at", &now(&conn))
            })
            .await?;
        } else {
            let (m, b) = (ecfg.model.clone(), ecfg.base_url.trim().to_string());
            let p3 = path.clone();
            blocking(move || {
                let conn = open_db(&p3)?;
                if vec_table_exists(&conn) {
                    set_meta(&conn, "embedding_model", &m)?;
                    set_meta(&conn, "embedding_base_url", &b)?;
                }
                set_meta(&conn, "updated_at", &now(&conn))
            })
            .await?;
        }
    }

    blocking(move || {
        let conn = open_db(&path)?;
        Ok(read_status(&conn))
    })
    .await
}

fn now(conn: &Connection) -> String {
    conn.query_row("SELECT strftime('%Y-%m-%dT%H:%M:%SZ', 'now')", [], |r| r.get(0))
        .unwrap_or_default()
}

#[tauri::command]
pub async fn clear_index(app: AppHandle, lock: State<'_, IndexLock>) -> Result<IndexStatus, String> {
    let _guard = lock.0.lock().await;
    let path = db_path(&app)?;
    blocking(move || {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let mut p = path.clone().into_os_string();
            p.push(suffix);
            let p = PathBuf::from(p);
            if p.exists() {
                fs::remove_file(&p).map_err(|e| format!("Cannot remove index: {}", e))?;
            }
        }
        Ok(empty_status())
    })
    .await
}

fn fts_query(query: &str) -> Option<String> {
    let mut seen = HashSet::new();
    let tokens: Vec<String> = query
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| t.chars().count() >= 2)
        .map(|t| t.to_lowercase())
        .filter(|t| seen.insert(t.clone()))
        .take(24)
        .map(|t| format!("\"{}\"", t))
        .collect();
    if tokens.is_empty() {
        None
    } else {
        Some(tokens.join(" OR "))
    }
}

fn fts_search(conn: &Connection, query: &str, limit: usize) -> Result<Vec<i64>, String> {
    let Some(q) = fts_query(query) else {
        return Ok(Vec::new());
    };
    let mut stmt = conn
        .prepare("SELECT rowid FROM chunks_fts WHERE chunks_fts MATCH ?1 ORDER BY bm25(chunks_fts) LIMIT ?2")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![q, limit as i64], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn vec_search(conn: &Connection, query: &[f32], limit: usize) -> Result<Vec<i64>, String> {
    if !vec_table_exists(conn) {
        return Ok(Vec::new());
    }
    let mut stmt = conn
        .prepare("SELECT rowid FROM chunks_vec WHERE embedding MATCH ?1 AND k = ?2 ORDER BY distance")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map(params![vec_bytes(query), limit as i64], |r| r.get::<_, i64>(0))
        .map_err(|e| e.to_string())?;
    rows.collect::<Result<Vec<_>, _>>().map_err(|e| e.to_string())
}

fn rrf_merge(lists: &[Vec<i64>], k: usize) -> Vec<(i64, f64)> {
    let mut scores: HashMap<i64, f64> = HashMap::new();
    for list in lists {
        for (rank, id) in list.iter().enumerate() {
            *scores.entry(*id).or_insert(0.0) += 1.0 / (RRF_K + rank as f64 + 1.0);
        }
    }
    let mut out: Vec<(i64, f64)> = scores.into_iter().collect();
    out.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal).then(a.0.cmp(&b.0)));
    out.truncate(k);
    out
}

fn load_chunks(conn: &Connection, ranked: &[(i64, f64)]) -> Result<Vec<Chunk>, String> {
    let mut stmt = conn
        .prepare("SELECT source, heading, text FROM chunks WHERE id = ?1")
        .map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for (id, score) in ranked {
        let row = stmt
            .query_row([id], |r| {
                Ok(Chunk {
                    source: r.get(0)?,
                    heading: r.get(1)?,
                    text: r.get(2)?,
                    score: *score,
                })
            })
            .optional()
            .map_err(|e| e.to_string())?;
        if let Some(c) = row {
            out.push(c);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SearchMode {
    Keywords,
    Vectors,
    Hybrid,
}

#[derive(Default, Clone, Debug)]
pub struct SearchOutcome {
    pub chunks: Vec<Chunk>,
    pub via: Vec<String>,
    pub vectors_used: bool,
}

#[derive(Clone, Debug)]
pub struct VectorState {
    pub index_exists: bool,
    pub status: IndexStatus,
    pub matches_settings: bool,
    pub can_embed: bool,
}

impl VectorState {
    pub fn usable(&self) -> bool {
        self.status.vectors_enabled && self.matches_settings && self.can_embed
    }

    pub fn unusable_reason(&self) -> Option<&'static str> {
        if !self.can_embed {
            Some("embeddings are not configured")
        } else if !self.index_exists {
            Some("the index has not been built")
        } else if !self.status.vectors_enabled {
            Some("the index has no vectors")
        } else if !self.matches_settings {
            Some("the index vectors do not match the current embedding settings")
        } else {
            None
        }
    }
}

fn via_label(in_keywords: bool, in_vectors: bool) -> &'static str {
    match (in_keywords, in_vectors) {
        (true, true) => "both",
        (false, true) => "vector",
        _ => "keyword",
    }
}

fn merge_with_via(keywords: Option<&[i64]>, vectors: Option<&[i64]>, k: usize) -> Vec<(i64, f64, &'static str)> {
    let mut lists: Vec<Vec<i64>> = Vec::new();
    if let Some(l) = keywords {
        lists.push(l.to_vec());
    }
    if let Some(l) = vectors {
        lists.push(l.to_vec());
    }
    rrf_merge(&lists, k)
        .into_iter()
        .map(|(id, score)| {
            let in_k = keywords.map(|l| l.contains(&id)).unwrap_or(false);
            let in_v = vectors.map(|l| l.contains(&id)).unwrap_or(false);
            (id, score, via_label(in_k, in_v))
        })
        .collect()
}

fn vector_state_for(path: &Path, cfg: &settings::Settings, can_embed: bool) -> Result<VectorState, String> {
    if !path.exists() {
        return Ok(VectorState {
            index_exists: false,
            status: empty_status(),
            matches_settings: false,
            can_embed,
        });
    }
    let conn = open_db(path)?;
    let status = read_status(&conn);
    let matches_settings = status.embedding_model.as_deref() == Some(cfg.embeddings.model.as_str())
        && status.embedding_base_url.as_deref() == Some(cfg.embeddings.base_url.trim());
    Ok(VectorState {
        index_exists: true,
        status,
        matches_settings,
        can_embed,
    })
}

pub async fn vector_state(app: &AppHandle) -> Result<VectorState, String> {
    let path = db_path(app)?;
    let cfg = settings::load_settings(app);
    let key = settings::api_key_async("embeddings").await.unwrap_or(None);
    let can_embed = key.is_some() || settings::allows_empty_key(&cfg.embeddings.preset);
    blocking(move || vector_state_for(&path, &cfg, can_embed)).await
}

pub async fn search_with_mode(
    app: &AppHandle,
    query: &str,
    k: usize,
    mode: SearchMode,
) -> Result<SearchOutcome, String> {
    let path = db_path(app)?;
    if !path.exists() || query.trim().is_empty() || k == 0 {
        return Ok(SearchOutcome::default());
    }
    let cfg = settings::load_settings(app);
    let key = settings::api_key_async("embeddings").await.unwrap_or(None);
    let can_embed = key.is_some() || settings::allows_empty_key(&cfg.embeddings.preset);

    let state = {
        let (p, c) = (path.clone(), cfg.clone());
        blocking(move || vector_state_for(&p, &c, can_embed)).await?
    };

    let mut query_vec: Option<Vec<f32>> = None;
    let mut embed_error: Option<String> = None;
    if mode != SearchMode::Keywords && state.usable() {
        match embeddings::embed_all(
            &cfg.embeddings.base_url,
            &cfg.embeddings.model,
            key.as_deref(),
            &[query.to_string()],
            QUERY_EMBED_TIMEOUT,
        )
        .await
        {
            Ok(mut v) => query_vec = v.pop(),
            Err(e) => {
                log::warn!("query embedding failed, using text search only: {}", e);
                embed_error = Some(e);
            }
        }
    }
    if mode == SearchMode::Vectors && query_vec.is_none() {
        return Err(match (embed_error, state.unusable_reason()) {
            (Some(e), _) => format!("Query embedding failed: {}", e),
            (None, Some(r)) => format!("Vector search is not available: {}", r),
            (None, None) => "Vector search is not available".to_string(),
        });
    }

    let q = query.to_string();
    blocking(move || {
        let conn = open_db(&path)?;
        let keywords = if mode == SearchMode::Vectors {
            None
        } else {
            Some(fts_search(&conn, &q, CANDIDATES)?)
        };
        let vectors = match &query_vec {
            Some(v) => match vec_search(&conn, v, CANDIDATES) {
                Ok(ids) => Some(ids),
                Err(e) if mode == SearchMode::Vectors => return Err(e),
                Err(_) => None,
            },
            None => None,
        };
        let merged = merge_with_via(keywords.as_deref(), vectors.as_deref(), k);
        let mut out = SearchOutcome {
            vectors_used: vectors.is_some(),
            ..SearchOutcome::default()
        };
        for (id, score, via) in merged {
            if let Some(chunk) = load_chunks(&conn, &[(id, score)])?.pop() {
                out.chunks.push(chunk);
                out.via.push(via.to_string());
            }
        }
        Ok(out)
    })
    .await
}

#[cfg(test)]
mod tests {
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
}
