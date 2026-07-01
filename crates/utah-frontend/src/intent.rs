//! Syntactic consciousness — intent analysis from docs and comments.

use crate::ast::Program;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentReport {
    pub stated_goals: Vec<String>,
    pub implemented_features: Vec<String>,
    pub gaps: Vec<IntentGap>,
    pub alignment_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IntentGap {
    pub goal: String,
    pub suggestion: String,
    pub severity: GapSeverity,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub enum GapSeverity {
    Info,
    Warning,
    Critical,
}

pub struct IntentAnalyzer;

impl IntentAnalyzer {
    pub fn analyze(source: &str, program: &Program) -> IntentReport {
        let stated_goals = extract_goals(source);
        let implemented = extract_implemented(program);
        let mut gaps = Vec::new();

        for goal in &stated_goals {
            let keywords: Vec<&str> = goal.split_whitespace().collect();
            let matched = implemented.iter().any(|f| {
                keywords.iter().any(|k| f.to_lowercase().contains(&k.to_lowercase()))
            });
            if !matched {
                gaps.push(IntentGap {
                    goal: goal.clone(),
                    suggestion: format!(
                        "consider adding a function or logic addressing: {goal}"
                    ),
                    severity: GapSeverity::Warning,
                });
            }
        }

        let alignment = if stated_goals.is_empty() {
            1.0
        } else {
            1.0 - (gaps.len() as f64 / stated_goals.len() as f64)
        };

        IntentReport {
            stated_goals,
            implemented_features: implemented,
            gaps,
            alignment_score: alignment,
        }
    }
}

fn extract_goals(source: &str) -> Vec<String> {
    let mut goals = Vec::new();
    for line in source.lines() {
        let t = line.trim();
        if t.starts_with("// GOAL:") || t.starts_with("# GOAL:") || t.starts_with("//! GOAL:") {
            goals.push(t.split_once(':').map(|(_, g)| g.trim().to_string()).unwrap_or_default());
        }
        if t.starts_with("// Utah intent:") || t.starts_with("# intent:") {
            goals.push(t.split_once(':').map(|(_, g)| g.trim().to_string()).unwrap_or_default());
        }
    }
    if let Some(readme) = std::fs::read_to_string("README.md").ok() {
        for line in readme.lines() {
            if line.contains("should") || line.contains("must") {
                if line.len() < 120 {
                    goals.push(line.trim().to_string());
                }
            }
        }
    }
    goals
}

fn extract_implemented(program: &Program) -> Vec<String> {
    program
        .functions
        .iter()
        .flat_map(|f| {
            let mut items = vec![f.name.clone()];
            items.extend(f.attrs.clone());
            items
        })
        .collect()
}
