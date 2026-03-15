use std::sync::{Arc, Mutex};
use anyhow::{Context, Result};
use duckdb::{Connection, params};
use tracing::{info, debug};

/// Service for interacting with DuckDB for vector search.
#[derive(Clone)]
pub struct DuckDbService {
    // Wrap in Arc<Mutex> for thread safety across async tasks
    // Since DuckDB is single-threaded for writes by default, this is fine
    // For heavy concurrent reads, we might need a pool, but for now this suffices
    conn: Arc<Mutex<Connection>>,
}

impl DuckDbService {
    /// Create a new DuckDB service.
    pub fn new(path: Option<&str>) -> Result<Self> {
        let path = path.unwrap_or("agent_brain.duckdb").to_string();
        
        let conn = Connection::open(&path)
            .context("Failed to open DuckDB connection")?;
            
        // Initialize schema
        // We use list_cosine_similarity which is built-in to modern DuckDB
        conn.execute_batch(
            "INSTALL vss; LOAD vss; -- Try to load VSS if available, ignore errors if not
             CREATE SEQUENCE IF NOT EXISTS doc_id_seq;
             CREATE TABLE IF NOT EXISTS doc_embeddings (
                id VARCHAR PRIMARY KEY,
                content TEXT,
                source VARCHAR,
                embedding FLOAT[384]
             );"
        ).unwrap_or_else(|e| {
            debug!("Initialization warning (might be re-running): {}", e);
        });

        info!("DuckDB initialized at {}", path);

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// Store a document with its embedding.
    pub async fn store_document(&self, id: String, content: String, source: String, embedding: Vec<f32>) -> Result<()> {
        let service = self.clone();
        
        // Offload blocking DB work to a thread
        tokio::task::spawn_blocking(move || {
            let conn = service.conn.lock().unwrap();
            
            // Format vector as string literal [0.1, 0.2, ...] because binding arrays can be tricky
            let vector_str = format!("[{}]", embedding.iter().map(|f| f.to_string()).collect::<Vec<_>>().join(","));
            
            let sql = format!(
                "INSERT INTO doc_embeddings (id, content, source, embedding) 
                 VALUES (?, ?, ?, {}::FLOAT[384])
                 ON CONFLICT (id) DO UPDATE SET 
                    content = excluded.content, 
                    source = excluded.source, 
                    embedding = excluded.embedding",
                vector_str
            );
            
            conn.execute(&sql, params![id, content, source])
                .context("Failed to insert document")?;
                
            debug!("Stored document {} in DuckDB", id);
            Ok::<_, anyhow::Error>(())
        }).await??;
        
        Ok(())
    }

    /// Search for similar documents.
    pub async fn search(&self, query_embedding: Vec<f32>, limit: usize) -> Result<Vec<(String, String, f32)>> {
        let service = self.clone();
        
        tokio::task::spawn_blocking(move || {
            let conn = service.conn.lock().unwrap();
            
            let vector_str = format!("[{}]", query_embedding.iter().map(|f| f.to_string()).collect::<Vec<_>>().join(","));
            
            // Use array_cosine_similarity (vss) or list_cosine_similarity (native)
            // We'll try list_cosine_similarity first as it's standard
            let sql = format!(
                "SELECT id, content, list_cosine_similarity(embedding, {}::FLOAT[384]) as score 
                 FROM doc_embeddings 
                 ORDER BY score DESC 
                 LIMIT ?",
                vector_str
            );
            
            let mut stmt = conn.prepare(&sql)?;
            let rows = stmt.query_map(params![limit as i64], |row| {
                Ok((
                    row.get::<_, String>(0)?,
                    row.get::<_, String>(1)?,
                    row.get::<_, f32>(2)?,
                ))
            })?;
            
            let mut results = Vec::new();
            for row in rows {
                results.push(row?);
            }
            
            Ok(results)
        }).await?
    }
}
