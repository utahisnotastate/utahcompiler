#[derive(Debug, Default, Clone)]
pub struct CompileReport {
    pub functions: usize,
    pub opt_level: String,
    pub target: String,
    pub uml_nodes: usize,
    pub passes_run: usize,
    pub gpu_kernels: usize,
}

impl CompileReport {
    pub fn from_cache_hit() -> Self {
        Self {
            functions: 0,
            opt_level: "cached".into(),
            target: "cache".into(),
            uml_nodes: 0,
            passes_run: 0,
            gpu_kernels: 0,
        }
    }
}
