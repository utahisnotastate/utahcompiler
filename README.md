# Utah Omni-Compiler v0.2.0

**Semantic-to-Hardware Transducer** — Golden Master production build.

> **Demo interview project — Apple**  
> This repository is prepared as a technical demonstration for an interview with Apple. It showcases a next-generation compiler architecture: multi-level IR, cross-language fusion, semantic caching, ML-guided optimization, formal verification hooks, and native code generation via Cranelift.
## What's New in v0.2

| Feature | Module | Status |
|---------|--------|--------|
| **Cranelift native JIT + object files** | `utah-backend::cranelift` | JIT + COFF/ELF emission |
| **Z3 SMT proofs** | `utah-verify` | `cargo build -p utah-verify --features z3` |
| **Cross-language fusion** | `utah-frontend::fusion` | C, Python, Rust → Utah IR |
| **Distributed semantic cache** | `utah-runtime::distributed_cache` | HTTP peer federation |
| **Shadow branch pass** | `utah-passes::shadow` | Non-deterministic branching |
| **Intent analysis** | `utah-frontend::intent` | Syntactic consciousness |
| **LSP diagnostics bridge** | `utah-frontend::lsp` | IDE integration JSON |

## Quick Start

```bash
cargo build --release

# Utah language
cargo run --release -- run examples/hello.utah          # → 30
cargo run --release -- run examples/factorial.utah      # → 120

# Cross-language fusion
cargo run --release -- run examples/hello.c
cargo run --release -- run examples/hello.py
cargo run --release -- run examples/hello.rs

# Native machine code (Cranelift JIT)
cargo run --release -- native examples/hello.utah -v

# Emit native object file
cargo run --release -- compile examples/hello.utah --format object -o hello.obj

# Distributed cache server
cargo run --release -- cache-serve --port 9847
# On other machines: set UTAH_CACHE_PEERS=http://your-host:9847

# LSP diagnostics JSON
cargo run --release -- lsp examples/hello.utah

# Full feature list
cargo run --release -- features
```

## Architecture

```
Source (Utah | C | Python | Rust)
        │
        ▼
  Cross-Language Fusion ──► Intent Analysis
        │
        ▼
  Semantic AST + Hash ──► Distributed Cache
        │
        ▼
  MLIR-like Dialect IR ──► RL Phase Order + GNN Regalloc
        │
        ▼
  Verified Passes + Shadow Branches + Polyhedral
        │
        ▼
  SMT Verification (Z3 optional)
        │
        ▼
  UML Lattice + Omni-Backend
        │
        ├──► Utah ASM / LLVM IR / WASM / JSON
        ├──► Cranelift Object (.obj)
        └──► Cranelift JIT (native run)
```

## Z3 Formal Verification

```bash
# Requires Z3 library installed on system
cargo build --release -p utah-verify --features z3
```

Without Z3, the enhanced built-in SMT solver provides overflow checks, loop invariants, and bounds analysis.

## Intent Comments

```utah
// GOAL: compute factorial recursively

fn factorial(n: i64) -> i64 { ... }
```

The compiler analyzes stated goals vs implemented functions and reports alignment gaps.

## Crates

- `utah` — CLI driver
- `utah-ir` — MLIR dialects + UML lattice
- `utah-frontend` — parsers, fusion, intent, LSP
- `utah-passes` — optimizations + shadow branches
- `utah-verify` — SMT + translation validation
- `utah-ml` — RL phase ordering + GNN regalloc
- `utah-backend` — Cranelift native + multi-target emit
- `utah-runtime` — cache, cPGO, distributed federation

## Documentation

Audience guides (technical, non-technical, children's, and executive/Xbox CEO briefing):

**[docs/](docs/README.md)**

## License

MIT
