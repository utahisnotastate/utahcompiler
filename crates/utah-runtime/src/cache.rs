use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::{Path, PathBuf};

/// Content-addressable semantic cache for micro-AST delta compilation.
pub struct SemanticCache {
    pub cache_dir: PathBuf,
    hits: usize,
    misses: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CacheEntry {
    pub semantic_hash: String,
    pub artifact: String,
    pub dialect_level: String,
    pub timestamp: u64,
}

impl SemanticCache {
    pub fn new(cache_dir: impl AsRef<Path>) -> Self {
        let cache_dir = cache_dir.as_ref().to_path_buf();
        let _ = fs::create_dir_all(&cache_dir);
        Self {
            cache_dir,
            hits: 0,
            misses: 0,
        }
    }

    pub fn lookup(&mut self, semantic_hash: &str) -> Option<String> {
        let path = self.entry_path(semantic_hash);
        if path.exists() {
            if let Ok(data) = fs::read_to_string(&path) {
                if let Ok(entry) = serde_json::from_str::<CacheEntry>(&data) {
                    self.hits += 1;
                    return Some(entry.artifact);
                }
            }
        }
        self.misses += 1;
        None
    }

    pub fn store(&self, semantic_hash: &str, artifact: &str, dialect_level: &str) -> std::io::Result<()> {
        let entry = CacheEntry {
            semantic_hash: semantic_hash.to_string(),
            artifact: artifact.to_string(),
            dialect_level: dialect_level.to_string(),
            timestamp: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        };
        let json = serde_json::to_string_pretty(&entry)?;
        fs::write(self.entry_path(semantic_hash), json)
    }

    pub fn stats(&self) -> CacheStats {
        CacheStats {
            hits: self.hits,
            misses: self.misses,
            hit_rate: if self.hits + self.misses > 0 {
                self.hits as f64 / (self.hits + self.misses) as f64
            } else {
                0.0
            },
        }
    }

    pub fn invalidate_dependents(&self, changed_hash: &str) -> usize {
        let mut removed = 0;
        if let Ok(entries) = fs::read_dir(&self.cache_dir) {
            for entry in entries.flatten() {
                if let Ok(data) = fs::read_to_string(entry.path()) {
                    if data.contains(changed_hash) {
                        let _ = fs::remove_file(entry.path());
                        removed += 1;
                    }
                }
            }
        }
        removed
    }

    fn entry_path(&self, hash: &str) -> PathBuf {
        let mut hasher = Sha256::new();
        hasher.update(hash.as_bytes());
        let key = hex::encode(hasher.finalize());
        self.cache_dir.join(format!("{key}.json"))
    }
}

#[derive(Debug, Clone)]
pub struct CacheStats {
    pub hits: usize,
    pub misses: usize,
    pub hit_rate: f64,
}
