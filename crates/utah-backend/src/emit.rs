use crate::targets::TargetTriple;
use utah_ir::{Module, MorphicLattice, OpKind};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmitFormat {
    UtahAsm,
    WasmText,
    LlvmIr,
    UmlLattice,
    Json,
    /// Native COFF/ELF object file (Cranelift)
    Object,
}

pub struct CodeEmitter {
    pub target: TargetTriple,
    pub format: EmitFormat,
}

impl CodeEmitter {
    pub fn new(target: TargetTriple, format: EmitFormat) -> Self {
        Self { target, format }
    }

    pub fn emit(&self, module: &Module, uml: Option<&MorphicLattice>) -> String {
        match self.format {
            EmitFormat::UtahAsm => self.emit_utah_asm(module),
            EmitFormat::WasmText => self.emit_wasm_text(module),
            EmitFormat::LlvmIr => self.emit_llvm_ir(module),
            EmitFormat::UmlLattice => {
                let lattice = uml.cloned().unwrap_or_else(|| MorphicLattice::from_module(module));
                serde_json::to_string_pretty(&lattice).unwrap_or_default()
            }
            EmitFormat::Json => serde_json::to_string_pretty(module).unwrap_or_default(),
            EmitFormat::Object => "; use --format object with -o file.obj for native output".into(),
        }
    }

    fn emit_utah_asm(&self, module: &Module) -> String {
        let mut out = String::new();
        out.push_str(&format!("; Utah Omni-Compiler output\n"));
        out.push_str(&format!("; target: {}\n", self.target.name()));
        out.push_str(&format!("; polymorphic ISA synthesis: enabled\n\n"));

        for func in &module.functions {
            out.push_str(&format!(".globl {}\n", func.name));
            out.push_str(&format!("{}:\n", func.name));
            for (name, ty) in &func.params {
                out.push_str(&format!("  ; param {} : {}\n", name, ty));
            }

            for block in &func.region.blocks {
                out.push_str(&format!("{}:\n", block.label));
                for op in &block.ops {
                    out.push_str(&format!("  {}\n", self.emit_op(op)));
                }
            }
            out.push('\n');
        }
        out
    }

    fn emit_op(&self, op: &utah_ir::Operation) -> String {
        match &op.kind {
            OpKind::ConstI64 { value } => {
                let r = op.results.first().map(|v| format!("%{}", v.id.0)).unwrap_or_default();
                format!("const.i64 {}, {value}", r)
            }
            OpKind::Add { lhs, rhs } => {
                let r = op.results.first().map(|v| v.id.0).unwrap_or(0);
                format!("add.i64 %{r}, %{}, %{}", lhs.0, rhs.0)
            }
            OpKind::Sub { lhs, rhs } => {
                let r = op.results.first().map(|v| v.id.0).unwrap_or(0);
                format!("sub.i64 %{r}, %{}, %{}", lhs.0, rhs.0)
            }
            OpKind::Mul { lhs, rhs } => {
                let r = op.results.first().map(|v| v.id.0).unwrap_or(0);
                format!("mul.i64 %{r}, %{}, %{}", lhs.0, rhs.0)
            }
            OpKind::Return { value } => match value {
                Some(v) => format!("ret.i64 %{}", v.0),
                None => "ret.void".into(),
            },
            OpKind::Call { callee, args } => {
                let r = op.results.first().map(|v| v.id.0).unwrap_or(0);
                let args_s: Vec<String> = args.iter().map(|a| format!("%{}", a.0)).collect();
                format!("call.i64 %{r}, @{callee}({})", args_s.join(", "))
            }
            OpKind::Load { ptr } => {
                let r = op.results.first().map(|v| v.id.0).unwrap_or(0);
                format!("load.i64 %{r}, %{}", ptr.0)
            }
            OpKind::Store { ptr, value } => {
                format!("store.i64 %{}, %{}", ptr.0, value.0)
            }
            OpKind::CondBranch { cond, then_target, else_target } => {
                format!("br.cond %{}, {}, {}", cond.0, then_target, else_target)
            }
            OpKind::Branch { target } => format!("br {}", target),
            OpKind::GpuLaunch { grid, block, kernel, .. } => {
                format!(
                    "gpu.launch grid={grid:?} block={block:?} kernel={kernel}"
                )
            }
            OpKind::UmlMorph { target_isa, .. } => {
                format!("uml.morph -> {target_isa}")
            }
            OpKind::ShadowBranch { paths } => {
                format!("shadow.branch {} paths", paths.len())
            }
            other => format!("; {:?}", other),
        }
    }

    fn emit_wasm_text(&self, module: &Module) -> String {
        let mut out = String::from("(module\n");
        for func in &module.functions {
            out.push_str(&format!("  (func ${} (export \"{}\")\n", func.name, func.name));
            out.push_str("  )\n");
        }
        out.push(')');
        out
    }

    fn emit_llvm_ir(&self, module: &Module) -> String {
        let mut out = String::from("; LLVM IR (Utah lowering preview)\n");
        for func in &module.functions {
            let params: Vec<String> = func
                .params
                .iter()
                .enumerate()
                .map(|(i, (n, ty))| format!("%{n} : {}", llvm_type(ty)))
                .collect();
            out.push_str(&format!(
                "define {} @{}({}) {{\n",
                llvm_type(&func.ret),
                func.name,
                params.join(", ")
            ));
            for block in &func.region.blocks {
                out.push_str(&format!("{}:\n", block.label));
                for op in &block.ops {
                    out.push_str(&format!("  ; {:?}\n", op.kind));
                }
            }
            out.push_str("}\n\n");
        }
        out
    }
}

fn llvm_type(ty: &utah_ir::Type) -> String {
    match &ty.kind {
        utah_ir::TypeKind::Void => "void".into(),
        utah_ir::TypeKind::I64 => "i64".into(),
        utah_ir::TypeKind::I32 => "i32".into(),
        utah_ir::TypeKind::Bool => "i1".into(),
        utah_ir::TypeKind::F64 => "double".into(),
        utah_ir::TypeKind::Ptr(inner) => format!("{}*", llvm_type(inner)),
        _ => "i64".into(),
    }
}
