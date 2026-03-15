use neo4rs::{ConfigBuilder, Graph};
use std::sync::Arc;

use super::error::Result;

/// Neo4j database client wrapper.
#[derive(Clone)]
pub struct Neo4jClient {
    graph: Arc<Graph>,
}

impl Neo4jClient {
    /// Create a new Neo4j client connection.
    pub async fn new(uri: &str, username: &str, password: &str) -> Result<Self> {
        let config = ConfigBuilder::default()
            .uri(uri)
            .user(username)
            .password(password)
            .build()?;

        let graph = Graph::connect(config).await?;

        Ok(Self {
            graph: Arc::new(graph),
        })
    }

    /// Get a reference to the underlying graph.
    pub fn graph(&self) -> &Graph {
        &self.graph
    }

    /// Initialize the database schema with constraints and indexes.
    pub async fn init_schema(&self) -> Result<()> {
        let constraints = [
            "CREATE CONSTRAINT resource_id IF NOT EXISTS FOR (r:Resource) REQUIRE r.id IS UNIQUE",
            "CREATE CONSTRAINT endpoint_id IF NOT EXISTS FOR (e:Endpoint) REQUIRE e.id IS UNIQUE",
            "CREATE CONSTRAINT schema_id IF NOT EXISTS FOR (s:Schema) REQUIRE s.id IS UNIQUE",
            "CREATE CONSTRAINT parameter_id IF NOT EXISTS FOR (p:Parameter) REQUIRE p.id IS UNIQUE",
            "CREATE CONSTRAINT healing_event_id IF NOT EXISTS FOR (h:HealingEvent) REQUIRE h.id IS UNIQUE",
            "CREATE CONSTRAINT api_credential_api_name IF NOT EXISTS FOR (c:ApiCredential) REQUIRE c.api_name IS UNIQUE",
        ];

        let indexes = [
            "CREATE INDEX endpoint_path IF NOT EXISTS FOR (e:Endpoint) ON (e.path)",
            "CREATE INDEX endpoint_method IF NOT EXISTS FOR (e:Endpoint) ON (e.method)",
            "CREATE INDEX schema_name IF NOT EXISTS FOR (s:Schema) ON (s.name)",
            "CREATE INDEX parameter_name IF NOT EXISTS FOR (p:Parameter) ON (p.name)",
        ];

        for constraint in constraints {
            self.graph.run(neo4rs::query(constraint)).await?;
        }

        for index in indexes {
            self.graph.run(neo4rs::query(index)).await?;
        }

        // Vector index for semantic endpoint search.
        // Dimension matches the embedding model; defaults to 1024 (bge-m3 / nomic-embed).
        // Override via EMBED_DIMENSIONS env var.
        let dims: usize = std::env::var("EMBED_DIMENSIONS")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(1024);

        let vector_index = format!(
            "CREATE VECTOR INDEX endpoint_embedding IF NOT EXISTS \
             FOR (e:Endpoint) ON (e.embedding) \
             OPTIONS {{indexConfig: {{\
               `vector.dimensions`: {dims}, \
               `vector.similarity_function`: 'cosine'\
             }}}}"
        );
        // Non-fatal: older Neo4j versions may not support vector indexes.
        if let Err(e) = self.graph.run(neo4rs::query(&vector_index)).await {
            tracing::warn!(error = %e, "Could not create endpoint vector index (requires Neo4j 5+)");
        }

        Ok(())
    }
}
