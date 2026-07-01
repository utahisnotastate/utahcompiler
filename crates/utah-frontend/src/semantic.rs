use crate::ast::*;
use crate::diagnostics::{Diagnostic, Severity};
use utah_ir::{
    Block, Dialect, Function, Module, OpKind, Operation, SemanticHasher, Type, ValueId,
};

#[derive(Debug, Default)]
pub struct SemanticContext {
    pub diagnostics: Vec<Diagnostic>,
    pub intent_gaps: Vec<String>,
}

pub fn analyze(program: &Program, module_name: &str) -> Result<Module, Vec<Diagnostic>> {
    let mut ctx = SemanticContext::default();
    let mut module = Module::new(module_name);

    for func_decl in &program.functions {
        let func = lower_function(func_decl, &mut ctx)?;
        module.functions.push(func);
    }

    if ctx.diagnostics.iter().any(|d| d.severity == Severity::Error) {
        return Err(ctx.diagnostics);
    }

    Ok(module)
}

fn lower_function(decl: &FunctionDecl, ctx: &mut SemanticContext) -> Result<Function, Vec<Diagnostic>> {
    let dialect = if decl.attrs.iter().any(|a| a.contains("Tensor")) {
        Dialect::tensor()
    } else {
        Dialect::utah_high()
    };

    let mut func = Function::new(&decl.name, dialect);
    func.ret = lower_type(&decl.ret);

    for p in &decl.params {
        func.params.push((p.name.clone(), lower_type(&p.ty)));
    }

    let mut env: std::collections::HashMap<String, ValueId> = std::collections::HashMap::new();
    let mut locals: std::collections::HashSet<String> = std::collections::HashSet::new();
    for (name, ty) in func.params.clone() {
        let id = func.fresh_id();
        env.insert(name.clone(), id);
        func.region.entry_block_mut().args.push((name, ty));
    }

    let entry = func.region.entry.clone();
    lower_stmts(&mut func, &mut env, &mut locals, &decl.body, &entry)?;

    let has_terminator = func.region.blocks.iter().any(|b| {
        b.ops.last().is_some_and(|o| {
            matches!(
                o.kind,
                OpKind::Return { .. } | OpKind::Branch { .. } | OpKind::CondBranch { .. }
            )
        })
    });

    if !has_terminator && func.ret.kind != utah_ir::TypeKind::Void {
        ctx.diagnostics.push(
            Diagnostic::warning(format!(
                "function '{}' may fall through without return",
                decl.name
            ))
            .with_code("utah-w001"),
        );
    }

    func.semantic_hash = Some(SemanticHasher::hash_function(&func).0);
    Ok(func)
}

fn lower_stmts(
    func: &mut Function,
    env: &mut std::collections::HashMap<String, ValueId>,
    locals: &mut std::collections::HashSet<String>,
    stmts: &[Stmt],
    block_label: &str,
) -> Result<(), Vec<Diagnostic>> {
    for stmt in stmts {
        lower_stmt(func, env, locals, stmt, block_label)?;
    }
    Ok(())
}

fn lower_stmt(
    func: &mut Function,
    env: &mut std::collections::HashMap<String, ValueId>,
    locals: &mut std::collections::HashSet<String>,
    stmt: &Stmt,
    block_label: &str,
) -> Result<(), Vec<Diagnostic>> {
    match stmt {
        Stmt::Let { name, ty, value } => {
            let val_id = lower_expr(func, env, locals, value, block_label)?;
            let ty = ty.as_ref().map(lower_type).unwrap_or(Type::i64());
            let alloca_id = func.fresh_id();
            {
                let block = func.region.block_mut(block_label).unwrap();
                block.ops.push(
                    Operation::new(Dialect::utah_mid(), OpKind::Alloca {
                        ty: ty.clone(),
                        count: None,
                    })
                    .with_result(Type::ptr(ty.clone()), Some(format!("{name}.addr")), alloca_id),
                );
                block.ops.push(Operation::new(
                    Dialect::utah_mid(),
                    OpKind::Store {
                        ptr: alloca_id,
                        value: val_id,
                    },
                ));
            }
            env.insert(name.clone(), alloca_id);
            locals.insert(name.clone());
        }
        Stmt::Expr(expr) => {
            lower_expr(func, env, locals, expr, block_label)?;
        }
        Stmt::Return(val) => {
            let value = match val {
                Some(e) => Some(lower_expr(func, env, locals, e, block_label)?),
                None => None,
            };
            func.region.block_mut(block_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Return { value },
            ));
        }
        Stmt::If {
            cond,
            then_body,
            else_body,
        } => {
            let cond_id = lower_expr(func, env, locals, cond, block_label)?;
            let then_label = format!("{block_label}.then");
            let else_label = format!("{block_label}.else");
            let merge_label = format!("{block_label}.merge");

            func.region.block_mut(block_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::CondBranch {
                    cond: cond_id,
                    then_target: then_label.clone(),
                    else_target: else_label.clone(),
                },
            ));

            func.region.add_block(Block::new(&then_label));
            lower_stmts(func, env, locals, then_body, &then_label)?;
            func.region.block_mut(&then_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Branch {
                    target: merge_label.clone(),
                },
            ));

            func.region.add_block(Block::new(&else_label));
            if let Some(else_stmts) = else_body {
                lower_stmts(func, env, locals, else_stmts, &else_label)?;
            }
            func.region.block_mut(&else_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Branch {
                    target: merge_label.clone(),
                },
            ));

            func.region.add_block(Block::new(&merge_label));
        }
        Stmt::While { cond, body } => {
            let header = format!("{block_label}.while.header");
            let body_label = format!("{block_label}.while.body");
            let exit = format!("{block_label}.while.exit");

            func.region.block_mut(block_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Branch {
                    target: header.clone(),
                },
            ));

            func.region.add_block(Block::new(&header));
            let cond_id = lower_expr(func, env, locals, cond, &header)?;
            func.region.block_mut(&header).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::CondBranch {
                    cond: cond_id,
                    then_target: body_label.clone(),
                    else_target: exit.clone(),
                },
            ));

            func.region.add_block(Block::new(&body_label));
            lower_stmts(func, env, locals, body, &body_label)?;
            func.region.block_mut(&body_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Branch { target: header },
            ));

            func.region.add_block(Block::new(&exit));
        }
        Stmt::Block(body) => lower_stmts(func, env, locals, body, block_label)?,
        Stmt::For { .. } => {
            return Err(vec![Diagnostic::error("for loops not yet lowered")]);
        }
    }
    Ok(())
}

fn lower_expr(
    func: &mut Function,
    env: &std::collections::HashMap<String, ValueId>,
    locals: &std::collections::HashSet<String>,
    expr: &Expr,
    block_label: &str,
) -> Result<ValueId, Vec<Diagnostic>> {
    let id = match expr {
        Expr::IntLit(n) => {
            let id = func.fresh_id();
            func.region.block_mut(block_label).unwrap().ops.push(
                Operation::new(Dialect::utah_mid(), OpKind::ConstI64 { value: *n })
                    .with_result(Type::i64(), None, id),
            );
            id
        }
        Expr::FloatLit(n) => {
            let id = func.fresh_id();
            func.region.block_mut(block_label).unwrap().ops.push(
                Operation::new(Dialect::utah_mid(), OpKind::ConstF64 { value: *n })
                    .with_result(Type::f64(), None, id),
            );
            id
        }
        Expr::BoolLit(b) => {
            let id = func.fresh_id();
            func.region.block_mut(block_label).unwrap().ops.push(
                Operation::new(
                    Dialect::utah_mid(),
                    OpKind::ConstI64 {
                        value: if *b { 1 } else { 0 },
                    },
                )
                .with_result(Type::bool(), None, id),
            );
            id
        }
        Expr::Ident(name) => {
            let ptr = env.get(name).copied().ok_or_else(|| {
                vec![Diagnostic::error(format!("undefined variable '{name}'"))]
            })?;
            if locals.contains(name) {
                let id = func.fresh_id();
                func.region.block_mut(block_label).unwrap().ops.push(
                    Operation::new(Dialect::utah_mid(), OpKind::Load { ptr })
                        .with_result(Type::i64(), None, id),
                );
                return Ok(id);
            }
            return Ok(ptr);
        }
        Expr::Binary { op, lhs, rhs } => {
            let l = lower_expr(func, env, locals, lhs, block_label)?;
            let r = lower_expr(func, env, locals, rhs, block_label)?;
            let id = func.fresh_id();
            let kind = match op {
                BinOp::Add => OpKind::Add { lhs: l, rhs: r },
                BinOp::Sub => OpKind::Sub { lhs: l, rhs: r },
                BinOp::Mul => OpKind::Mul { lhs: l, rhs: r },
                BinOp::Div => OpKind::Div { lhs: l, rhs: r },
                BinOp::Mod => OpKind::Mod { lhs: l, rhs: r },
                BinOp::Eq => OpKind::CmpEq { lhs: l, rhs: r },
                BinOp::Ne => OpKind::CmpNe { lhs: l, rhs: r },
                BinOp::Lt => OpKind::CmpLt { lhs: l, rhs: r },
                BinOp::Le => OpKind::CmpLe { lhs: l, rhs: r },
                BinOp::Gt => OpKind::CmpGt { lhs: l, rhs: r },
                BinOp::Ge => OpKind::CmpGe { lhs: l, rhs: r },
                BinOp::And => OpKind::And { lhs: l, rhs: r },
                BinOp::Or => OpKind::Or { lhs: l, rhs: r },
            };
            func.region.block_mut(block_label).unwrap().ops.push(
                Operation::new(Dialect::utah_mid(), kind).with_result(Type::i64(), None, id),
            );
            id
        }
        Expr::Unary { op, expr } => {
            let input = lower_expr(func, env, locals, expr, block_label)?;
            let id = func.fresh_id();
            let kind = match op {
                UnOp::Neg => OpKind::Neg { input },
                UnOp::Not => OpKind::Not { input },
            };
            func.region.block_mut(block_label).unwrap().ops.push(
                Operation::new(Dialect::utah_mid(), kind).with_result(Type::i64(), None, id),
            );
            id
        }
        Expr::Call { callee, args } => {
            let arg_ids: Result<Vec<_>, _> = args
                .iter()
                .map(|a| lower_expr(func, env, locals, a, block_label))
                .collect();
            let arg_ids = arg_ids?;
            let id = func.fresh_id();
            if callee == "matmul" && arg_ids.len() == 2 {
                func.region.block_mut(block_label).unwrap().ops.push(
                    Operation::new(
                        Dialect::tensor(),
                        OpKind::TensorMatmul {
                            lhs: arg_ids[0],
                            rhs: arg_ids[1],
                        },
                    )
                    .with_result(Type::tensor(Type::f64(), vec![]), None, id),
                );
            } else {
                func.region.block_mut(block_label).unwrap().ops.push(
                    Operation::new(
                        Dialect::utah_mid(),
                        OpKind::Call {
                            callee: callee.clone(),
                            args: arg_ids,
                        },
                    )
                    .with_result(Type::i64(), None, id),
                );
            }
            id
        }
        Expr::Index { base, index } => {
            let base_id = lower_expr(func, env, locals, base, block_label)?;
            let index_id = lower_expr(func, env, locals, index, block_label)?;
            let id = func.fresh_id();
            let check_id = func.fresh_id();
            let block = func.region.block_mut(block_label).unwrap();
            block.ops.push(
                Operation::new(
                    Dialect::utah_mid(),
                    OpKind::BoundsCheck {
                        ptr: base_id,
                        len: index_id,
                        index: index_id,
                    },
                )
                .with_result(Type::bool(), None, check_id),
            );
            block.ops.push(
                Operation::new(Dialect::utah_mid(), OpKind::Load { ptr: base_id })
                    .with_result(Type::i64(), None, id),
            );
            id
        }
        Expr::Assign { target, value } => {
            let val_id = lower_expr(func, env, locals, value, block_label)?;
            let ptr = env.get(target).copied().ok_or_else(|| {
                vec![Diagnostic::error(format!("undefined variable '{target}'"))]
            })?;
            func.region.block_mut(block_label).unwrap().ops.push(Operation::new(
                Dialect::utah_mid(),
                OpKind::Store { ptr, value: val_id },
            ));
            val_id
        }
        Expr::StringLit(_) => {
            return Err(vec![Diagnostic::error("string literals not yet supported in IR")]);
        }
    };
    Ok(id)
}

fn lower_type(ty: &TypeExpr) -> Type {
    match ty {
        TypeExpr::Named(n) => match n.as_str() {
            "i8" | "i32" => Type::i32(),
            "i64" => Type::i64(),
            "bool" => Type::bool(),
            "void" => Type::void(),
            "f64" => Type::f64(),
            _ => Type::i64(),
        },
        TypeExpr::Ptr(inner) => Type::ptr(lower_type(inner)),
        TypeExpr::Array { element, length } => Type {
            kind: utah_ir::TypeKind::Array {
                element: Box::new(lower_type(element)),
                length: *length,
            },
        },
        TypeExpr::Tensor { element, shape } => Type::tensor(lower_type(element), shape.clone()),
    }
}
