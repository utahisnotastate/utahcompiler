use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceLanguage {
    Utah,
    C,
    Rust,
    Python,
    TypeScript,
    Go,
    Auto,
}

impl SourceLanguage {
    pub fn detect(path: &str, source: &str) -> Self {
        if path.ends_with(".utah") || path.ends_with(".ut") {
            return Self::Utah;
        }
        if path.ends_with(".rs") {
            return Self::Rust;
        }
        if path.ends_with(".py") {
            return Self::Python;
        }
        if path.ends_with(".ts") || path.ends_with(".tsx") {
            return Self::TypeScript;
        }
        if path.ends_with(".go") {
            return Self::Go;
        }
        if path.ends_with(".c") || path.ends_with(".h") {
            return Self::C;
        }
        if source.contains("fn ") && source.contains("->") {
            return Self::Utah;
        }
        Self::Utah
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::Utah => "Utah",
            Self::C => "C",
            Self::Rust => "Rust",
            Self::Python => "Python",
            Self::TypeScript => "TypeScript",
            Self::Go => "Go",
            Self::Auto => "Auto",
        }
    }
}
