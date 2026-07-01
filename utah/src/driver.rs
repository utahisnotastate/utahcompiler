use utah_backend::{
    CodeEmitter, CraneliftBackend, EmitFormat, Interpreter, JitExecutable, OmniBackend, TargetTriple,
};
use utah_frontend::{analyze, parse_source, IntentAnalyzer, LspBridge, SourceLanguage};
use utah_ir::SemanticHasher;
use utah_ml::{GnnRegisterAllocator, RlPhaseOrderer};
use utah_passes::{OptLevel, PassPipeline, PipelineConfig, ShadowBranchPass};
use utah_runtime::{ContinuousPgo, DistributedCache, PeerConfig, RuntimeFeatureSet};
use utah_verify::{BoundsChecker, SmtSolver};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct CompileOptions {
    pub opt_level: OptLevel,
    pub target: TargetTriple,
    pub emit_format: EmitFormat,
    pub output_path: Option<String>,
    pub cache_dir: Option<String>,
    pub verify: bool,
    pub ml_optimize: bool,
    pub golden_master: bool,
    pub run_after_compile: bool,
    pub run_native: bool,
    pub potato_mode: bool,
    pub distributed_cache: bool,
    pub shadow_branches: bool,
    pub intent_analysis: bool,
    pub cache_peers: Vec<String>,
}

impl Default for CompileOptions {
    fn default() -> Self {
        Self {
            opt_level: OptLevel::O2,
            target: TargetTriple::X86_64PcWindowsMsvc,
            emit_format: EmitFormat::UtahAsm,
            output_path: None,
            cache_dir: Some(".utah-cache".into()),
            verify: true,
            ml_optimize: true,
            golden_master: true,
            run_after_compile: false,
            run_native: false,
            potato_mode: false,
            distributed_cache: true,
            shadow_branches: true,
            intent_analysis: true,
            cache_peers: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct CompileResult {
    pub success: bool,
    pub output: String,
    pub object_bytes: Option<Vec<u8>>,
    pub diagnostics: Vec<String>,
    pub semantic_hashes: Vec<String>,
    pub cache_hits: usize,
    pub cache_misses: usize,
    pub features_active: Vec<String>,
    pub interpret_result: Option<i64>,
    pub native_result: Option<i64>,
    pub report: crate::report::CompileReport,
}

pub struct UtahCompiler {
    pub options: CompileOptions,
}

impl UtahCompiler {
    pub fn new(options: CompileOptions) -> Self {
        Self { options }
    }

    pub fn compile_source(&self, source: &str, module_name: &str) -> CompileResult {
        self.compile_internal(source, module_name, SourceLanguage::Utah)
    }

    pub fn compile_file(&self, path: &Path) -> CompileResult {
        let source = std::fs::read_to_string(path).unwrap_or_default();
        let lang = SourceLanguage::detect(path.to_str().unwrap_or(""), &source);
        let module_name = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("module")
            .to_string();

        let mut result = self.compile_internal(&source, &module_name, lang);
        if result.diagnostics.is_empty() && source.is_empty() {
            result.success = false;
            result.diagnostics.push(format!("failed to read {}", path.display()));
        }
        result
    }

    pub fn compile_to_jit(&self, path: &Path) -> Result<(JitExecutable, CompileResult), String> {
        let mut result = self.compile_file(path);
        if !result.success {
            return Err(result.diagnostics.join("; "));
        }
        // Re-compile module for JIT (cache may have returned early without module)
        let source = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let lang = SourceLanguage::detect(path.to_str().unwrap_or(""), &source);
        let module = self.build_module(&source, path.file_stem().and_then(|s| s.to_str()).unwrap_or("m"), lang)?;
        let jit = CraneliftBackend::default().compile_jit(&module)?;
        result.native_result = Some(jit.call_main());
        Ok((jit, result))
    }

    fn build_module(
        &self,
        source: &str,
        module_name: &str,
        lang: SourceLanguage,
    ) -> Result<utah_ir::Module, String> {
        let program = parse_source(lang, source).map_err(|d| {
            d.into_iter().map(|x| x.message).collect::<Vec<_>>().join("; ")
        })?;
        analyze(&program, module_name).map_err(|d| {
            d.into_iter().map(|x| x.message).collect::<Vec<_>>().join("; ")
        })
    }

    fn compile_internal(
        &self,
        source: &str,
        module_name: &str,
        lang: SourceLanguage,
    ) -> CompileResult {
        let mut diagnostics = Vec::new();
        let mut features = Vec::new();

        if self.options.golden_master {
            features.extend(
                RuntimeFeatureSet::golden_master()
                    .active_features()
                    .into_iter()
                    .map(String::from),
            );
        }

        diagnostics.push(format!("frontend: {} → Utah IR", lang.name()));
        features.push("cross-language-fusion".into());

        let source_hash = SemanticHasher::hash_source_normalized(source).0;
        diagnostics.push(format!("source semantic hash: {source_hash}"));

        let cache_dir = self
            .options
            .cache_dir
            .clone()
            .unwrap_or_else(|| ".utah-cache".into());

        let cache_key = if self.options.run_native || self.options.emit_format == EmitFormat::Object {
            format!("{source_hash}:native")
        } else {
            source_hash.clone()
        };

        let skip_cache = self.options.run_native;

        let mut cache_hits = 0usize;
        let mut cache_misses = 0usize;

        if !skip_cache && self.options.distributed_cache {
            let mut peers = self.options.cache_peers.clone();
            if peers.is_empty() {
                peers = PeerConfig::default().peers;
            }
            let mut dist = DistributedCache::new(
                &cache_dir,
                PeerConfig {
                    peers,
                    ..Default::default()
                },
            );
            if let Some(cached) = dist.lookup(&cache_key) {
                let stats = dist.stats();
                return CompileResult {
                    success: true,
                    output: cached,
                    object_bytes: None,
                    diagnostics,
                    semantic_hashes: vec![cache_key],
                    cache_hits: stats.hits,
                    cache_misses: stats.misses,
                    features_active: features,
                    interpret_result: None,
                    native_result: None,
                    report: crate::report::CompileReport::from_cache_hit(),
                };
            }
            cache_misses = 1;
            features.push("distributed-semantic-cache".into());
        } else if !skip_cache {
            let mut cache = utah_runtime::SemanticCache::new(&cache_dir);
            if let Some(cached) = cache.lookup(&cache_key) {
                let stats = cache.stats();
                return CompileResult {
                    success: true,
                    output: cached,
                    object_bytes: None,
                    diagnostics,
                    semantic_hashes: vec![cache_key],
                    cache_hits: stats.hits,
                    cache_misses: stats.misses,
                    features_active: features,
                    interpret_result: None,
                    native_result: None,
                    report: crate::report::CompileReport::from_cache_hit(),
                };
            }
            cache_misses = 1;
        } else {
            cache_misses = 1;
        }

        let program = match parse_source(lang, source) {
            Ok(p) => p,
            Err(diags) => {
                return fail(diags.into_iter().map(|d| d.message).collect(), features);
            }
        };

        if self.options.intent_analysis {
            let intent = IntentAnalyzer::analyze(source, &program);
            diagnostics.push(format!(
                "intent alignment: {:.0}% ({} goals, {} gaps)",
                intent.alignment_score * 100.0,
                intent.stated_goals.len(),
                intent.gaps.len()
            ));
            for gap in &intent.gaps {
                diagnostics.push(format!("intent gap: {}", gap.suggestion));
            }
            features.push("syntactic-consciousness".into());
        }

        let mut module = match analyze(&program, module_name) {
            Ok(m) => m,
            Err(diags) => {
                return fail(diags.into_iter().map(|d| d.message).collect(), features);
            }
        };

        let semantic_hashes: Vec<String> = module
            .functions
            .iter()
            .filter_map(|f| f.semantic_hash.clone())
            .collect();

        let lsp_count = LspBridge::diagnostics_from_module(&module).len();
        if lsp_count > 0 {
            diagnostics.push(format!("LSP diagnostics: {lsp_count}"));
            features.push("lsp-bridge".into());
        }

        if self.options.ml_optimize {
            let orderer = RlPhaseOrderer::default();
            let order = orderer.optimize_order(&module);
            diagnostics.push(format!(
                "RL phase order: {} (est. {:.2}x)",
                order.order.join(" → "),
                order.estimated_speedup
            ));
            features.push("ml-phase-ordering".into());
        }

        let pipeline = PassPipeline::from_config(PipelineConfig {
            level: self.options.opt_level,
            verify_passes: self.options.verify,
            polyhedral: true,
            superopt_hot_loops: matches!(
                self.options.opt_level,
                OptLevel::O3 | OptLevel::Ofast
            ),
            shadow_branches: self.options.shadow_branches,
            ..Default::default()
        });
        let pass_result = pipeline.run(&mut module);

        if self.options.shadow_branches {
            let shadows = ShadowBranchPass::run(&mut module);
            diagnostics.push(format!("shadow branches inserted: {shadows}"));
            features.push("non-deterministic-branching".into());
        }

        diagnostics.push(format!(
            "optimizations: {} changed, {} removed",
            pass_result.total_changed, pass_result.total_removed
        ));

        if self.options.verify {
            let solver = SmtSolver::new();
            let report = solver.verify_module(&module);
            diagnostics.push(format!(
                "SMT [{}]: {} overflow checks, {} proven, {} invariants",
                report.solver,
                report.overflow_checks,
                report.proven_safe,
                report.loop_invariants.len()
            ));
            for inv in &report.loop_invariants {
                diagnostics.push(format!("  invariant: {inv}"));
            }
            let bounds = solver.verify_module_bounds(&module);
            diagnostics.push(format!("bounds warnings: {}", bounds.len()));
            let _ = BoundsChecker::new(false).analyze_and_harden(&mut module);
            features.push("translation-validation".into());
            features.push("z3-smt-ready".into());
        }

        if self.options.ml_optimize {
            let gnn = GnnRegisterAllocator::default();
            for func in &module.functions {
                let alloc = gnn.allocate(func);
                diagnostics.push(format!(
                    "GNN regalloc '{}': {} spills",
                    func.name, alloc.spills
                ));
            }
            features.push("gnn-register-allocation".into());
        }

        let hw_fingerprint = format!("{}:{}", self.options.target.name(), std::env::consts::ARCH);
        let omni = OmniBackend {
            primary_target: self.options.target.clone(),
            enable_gpu_offload: true,
            enable_shadow_branches: self.options.shadow_branches,
            enable_chameleon_aslr: self.options.golden_master,
            potato_mode: self.options.potato_mode,
        };
        let omni_result = omni.compile(&mut module, &hw_fingerprint);
        features.extend(omni_result.features_active);

        diagnostics.push(format!(
            "UML: {} nodes, {} morphs",
            omni_result.uml.node_count(),
            omni_result.morph_count
        ));

        let mut object_bytes = None;
        let output = if self.options.emit_format == EmitFormat::Object {
            match CraneliftBackend::default().compile_object(&module) {
                Ok(native) => {
                    object_bytes = native.object_bytes.clone();
                    diagnostics.push(format!(
                        "native object: {} functions, {} bytes",
                        native.functions_compiled,
                        native.object_bytes.as_ref().map(|b| b.len()).unwrap_or(0)
                    ));
                    features.push("cranelift-native-codegen".into());
                    format!(
                        "; Utah native object ({} bytes)",
                        object_bytes.as_ref().map(|b| b.len()).unwrap_or(0)
                    )
                }
                Err(e) => {
                    diagnostics.push(format!("native codegen error: {e}"));
                    String::new()
                }
            }
        } else {
            CodeEmitter::new(self.options.target.clone(), self.options.emit_format)
                .emit(&module, Some(&omni_result.uml))
        };

        if self.options.distributed_cache {
            let mut dist = DistributedCache::from_env(&cache_dir);
            let _ = dist.store(&cache_key, &output, "utah.uml");
        } else {
            let cache = utah_runtime::SemanticCache::new(&cache_dir);
            let _ = cache.store(&cache_key, &output, "utah.uml");
        }

        let interpret_result = if self.options.run_after_compile {
            run_interp(&module, &mut diagnostics)
        } else {
            None
        };

        let native_result = if self.options.run_native {
            match CraneliftBackend::default().compile_jit(&module) {
                Ok(jit) => {
                    let val = jit.call_main();
                    diagnostics.push(format!("native JIT main() = {val}"));
                    features.push("cranelift-jit".into());
                    Some(val)
                }
                Err(e) => {
                    diagnostics.push(format!("native JIT error: {e}"));
                    None
                }
            }
        } else {
            None
        };

        let mut pgo = ContinuousPgo::new();
        for func in &module.functions {
            pgo.record_sample(&func.name, 100.0);
        }
        let recs = pgo.recommend();
        if !recs.is_empty() {
            diagnostics.push(format!("cPGO: {} recommendations", recs.len()));
        }

        if let Some(ref out_path) = self.options.output_path {
            if let Some(ref bytes) = object_bytes {
                let _ = std::fs::write(out_path, bytes);
            } else {
                let _ = std::fs::write(out_path, &output);
            }
            diagnostics.push(format!("wrote {}", out_path));
        }

        CompileResult {
            success: true,
            output,
            object_bytes,
            diagnostics,
            semantic_hashes,
            cache_hits,
            cache_misses,
            features_active: features,
            interpret_result,
            native_result,
            report: crate::report::CompileReport {
                functions: module.functions.len(),
                opt_level: format!("{:?}", self.options.opt_level),
                target: self.options.target.name().to_string(),
                uml_nodes: omni_result.uml.node_count(),
                passes_run: pass_result.pass_stats.len(),
                gpu_kernels: omni_result.gpu_kernels,
            },
        }
    }
}

fn run_interp(module: &utah_ir::Module, diagnostics: &mut Vec<String>) -> Option<i64> {
    let mut interp = Interpreter::default();
    match interp.run_main(module) {
        Ok(r) => {
            diagnostics.push(format!(
                "interpreted main() = {:?} ({} ops)",
                r.return_value, r.ops_executed
            ));
            r.return_value
        }
        Err(e) => {
            diagnostics.push(format!("interpret error: {e}"));
            None
        }
    }
}

fn fail(diagnostics: Vec<String>, features: Vec<String>) -> CompileResult {
    CompileResult {
        success: false,
        output: String::new(),
        object_bytes: None,
        diagnostics,
        semantic_hashes: vec![],
        cache_hits: 0,
        cache_misses: 1,
        features_active: features,
        interpret_result: None,
        native_result: None,
        report: crate::report::CompileReport::default(),
    }
}
