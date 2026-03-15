# TODO.md - Agent API Backlog

## Bugs & Enhancements
- [x] **Persist Active Context:** `load_all()` added to `ContextStore`; called at server startup for both stdio and HTTP transports. Rewrote `load_from_neo4j()` to use the proper Resource→Endpoint graph walk instead of broken CONTAINS search.
- [x] **Graph Query Logic:** `graph_query_endpoint` now tries vector (cosine) similarity search first, with automatic fallback to CONTAINS if embeddings are unavailable. Embeddings are generated in a background task after each `ingest_openapi`. Set `OLLAMA_EMBED_MODEL` for a dedicated embed model (e.g. `bge-m3:latest`); otherwise uses the same model as inference.
- [ ] **Browser Integration:** Browser tool fails to connect to extension. Debug daemon/extension handshake.
