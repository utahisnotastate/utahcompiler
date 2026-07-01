/// Runtime feature flags for the Golden Master build.
#[derive(Debug, Clone, Default)]
pub struct RuntimeFeatureSet {
    pub cpgo: bool,
    pub self_healing: bool,
    pub compiler_in_the_loop: bool,
    pub temporal_versioning: bool,
    pub predictive_branch_resolution: bool,
    pub quantum_entropy_gate: bool,
    pub lattice_memory_addressing: bool,
    pub formal_logic_folding: bool,
    pub homomorphic_vectors: bool,
    pub akashic_link: bool,
    pub recursive_metamorphosis: bool,
    pub hyper_symmetry: bool,
    pub syntactic_consciousness: bool,
}

impl RuntimeFeatureSet {
    pub fn golden_master() -> Self {
        Self {
            cpgo: true,
            self_healing: true,
            compiler_in_the_loop: true,
            temporal_versioning: true,
            predictive_branch_resolution: true,
            quantum_entropy_gate: true,
            lattice_memory_addressing: true,
            formal_logic_folding: false, // expensive
            homomorphic_vectors: false,
            akashic_link: true,
            recursive_metamorphosis: true,
            hyper_symmetry: true,
            syntactic_consciousness: true,
        }
    }

    pub fn active_features(&self) -> Vec<&'static str> {
        let mut f = Vec::new();
        if self.cpgo { f.push("continuous-pgo"); }
        if self.self_healing { f.push("self-healing-object-code"); }
        if self.compiler_in_the_loop { f.push("compiler-in-the-loop"); }
        if self.temporal_versioning { f.push("temporal-code-versioning"); }
        if self.predictive_branch_resolution { f.push("predictive-branch-resolution"); }
        if self.quantum_entropy_gate { f.push("quantum-entropy-noise-gate"); }
        if self.lattice_memory_addressing { f.push("lattice-memory-addressing"); }
        if self.formal_logic_folding { f.push("formal-logic-folding"); }
        if self.homomorphic_vectors { f.push("homomorphic-execution-vectors"); }
        if self.akashic_link { f.push("akashic-link"); }
        if self.recursive_metamorphosis { f.push("recursive-metamorphosis-engine"); }
        if self.hyper_symmetry { f.push("hyper-symmetry-optimization"); }
        if self.syntactic_consciousness { f.push("syntactic-consciousness-integration"); }
        f
    }
}
