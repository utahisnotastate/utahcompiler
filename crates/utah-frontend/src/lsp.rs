//! LSP-style diagnostics and hover stubs for IDE integration.

use serde::{Deserialize, Serialize};
use utah_ir::Module;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LspDiagnostic {
    pub range: SourceRange,
    pub severity: u8,
    pub message: String,
    pub source: String,
    pub code: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SourceRange {
    pub start_line: u32,
    pub start_col: u32,
    pub end_line: u32,
    pub end_col: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HoverInfo {
    pub contents: String,
}

pub struct LspBridge;

impl LspBridge {
    pub fn diagnostics_from_module(module: &Module) -> Vec<LspDiagnostic> {
        let mut diags = Vec::new();
        for func in &module.functions {
            if func.semantic_hash.is_none() {
                diags.push(LspDiagnostic {
                    range: SourceRange {
                        start_line: 1,
                        start_col: 1,
                        end_line: 1,
                        end_col: 80,
                    },
                    severity: 2,
                    message: format!("function '{}' missing semantic hash", func.name),
                    source: "utah".into(),
                    code: Some("utah-lsp001".into()),
                });
            }
            if func.attrs.contains_key("gpu.offload") {
                diags.push(LspDiagnostic {
                    range: SourceRange {
                        start_line: 1,
                        start_col: 1,
                        end_line: 1,
                        end_col: 1,
                    },
                    severity: 3,
                    message: format!("function '{}' eligible for GPU offload", func.name),
                    source: "utah".into(),
                    code: Some("utah-hint-gpu".into()),
                });
            }
        }
        diags
    }

    pub fn hover_function(module: &Module, name: &str) -> Option<HoverInfo> {
        let func = module.function(name)?;
        Some(HoverInfo {
            contents: format!(
                "fn {}({}) -> {}\nsemantic hash: {}\ndialect: {}",
                func.name,
                func.params
                    .iter()
                    .map(|(n, t)| format!("{n}: {t}"))
                    .collect::<Vec<_>>()
                    .join(", "),
                func.ret,
                func.semantic_hash.as_deref().unwrap_or("pending"),
                func.dialect.name
            ),
        })
    }

    pub fn export_json_diagnostics(module: &Module) -> String {
        serde_json::to_string_pretty(&Self::diagnostics_from_module(module)).unwrap_or_default()
    }
}
