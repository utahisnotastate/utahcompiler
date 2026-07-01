use crate::targets::TargetTriple;
use utah_ir::{extract_gpu_kernels, LoweringPipeline, Module, MorphicLattice};

/// Polymorphic ISA Synthesis — target-elimination omni-backend.
pub struct OmniBackend {
    pub primary_target: TargetTriple,
    pub enable_gpu_offload: bool,
    pub enable_shadow_branches: bool,
    pub enable_chameleon_aslr: bool,
    pub potato_mode: bool,
}

impl Default for OmniBackend {
    fn default() -> Self {
        Self {
            primary_target: TargetTriple::X86_64PcWindowsMsvc,
            enable_gpu_offload: true,
            enable_shadow_branches: false,
            enable_chameleon_aslr: true,
            potato_mode: false,
        }
    }
}

#[derive(Debug)]
pub struct OmniCompileResult {
    pub target: TargetTriple,
    pub effective_target: TargetTriple,
    pub uml: MorphicLattice,
    pub gpu_kernels: usize,
    pub morph_count: usize,
    pub features_active: Vec<String>,
}

impl OmniBackend {
    pub fn compile(&self, module: &mut Module, hw_fingerprint: &str) -> OmniCompileResult {
        let mut features = vec![
            "polymorphic-isa-synthesis".into(),
            "progressive-lowering".into(),
            "heterogeneous-offload".into(),
        ];

        let lowering = LoweringPipeline::standard();
        let report = lowering.run(module);
        let mut uml = report.uml;

        let morph_count = uml.remorph(hw_fingerprint);

        let gpu_kernels = if self.enable_gpu_offload {
            let specs = extract_gpu_kernels(module);
            for spec in &specs {
                if let Some(func) = module.function_mut(&spec.function) {
                    func.attrs.insert("gpu.offload".into(), "true".into());
                }
            }
            features.push("automatic-kernel-extraction".into());
            specs.len()
        } else {
            0
        };

        if self.enable_shadow_branches {
            features.push("non-deterministic-branching".into());
        }

        if self.enable_chameleon_aslr {
            features.push("chameleon-code-layout".into());
        }

        let effective_target = if self.potato_mode {
            features.push("scalar-vortex-converter".into());
            TargetTriple::PotatoClass
        } else {
            self.primary_target.clone()
        };

        OmniCompileResult {
            target: self.primary_target.clone(),
            effective_target,
            uml,
            gpu_kernels,
            morph_count,
            features_active: features,
        }
    }

    /// Cross-silicon fluidity — re-target without recompilation.
    pub fn remorph_for_migration(
        &self,
        uml: &mut MorphicLattice,
        new_hw: &str,
        new_target: TargetTriple,
    ) -> TargetTriple {
        uml.remorph(new_hw);
        new_target
    }
}
