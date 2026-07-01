use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Continuous Profile-Guided Optimization — no rebuild cycle required.
pub struct ContinuousPgo {
    pub profiles: HashMap<String, FunctionProfile>,
    pub hot_threshold: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct FunctionProfile {
    pub call_count: u64,
    pub branch_mispredictions: u64,
    pub cache_misses: u64,
    pub avg_latency_ns: f64,
    pub hot: bool,
}

#[derive(Debug, Clone)]
pub struct PgoRecommendation {
    pub function: String,
    pub action: PgoAction,
    pub estimated_gain_pct: f64,
}

#[derive(Debug, Clone)]
pub enum PgoAction {
    RecompileWithO3,
    RecompileWithSuperopt,
    InsertPrefetch,
    OffloadToGpu,
    InlineAggressively,
}

impl ContinuousPgo {
    pub fn new() -> Self {
        Self {
            profiles: HashMap::new(),
            hot_threshold: 0.8,
        }
    }

    pub fn record_sample(&mut self, function: &str, latency_ns: f64) {
        let profile = self.profiles.entry(function.to_string()).or_default();
        profile.call_count += 1;
        profile.avg_latency_ns =
            (profile.avg_latency_ns * (profile.call_count - 1) as f64 + latency_ns)
                / profile.call_count as f64;
        profile.hot = profile.call_count > 1000;
    }

    pub fn ingest_telemetry(&mut self, data: &HashMap<String, FunctionProfile>) {
        for (k, v) in data {
            self.profiles.insert(k.clone(), v.clone());
        }
    }

    pub fn recommend(&self) -> Vec<PgoRecommendation> {
        let mut recs = Vec::new();
        for (name, profile) in &self.profiles {
            if profile.hot {
                recs.push(PgoRecommendation {
                    function: name.clone(),
                    action: PgoAction::RecompileWithSuperopt,
                    estimated_gain_pct: 5.0 + profile.cache_misses as f64 * 0.01,
                });
            }
            if profile.branch_mispredictions > 100 {
                recs.push(PgoRecommendation {
                    function: name.clone(),
                    action: PgoAction::InsertPrefetch,
                    estimated_gain_pct: 2.0,
                });
            }
        }
        recs
    }

    pub fn should_recompile(&self, function: &str) -> bool {
        self.profiles
            .get(function)
            .map(|p| p.hot && p.avg_latency_ns > 1000.0)
            .unwrap_or(false)
    }
}

impl Default for ContinuousPgo {
    fn default() -> Self {
        Self::new()
    }
}
