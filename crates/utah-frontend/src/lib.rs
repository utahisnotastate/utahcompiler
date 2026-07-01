//! Utah multi-language frontend — parser, AST, semantic analysis, cross-language fusion.

pub mod ast;
pub mod diagnostics;
pub mod fusion;
pub mod intent;
pub mod languages;
pub mod lexer;
pub mod lsp;
pub mod parser;
pub mod semantic;
pub mod source_map;

pub use ast::*;
pub use diagnostics::{Diagnostic, Severity};
pub use fusion::{parse_c, parse_python, parse_rust};
pub use intent::{IntentAnalyzer, IntentReport};
pub use languages::SourceLanguage;
pub use lsp::LspBridge;
pub use parser::parse_program;
pub use semantic::{analyze, SemanticContext};

/// Unified multi-language parse entry point.
pub fn parse_source(lang: SourceLanguage, source: &str) -> Result<Program, Vec<Diagnostic>> {
    match lang {
        SourceLanguage::Utah | SourceLanguage::Auto => parse_program(source),
        SourceLanguage::C => fusion::parse_c(source),
        SourceLanguage::Python => fusion::parse_python(source),
        SourceLanguage::Rust => fusion::parse_rust(source),
        SourceLanguage::TypeScript | SourceLanguage::Go => {
            // Transpile via Rust-like bridge as interim strategy
            fusion::parse_rust(source)
        }
    }
}
