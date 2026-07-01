# Utah Omni-Compiler — Technical Guide

*For engineers. We assume you know what a compiler is. We do not assume you have read a paper since grad school.*

---

## Executive Summary (Yes, Even You Get One)

Utah is an 8-crate Rust workspace implementing a **semantic-to-hardware compilation pipeline** with:

- MLIR-style multi-level IR and progressive lowering
- ML-guided pass ordering (RL) and register allocation (GNN interference graphs)
- Optional Z3-backed SMT verification
- Cranelift JIT and object emission
- Cross-language frontends (C, Python, Rust, Utah) fused to a single IR
- Content-addressable semantic caching with optional HTTP peer federation

It is not LLVM. It is not a toy. It is a **deliberately ambitious integration prototype** that wires together techniques that normally live in separate research prototypes.

---

## Workspace Layout

```
utah/                 CLI + driver (orchestration)
crates/utah-ir/       Dialect IR, UML lattice, semantic hashing
crates/utah-frontend/ Lexer/parser, fusion bridges, intent, LSP
crates/utah-passes/   Classical opts, polyhedral hints, shadow branches, superopt
crates/utah-verify/   Translation validation, SMT (Z3 optional)
crates/utah-ml/       RL phase orderer, GNN regalloc
crates/utah-backend/  Cranelift native, multi-target text emission, interpreter
crates/utah-runtime/  Semantic cache, cPGO, distributed cache
```

---

## Compilation Pipeline

1. **Frontend** — `parse_source(lang, source)` dispatches to Utah/C/Python/Rust parsers → unified AST.
2. **Semantic lowering** — AST → `utah-ir::Module` with per-function `SemanticHash` (BLAKE3).
3. **Cache lookup** — Local or distributed (`UTAH_CACHE_PEERS`); skipped for native JIT runs.
4. **Intent analysis** — `// GOAL:` comments vs implemented symbols (alignment score).
5. **ML phase ordering** — `RlPhaseOrderer` explores pass permutations (50 episodes, heuristic scoring).
6. **Pass pipeline** — Constant fold, CSE, LICM, DCE at O1–O3; polyhedral loop nest hints.
7. **Shadow branches** — `ShadowBranchPass` inserts `OpKind::ShadowBranch` before conditional branches.
8. **Verification** — `SmtSolver::verify_module`, bounds warnings, `BoundsChecker` optional guard insertion.
9. **GNN regalloc** — Interference graph coloring on `petgraph::UnGraph`.
10. **Omni-backend** — Progressive lowering to UML; GPU kernel extraction heuristics.
11. **Emission** — Utah ASM, LLVM IR text, WASM text, UML JSON, or Cranelift object/JIT.

---

## IR Model

Dialect levels (`DialectLevel`):

| Level | Dialect | Purpose |
|-------|---------|---------|
| High | `utah.high`, `utah.tensor` | Domain ops (matmul, reduce) |
| Mid | `utah.mid` | SSA, control flow, alloca/load/store |
| Low | `utah.low` | Memory operations |
| Target | `utah.target` | SIMD/GPU launch placeholders |
| UML | `utah.uml` | Universal Morphic Lattice nodes |

`MorphicLattice` materializes dataflow as a spatial graph with `remorph(hw_fingerprint)` for runtime ISA adaptation (architectural hook).

---

## Native Codegen (Cranelift 0.117)

- `CraneliftBackend::compile_jit` → `JitExecutable::call_main() -> i64`
- `CraneliftBackend::compile_object` → COFF/ELF bytes via `cranelift-object`
- Calling convention: `WindowsFastcall` on Windows, `SystemV` elsewhere
- Pre-define all functions, then `define_function` with `FunctionBuilder`
- Separate `mem` map for alloca/store/load (Utah `ValueId` → Cranelift `Value`)

**Known limitation:** Native path is correct for straight-line + call patterns; complex CFG + Windows policy may block JIT execution (WDAC error 4551).

---

## Verification

Default: `utah-enhanced-smt` (checked arithmetic, loop invariant heuristics).

With feature flag:

```bash
cargo build -p utah-verify --features z3
```

Z3 proves overflow absence and infers loop bounds when the library is present.

`TranslationValidator` checks side-effecting op counts across passes (structural sanity, not full refinement).

---

## Distributed Cache Protocol

- `GET /utah-cache/{hash}` → JSON `CacheEntry`
- `PUT /utah-cache/{hash}` → store artifact
- `utah cache-serve --port 9847` — minimal HTTP/1.1 over `TcpListener`

Peers configured via `UTAH_CACHE_PEERS=http://host:port` (comma-separated).

---

## CLI Reference

```bash
utah compile <file> [-O o2] [--format asm|wasm|llvm|uml|json|object] [-o out]
utah run <file>                    # IR interpreter
utah native <file>                 # Cranelift JIT
utah lsp <file>                    # Diagnostics JSON
utah cache-serve --port 9847
utah features
```

---

## What Is Actually Impressive (Technical Framing)

Most production compilers pick **one** innovation and ship it in ten years:

| Technique | Typical home | Utah |
|-----------|--------------|------|
| Multi-level IR | MLIR (Google) | Integrated dialect stack |
| RL pass ordering | Research papers | Heuristic RL-style search |
| GNN regalloc | LLVM experiments | Petgraph coloring proxy |
| Semantic caching | Bazel/RECC | BLAKE3 function hashes |
| Formal verification | CompCert, Creusot | SMT hooks + Z3 optional |
| Cross-language IR | .NET CLR, WASM | C/Python/Rust fusion |
| JIT + AOT | LLVM OR Cranelift | Both in same driver |

Utah **stacks** these in one driver. That is the point: a reference architecture for what a next-gen toolchain *could* look like if you stopped pretending one team owns one concern.

---

## Building

```bash
cargo build --release
cargo run --release -- run examples/hello.utah
```

Rust 1.70+ recommended. Windows MSVC toolchain for native object emission.

---

## Honest Scope Statement

This is a **Golden Master integration build**, not a drop-in GCC replacement. It demonstrates architecture, ships working interpreter + partial native path, and provides extension points for LLVM linking, fuller polyhedral transforms, and production distributed cache.

If you expected a billion-line fork of Clang, we gently redirect you to the Children's Guide. The ideas are real. The integration is real. The "obsolete LLVM tomorrow" marketing copy is not.

---

*End of technical guide. You may now return to your standup and say "multi-crate semantic transducer" with confidence.*
