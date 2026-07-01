//! Distributed semantic cache — HTTP peer federation.

use crate::cache::{CacheEntry, CacheStats, SemanticCache};
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PeerConfig {
    pub peers: Vec<String>,
    pub timeout_ms: u64,
    pub serve_port: Option<u16>,
}

impl Default for PeerConfig {
    fn default() -> Self {
        let peers = std::env::var("UTAH_CACHE_PEERS")
            .ok()
            .map(|s| s.split(',').map(|p| p.trim().to_string()).collect())
            .unwrap_or_default();
        Self {
            peers,
            timeout_ms: 3000,
            serve_port: None,
        }
    }
}

pub struct DistributedCache {
    local: SemanticCache,
    config: PeerConfig,
}

impl DistributedCache {
    pub fn new(cache_dir: impl AsRef<Path>, config: PeerConfig) -> Self {
        Self {
            local: SemanticCache::new(cache_dir),
            config,
        }
    }

    pub fn from_env(cache_dir: impl AsRef<Path>) -> Self {
        Self::new(cache_dir, PeerConfig::default())
    }

    pub fn lookup(&mut self, semantic_hash: &str) -> Option<String> {
        if let Some(artifact) = self.local.lookup(semantic_hash) {
            return Some(artifact);
        }

        for peer in &self.config.peers.clone() {
            if let Some(artifact) = self.fetch_peer(peer, semantic_hash) {
                let _ = self.local.store(semantic_hash, &artifact, "distributed");
                return Some(artifact);
            }
        }
        None
    }

    pub fn store(&self, semantic_hash: &str, artifact: &str, dialect_level: &str) -> std::io::Result<()> {
        self.local.store(semantic_hash, artifact, dialect_level)?;
        for peer in &self.config.peers {
            let _ = self.push_peer(peer, semantic_hash, artifact, dialect_level);
        }
        Ok(())
    }

    pub fn stats(&self) -> CacheStats {
        self.local.stats()
    }

    pub fn publish_local_cache(&self, port: u16) -> Result<(), String> {
        let cache_dir = self.local.cache_dir.clone();
        std::thread::spawn(move || serve_cache(&cache_dir, port));
        tracing::info!(port, "distributed cache server started");
        Ok(())
    }

    fn fetch_peer(&self, peer: &str, hash: &str) -> Option<String> {
        let url = format!("{peer}/utah-cache/{hash}");
        ureq::get(&url)
            .call()
            .ok()
            .and_then(|r| r.into_json::<CacheEntry>().ok())
            .map(|e| e.artifact)
    }

    fn push_peer(&self, peer: &str, hash: &str, artifact: &str, dialect: &str) -> Option<()> {
        let url = format!("{peer}/utah-cache/{hash}");
        let entry = CacheEntry {
            semantic_hash: hash.to_string(),
            artifact: artifact.to_string(),
            dialect_level: dialect.to_string(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        ureq::put(&url).send_json(entry).ok()?;
        Some(())
    }
}

fn serve_cache(cache_dir: &Path, port: u16) {
    let cache_dir = cache_dir.to_path_buf();
    let listener = match std::net::TcpListener::bind(format!("127.0.0.1:{port}")) {
        Ok(l) => l,
        Err(e) => {
            tracing::error!("cache server bind failed: {e}");
            return;
        }
    };

    for stream in listener.incoming().flatten() {
        let cache_dir = cache_dir.clone();
        std::thread::spawn(move || handle_cache_request(stream, &cache_dir));
    }
}

fn handle_cache_request(mut stream: std::net::TcpStream, cache_dir: &Path) {
    use std::io::{Read, Write};
    let mut buf = [0u8; 4096];
    let n = stream.read(&mut buf).unwrap_or(0);
    let req = String::from_utf8_lossy(&buf[..n]);

    if let Some(hash) = req.split_whitespace().nth(1).and_then(|p| p.strip_prefix("/utah-cache/")) {
        let hash = hash.split_whitespace().next().unwrap_or(hash);
        let mut cache = SemanticCache::new(cache_dir);

        if req.starts_with("GET") {
            if let Some(artifact) = cache.lookup(hash) {
                let entry = CacheEntry {
                    semantic_hash: hash.to_string(),
                    artifact,
                    dialect_level: "served".into(),
                    timestamp: 0,
                };
                let body = serde_json::to_string(&entry).unwrap_or_default();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
            } else {
                let _ = stream.write_all(b"HTTP/1.1 404 Not Found\r\n\r\n");
            }
        } else if req.starts_with("PUT") {
            if let Some(body_start) = req.find("\r\n\r\n") {
                let body = &req[body_start + 4..];
                if let Ok(entry) = serde_json::from_str::<CacheEntry>(body) {
                    let _ = cache.store(&entry.semantic_hash, &entry.artifact, &entry.dialect_level);
                }
            }
            let _ = stream.write_all(b"HTTP/1.1 204 No Content\r\n\r\n");
        }
    }
}
