use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetTriple {
    X86_64UnknownLinuxGnu,
    X86_64PcWindowsMsvc,
    Aarch64AppleDarwin,
    Aarch64UnknownLinuxGnu,
    Wasm32UnknownUnknown,
    Riscv64UnknownLinuxGnu,
    UmlVirtual,
    GpuCuda,
    NpuGeneric,
    PotatoClass,
}

impl TargetTriple {
    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "x86_64-linux" | "x86_64" => Self::X86_64UnknownLinuxGnu,
            "x86_64-windows" | "windows" => Self::X86_64PcWindowsMsvc,
            "aarch64-macos" | "arm64" => Self::Aarch64AppleDarwin,
            "aarch64-linux" => Self::Aarch64UnknownLinuxGnu,
            "wasm32" | "wasm" => Self::Wasm32UnknownUnknown,
            "riscv64" => Self::Riscv64UnknownLinuxGnu,
            "uml" | "virtual" => Self::UmlVirtual,
            "cuda" | "gpu" => Self::GpuCuda,
            "npu" => Self::NpuGeneric,
            "potato" => Self::PotatoClass,
            _ => Self::X86_64PcWindowsMsvc,
        }
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::X86_64UnknownLinuxGnu => "x86_64-unknown-linux-gnu",
            Self::X86_64PcWindowsMsvc => "x86_64-pc-windows-msvc",
            Self::Aarch64AppleDarwin => "aarch64-apple-darwin",
            Self::Aarch64UnknownLinuxGnu => "aarch64-unknown-linux-gnu",
            Self::Wasm32UnknownUnknown => "wasm32-unknown-unknown",
            Self::Riscv64UnknownLinuxGnu => "riscv64-unknown-linux-gnu",
            Self::UmlVirtual => "uml-virtual",
            Self::GpuCuda => "nvptx64-cuda",
            Self::NpuGeneric => "npu-generic",
            Self::PotatoClass => "potato-class-scalar-vortex",
        }
    }
}

pub struct TargetRegistry {
    pub targets: Vec<TargetTriple>,
}

impl Default for TargetRegistry {
    fn default() -> Self {
        Self {
            targets: vec![
                TargetTriple::X86_64PcWindowsMsvc,
                TargetTriple::X86_64UnknownLinuxGnu,
                TargetTriple::Aarch64AppleDarwin,
                TargetTriple::Wasm32UnknownUnknown,
                TargetTriple::UmlVirtual,
                TargetTriple::GpuCuda,
                TargetTriple::PotatoClass,
            ],
        }
    }
}
