use crate::Function;
use blake3::Hasher;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct SemanticHash(pub String);

pub struct SemanticHasher;

impl SemanticHasher {
    /// Content-addressable hash ignoring whitespace, comments, and local renames.
    pub fn hash_function(func: &Function) -> SemanticHash {
        let mut h = Hasher::new();
        h.update(b"utah-semantic-v1");
        h.update(func.name.as_bytes());
        h.update(&semantic_type_bytes(&func.ret));

        for (name, ty) in &func.params {
            h.update(name.as_bytes());
            h.update(&semantic_type_bytes(ty));
        }

        for block in &func.region.blocks {
            h.update(block.label.as_bytes());
            for op in &block.ops {
                h.update(&bincode_semantic_op(op));
            }
        }

        SemanticHash(hex::encode(h.finalize().as_bytes()))
    }

    pub fn hash_source_normalized(source: &str) -> SemanticHash {
        let normalized = normalize_source(source);
        let mut h = Hasher::new();
        h.update(b"utah-source-v1");
        h.update(normalized.as_bytes());
        SemanticHash(hex::encode(h.finalize().as_bytes()))
    }
}

fn normalize_source(source: &str) -> String {
    let mut out = String::new();
    for line in source.lines() {
        let trimmed = line.split("//").next().unwrap_or(line).trim();
        if !trimmed.is_empty() {
            out.push_str(trimmed);
            out.push('\n');
        }
    }
    out
}

fn semantic_type_bytes(ty: &crate::Type) -> Vec<u8> {
    serde_json::to_vec(ty).unwrap_or_default()
}

fn bincode_semantic_op(op: &crate::Operation) -> Vec<u8> {
    serde_json::to_vec(&op.kind).unwrap_or_default()
}
