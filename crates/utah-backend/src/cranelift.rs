//! Cranelift native code generation — JIT execution and object file emission.

use cranelift_codegen::isa::{self, CallConv};
use cranelift_codegen::ir::{types, AbiParam, Block, Function, InstBuilder, Signature, Value};
use cranelift_codegen::settings::{self, Configurable};
use cranelift_frontend::{FunctionBuilder, FunctionBuilderContext};
use target_lexicon::Triple;
use cranelift_jit::{JITBuilder, JITModule};
use cranelift_module::{FuncId, Linkage, Module};
use cranelift_object::{ObjectBuilder, ObjectModule};
use std::collections::HashMap;
use utah_ir::{Module as UtahModule, OpKind, ValueId};

fn call_conv() -> CallConv {
    if cfg!(target_os = "windows") {
        CallConv::WindowsFastcall
    } else {
        CallConv::SystemV
    }
}

pub struct NativeCompileResult {
    pub functions_compiled: usize,
    pub object_bytes: Option<Vec<u8>>,
    pub entry_symbol: String,
}

pub struct JitExecutable {
    module: JITModule,
    entry: *const u8,
}

unsafe impl Send for JitExecutable {}
unsafe impl Sync for JitExecutable {}

impl JitExecutable {
    pub fn call_main(&self) -> i64 {
        let func: fn() -> i64 = unsafe { std::mem::transmute(self.entry) };
        func()
    }
}

pub struct CraneliftBackend {
    triple: Triple,
}

impl Default for CraneliftBackend {
    fn default() -> Self {
        Self {
            triple: Triple::host(),
        }
    }
}

impl CraneliftBackend {
    pub fn compile_jit(&self, module: &UtahModule) -> Result<JitExecutable, String> {
        let isa = self.build_isa()?;
        let jit_builder = JITBuilder::with_isa(isa, cranelift_module::default_libcall_names());
        let mut jit_module = JITModule::new(jit_builder);
        let ids = self.declare_all(&mut jit_module, module)?;
        self.define_all(&mut jit_module, module, &ids)?;
        jit_module.finalize_definitions().map_err(|e| e.to_string())?;
        let main_id = ids.get("main").ok_or("no main function")?;
        let entry = jit_module.get_finalized_function(*main_id);
        Ok(JitExecutable {
            module: jit_module,
            entry,
        })
    }

    pub fn compile_object(&self, module: &UtahModule) -> Result<NativeCompileResult, String> {
        let isa = self.build_isa()?;
        let obj_builder = ObjectBuilder::new(
            isa,
            module.name.as_str(),
            cranelift_module::default_libcall_names(),
        )
        .map_err(|e| e.to_string())?;
        let mut obj_module = ObjectModule::new(obj_builder);
        let ids = self.declare_all(&mut obj_module, module)?;
        self.define_all(&mut obj_module, module, &ids)?;
        let product = obj_module.finish();
        let bytes = product.emit().map_err(|e| e.to_string())?;
        Ok(NativeCompileResult {
            functions_compiled: module.functions.len(),
            object_bytes: Some(bytes),
            entry_symbol: "main".into(),
        })
    }

    fn build_isa(&self) -> Result<std::sync::Arc<dyn cranelift_codegen::isa::TargetIsa>, String> {
        let mut flag_builder = settings::builder();
        flag_builder.set("is_pic", "false").map_err(|e| e.to_string())?;
        flag_builder
            .set("use_colocated_libcalls", "false")
            .map_err(|e| e.to_string())?;
        isa::lookup(self.triple.clone())
            .map_err(|e| e.to_string())?
            .finish(settings::Flags::new(flag_builder))
            .map_err(|e| e.to_string())
    }

    fn declare_all<M: Module>(
        &self,
        module: &mut M,
        utah: &UtahModule,
    ) -> Result<HashMap<String, FuncId>, String> {
        let mut ids = HashMap::new();
        for func in &utah.functions {
            let mut sig = Signature::new(call_conv());
            for _ in &func.params {
                sig.params.push(AbiParam::new(types::I64));
            }
            sig.returns.push(AbiParam::new(types::I64));
            let linkage = if func.name == "main" {
                Linkage::Export
            } else {
                Linkage::Local
            };
            let id = module
                .declare_function(&func.name, linkage, &sig)
                .map_err(|e| e.to_string())?;
            ids.insert(func.name.clone(), id);
        }
        Ok(ids)
    }

    fn define_all<M: Module>(
        &self,
        module: &mut M,
        utah: &UtahModule,
        ids: &HashMap<String, FuncId>,
    ) -> Result<(), String> {
        let isa = self.build_isa()?;
        let mut ctx = module.make_context();
        let mut fb_ctx = FunctionBuilderContext::new();

        for func in &utah.functions {
            let func_id = ids[&func.name];
            let mut sig = Signature::new(call_conv());
            for _ in &func.params {
                sig.params.push(AbiParam::new(types::I64));
            }
            sig.returns.push(AbiParam::new(types::I64));

            ctx.func = Function::with_name_signature(
                cranelift_codegen::ir::UserFuncName::user(0, func_id.as_u32()),
                sig,
            );

            let mut builder = FunctionBuilder::new(&mut ctx.func, &mut fb_ctx);
            let mut block_map: HashMap<String, Block> = HashMap::new();

            for block in &func.region.blocks {
                let cl_block = builder.create_block();
                if block.label == func.region.entry {
                    builder.append_block_params_for_function_params(cl_block);
                }
                block_map.insert(block.label.clone(), cl_block);
            }

            let mut values: HashMap<ValueId, Value> = HashMap::new();
            let mut mem: HashMap<ValueId, Value> = HashMap::new();
            if let Some(entry) = block_map.get(&func.region.entry) {
                let params = builder.block_params(*entry);
                for (i, _) in func.params.iter().enumerate() {
                    if let Some(p) = params.get(i) {
                        values.insert(ValueId(i as u32), *p);
                    }
                }
            }

            for block in &func.region.blocks {
                let cl_block = *block_map.get(&block.label).unwrap();
                builder.switch_to_block(cl_block);
                builder.seal_block(cl_block);

                for op in &block.ops {
                    match &op.kind {
                        OpKind::ConstI64 { value } => {
                            if let Some(r) = op.results.first() {
                                let v = builder.ins().iconst(types::I64, *value);
                                values.insert(r.id, v);
                            }
                        }
                        OpKind::Add { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, builder.ins().iadd(l, r));
                            }
                        }
                        OpKind::Sub { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, builder.ins().isub(l, r));
                            }
                        }
                        OpKind::Mul { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, builder.ins().imul(l, r));
                            }
                        }
                        OpKind::Div { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, builder.ins().sdiv(l, r));
                            }
                        }
                        OpKind::CmpLe { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                let cmp = builder.ins().icmp(
                                    cranelift_codegen::ir::condcodes::IntCC::SignedLessThanOrEqual,
                                    l,
                                    r,
                                );
                                values.insert(res.id, builder.ins().uextend(types::I64, cmp));
                            }
                        }
                        OpKind::CmpLt { lhs, rhs } => {
                            let l = *values.get(lhs).ok_or("missing lhs")?;
                            let r = *values.get(rhs).ok_or("missing rhs")?;
                            if let Some(res) = op.results.first() {
                                let cmp = builder.ins().icmp(
                                    cranelift_codegen::ir::condcodes::IntCC::SignedLessThan,
                                    l,
                                    r,
                                );
                                values.insert(res.id, builder.ins().uextend(types::I64, cmp));
                            }
                        }
                        OpKind::Store { ptr, value } => {
                            let v = *values.get(value).ok_or("missing store value")?;
                            mem.insert(*ptr, v);
                        }
                        OpKind::Load { ptr } => {
                            let v = *mem.get(ptr).ok_or("missing mem slot")?;
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, v);
                            }
                        }
                        OpKind::Alloca { .. } => {
                            if let Some(res) = op.results.first() {
                                let init = builder.ins().iconst(types::I64, 0);
                                mem.insert(res.id, init);
                            }
                        }
                        OpKind::Call { callee, args } => {
                            let callee_id = ids.get(callee).ok_or("undefined callee")?;
                            let local = module.declare_func_in_func(*callee_id, builder.func);
                            let mut arg_vals = Vec::new();
                            for a in args {
                                arg_vals.push(*values.get(a).ok_or("missing call arg")?);
                            }
                            let call = builder.ins().call(local, &arg_vals);
                            let results = builder.inst_results(call);
                            if let Some(res) = op.results.first() {
                                values.insert(res.id, results[0]);
                            }
                        }
                        OpKind::Return { value } => {
                            let ret = match value {
                                Some(v) => *values.get(v).ok_or("missing return")?,
                                None => builder.ins().iconst(types::I64, 0),
                            };
                            builder.ins().return_(&[ret]);
                        }
                        OpKind::Branch { target } => {
                            let dest = *block_map.get(target).ok_or("missing branch")?;
                            builder.ins().jump(dest, &[]);
                        }
                        OpKind::CondBranch {
                            cond,
                            then_target,
                            else_target,
                        } => {
                            let c = *values.get(cond).ok_or("missing cond")?;
                            let zero = builder.ins().iconst(types::I64, 0);
                            let cmp = builder.ins().icmp(
                                cranelift_codegen::ir::condcodes::IntCC::NotEqual,
                                c,
                                zero,
                            );
                            let then_b = *block_map.get(then_target).ok_or("missing then")?;
                            let else_b = *block_map.get(else_target).ok_or("missing else")?;
                            builder.ins().brif(cmp, then_b, &[], else_b, &[]);
                        }
                        _ => {}
                    }
                }
            }

            builder.seal_all_blocks();
            builder.finalize();

            if let Err(err) = cranelift_codegen::verify_function(&ctx.func, isa.flags()) {
                return Err(format!("verify {}: {err}", func.name));
            }

            module
                .define_function(func_id, &mut ctx)
                .map_err(|e| e.to_string())?;
            module.clear_context(&mut ctx);
        }
        Ok(())
    }
}
