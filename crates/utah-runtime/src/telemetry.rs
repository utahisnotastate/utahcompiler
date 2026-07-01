use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct TelemetryCollector {
    pub samples: Vec<TelemetrySample>,
    pub hardware_counters: HashMap<String, u64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TelemetrySample {
    pub function: String,
    pub event: String,
    pub value: f64,
    pub timestamp: u64,
}

impl TelemetryCollector {
    pub fn record(&mut self, function: &str, event: &str, value: f64) {
        self.samples.push(TelemetrySample {
            function: function.to_string(),
            event: event.to_string(),
            value,
            timestamp: now_secs(),
        });
    }

    pub fn read_hw_counter(&mut self, name: &str) -> u64 {
        *self.hardware_counters.entry(name.to_string()).or_insert(0)
    }

    pub fn export_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
