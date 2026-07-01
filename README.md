# Utah Omni-Compiler

**Semantic-to-Hardware Transducer** — a next-generation compiler architecture in Rust.

[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-1.70%2B-orange.svg)](https://www.rust-lang.org/)

> **Demo interview project — Apple**  
> This repository is a technical demonstration prepared for an interview with Apple. It showcases how a modern compiler toolchain *could* integrate multi-level IR, cross-language fusion, semantic caching, ML-guided optimization, formal verification hooks, and native code generation — in one coherent driver, not as ten disconnected research prototypes.

---

## Table of Contents

- [What Is Utah?](#what-is-utah)
- [Why Another Compiler?](#why-another-compiler)
- [How Utah Compares to Other Compilers](#how-utah-compares-to-other-compilers)
- [Key Concepts](#key-concepts)
- [Architecture](#architecture)
- [The Utah Language](#the-utah-language)
- [Quick Start](#quick-start)
- [CLI Reference](#cli-reference)
- [Compilation Pipeline](#compilation-pipeline)
- [Workspace & Crates](#workspace--crates)
- [Formal Verification (Z3)](#formal-verification-z3)
- [Semantic Cache & Distributed Federation](#semantic-cache--distributed-federation)
- [Intent Analysis](#intent-analysis)
- [Configuration](#configuration)
- [Examples](#examples)
- [Building from Source](#building-from-source)
- [Known Limitations](#known-limitations)
- [Documentation](#documentation)
- [License](#license)

---

## What Is Utah?

Most production compilers follow a familiar recipe: **parse → AST → IR → optimize → codegen**. Utah keeps that skeleton but treats compilation as a **semantic transduction problem** — transforming *meaning* (source programs, stated developer intent, and verified properties) into *hardware behavior* (machine code, WASM, LLVM IR text, or interpreted execution).

Utah is an **8-crate Rust workspace** that wires together techniques that normally live in separate tools:

| Concern | What Utah does |
|---------|----------------|
| **Frontends** | Utah, C, Python, and Rust sources fuse into one IR |
| **IR** | MLIR-inspired dialect stack with progressive lowering |
| **Optimization** | Classical passes + polyhedral hints + ML phase ordering |
| **Verification** | SMT checks (Z3 optional), bounds analysis, translation validation |
| **Codegen** | IR interpreter, Cranelift JIT/object files, multi-format text emission |
| **Runtime** | Content-addressable semantic cache with HTTP peer federation |

**What Utah is:** an ambitious **integration prototype** — a reference architecture for a next-gen toolchain.

**What Utah is not:** a drop-in replacement for GCC, Clang, or `rustc`. It demonstrates design and ships working paths for demo programs; it does not compile the Linux kernel.

---

## Why Another Compiler?

Industrial compilers optimize for **maturity and correctness on enormous codebases**. Research compilers optimize for **one novel idea**. Utah asks a different question:

> *What if one driver could stack multi-level IR, semantic caching, ML pass ordering, SMT hooks, and cross-language fusion — without pretending each concern belongs to a different decade?*

That question matters for teams building:

- **Heterogeneous toolchains** (CPU + GPU + accelerators from one semantic graph)
- **Build systems** that cache by *meaning* rather than file timestamps
- **Verified pipelines** where optimization passes must prove they preserved behavior
- **Polyglot runtimes** where C, Python, and Rust fragments compile to shared IR

Utah is a concrete, runnable sketch of that future — built to discuss architecture, tradeoffs, and extension points in a technical interview.

---

## How Utah Compares to Other Compilers

The table below is an **honest architectural comparison**. Utah integrates ideas from many ecosystems; it does not claim parity on language coverage, optimization quality, or production hardening.

### At a Glance

| Compiler / Framework | Primary role | IR model | Typical codegen | Utah overlap |
|---------------------|--------------|----------|-----------------|--------------|
| **GCC** | C/C++/Fortran/Ada system compiler | GIMPLE, RTL | Native machine code | Classical opt passes; Utah emits text, not GCC-compatible RTL |
| **Clang / LLVM** | C/C++/ObjC + LLVM ecosystem | LLVM IR (SSA) | LLVM backends (all major ISAs) | Utah can emit LLVM IR *text*; native path uses Cranelift instead |
| **rustc** | Rust language compiler | MIR → LLVM IR | LLVM | Utah has a Rust *frontend stub* (fusion), not full `rustc` semantics |
| **MLIR** | Multi-level IR infrastructure | Dialect graph | Lowers to LLVM/GPU/etc. | Utah's dialect levels mirror MLIR's philosophy; Utah is self-contained, not MLIR-linked |
| **Cranelift** | Fast JIT / lightweight codegen | CLIF | Native (x64, aarch64) | Utah's **native JIT and `.obj` emission** use Cranelift 0.117 |
| **Zig** | C interop + single-pass design | Zig IR | LLVM (optional self-hosted backend) | Utah shares "one toolchain" ambition; Zig is production-grade, Utah is demo-scale |
| **.NET (Roslyn + RyuJIT)** | Managed runtime | CIL / tiered JIT | Native via RyuJIT | Cross-language IR fusion is conceptually similar; Utah has no GC runtime |
| **WebAssembly (wasm-tools, Binaryen)** | Portable bytecode | WASM | WASM engines | Utah emits WASM *text* for inspection; not a full WASM production pipeline |
| **CompCert / Creusot** | Formally verified compilation | Various | Proven correct assembly | Utah has SMT *hooks* and optional Z3; not machine-checked end-to-end |
| **Bazel / remote cache** | Build orchestration | N/A (artifact cache) | Delegates to compilers | Utah's **semantic cache** keys on BLAKE3 hashes of lowered functions |

### Deeper Compare & Contrast

#### Utah vs LLVM / Clang

| Dimension | LLVM / Clang | Utah |
|-----------|--------------|------|
| **Maturity** | Decades; compiles OS kernels, browsers, games | Demo integration; small language subset |
| **IR** | Single mature LLVM IR + optional MLIR project | Built-in dialect stack (`utah.high` → `utah.uml`) |
| **Pass pipeline** | Hand-tuned phase ordering per `-O` level | Classical passes **plus** RL-style phase order search |
| **Verification** | Separate tools (KLEE, Alive2, etc.) | In-driver SMT solver + optional Z3 |
| **Caching** | ThinLTO modules, build-system caches | First-class **semantic** function cache + HTTP peers |
| **Frontends** | Clang, Flang, Rust via LLVM, etc. | Utah + lightweight C/Python/Rust fusion bridges |

**When LLVM wins:** production C/C++, every ISA, ecosystem (lldb, sanitizers, LTO).

**When Utah illustrates a different path:** semantic caching in the compiler driver, intent analysis, shadow-branch instrumentation, and ML pass ordering in one crate graph.

#### Utah vs GCC

GCC remains the reference for **GPL system compilation** and deep target-specific optimization. Utah does not implement register allocation via GCC's IRA/LSRA or RTL peephole passes. Utah's classical optimizations (constant folding, CSE, LICM, DCE) are pedagogically similar but operate on Utah IR at O1–O3.

#### Utah vs rustc

`rustc` owns the Rust language specification. Utah's `hello.rs` fusion frontend recognizes a **minimal subset** (functions, literals, calls) for cross-language demos — not ownership, lifetimes, traits, or async.

#### Utah vs MLIR

MLIR is the industry standard for **composable dialect lowering** inside the LLVM project. Utah borrows the *idea* (high → mid → low → target → UML) without depending on MLIR C++ libraries. That keeps the demo self-contained in Rust at the cost of ecosystem interoperability.

#### Utah vs Cranelift

Cranelift is Utah's **actual native code generator**. Utah adds everything *before* CLIF: parsing, fusion, verification, caching, and multi-format emission. Run `utah native` to exercise Cranelift JIT; run `utah compile --format object` for COFF/ELF objects.

#### Utah vs Zig

Zig pursues a **practical, shippable** language + toolchain. Utah pursues a **research-integration** showcase. Both value explicit pipelines; only Zig ships a complete language today.

---

## Key Concepts

### Semantic-to-Hardware Transduction

Compilation is modeled as preserving **semantic identity** while changing **representation**:

```
Source semantics  →  Utah IR (SSA + dialects)  →  UML lattice  →  Hardware artifacts
```

Each function receives a **semantic hash** (BLAKE3 over lowered structure). Identical semantics → identical hash → cache hit, even if source formatting differs.

### Multi-Level IR (Dialect Stack)

Inspired by MLIR, Utah keeps high-level operations alive until the right pass lowers them:

| Level | Dialect | Holds |
|-------|---------|-------|
| High | `utah.high`, `utah.tensor` | Domain ops (matrix multiply, reductions) |
| Mid | `utah.mid` | SSA, control flow, `alloca` / load / store |
| Low | `utah.low` | Memory-centric operations |
| Target | `utah.target` | SIMD / GPU launch placeholders |
| UML | `utah.uml` | Universal Morphic Lattice — hardware-agnostic topology |

### ML-Guided Optimization

- **RL phase ordering** (`utah-ml`): explores pass permutations with heuristic scoring (50 episodes in the default configuration).
- **GNN register allocation** (`utah-ml`): builds an interference graph via `petgraph` and colors registers — a stand-in for learned regalloc research.

Disable with `--no-ml` on the `compile` command.

### Formal Verification Hooks

Default build uses an **enhanced built-in SMT solver** (overflow checks, loop invariant heuristics). Optional **Z3** integration provides stronger proofs when the native Z3 library is installed.

### Shadow Branches

The `ShadowBranchPass` inserts `ShadowBranch` operations before conditional branches — an instrumentation hook for speculative / non-deterministic branching research (`utah-passes::shadow`).

### Continuous Profile-Guided Optimization (cPGO)

`utah-runtime::cpgo` records execution profiles and feeds hints back into later compilations (enabled in Golden Master feature set).

---

## Architecture

```
┌─────────────────────────────────────────────────────────────────────────┐
│  Source inputs:  .utah  |  .c  |  .py  |  .rs                          │
└───────────────────────────────────┬─────────────────────────────────────┘
                                    ▼
                    ┌───────────────────────────────┐
                    │  Cross-Language Fusion         │
                    │  (utah-frontend::fusion)       │
                    └───────────────┬───────────────┘
                                    ▼
                    ┌───────────────────────────────┐
                    │  Intent Analysis               │
                    │  // GOAL: comments vs code     │
                    └───────────────┬───────────────┘
                                    ▼
                    ┌───────────────────────────────┐
                    │  Semantic AST → Utah IR Module │
                    │  + per-function SemanticHash   │
                    └───────────────┬───────────────┘
                                    ▼
              ┌─────────────────────┴─────────────────────┐
              ▼                                           ▼
    ┌──────────────────┐                      ┌──────────────────┐
    │  Local cache      │◄──── HTTP peers ────►│  Distributed      │
    │  (.utah-cache/)   │   UTAH_CACHE_PEERS   │  cache federation │
    └────────┬─────────┘                      └──────────────────┘
             ▼
    ┌───────────────────────────────┐
    │  RL Phase Order + Pass Pipe   │
    │  fold, CSE, LICM, DCE, poly   │
    │  + ShadowBranchPass           │
    └───────────────┬───────────────┘
                    ▼
    ┌───────────────────────────────┐
    │  SMT Verification + Bounds    │
    │  Translation validation       │
    └───────────────┬───────────────┘
                    ▼
    ┌───────────────────────────────┐
    │  GNN Register Allocation      │
    └───────────────┬───────────────┘
                    ▼
    ┌───────────────────────────────┐
    │  Omni-Backend + UML Lattice   │
    │  (progressive lowering)       │
    └───────────────┬───────────────┘
                    ▼
    ┌───────────────┴───────────────────────────────┐
    │  Emission targets                              │
    ├─────────────┬─────────────┬──────────┬─────────┤
    │ Utah ASM    │ LLVM IR txt │ WASM txt │ UML JSON│
    │ Cranelift   │ IR interp   │ .obj     │         │
    │ JIT (native)│ (run)       │ (object) │         │
    └─────────────┴─────────────┴──────────┴─────────┘
```

---

## The Utah Language

Utah is a small imperative language for demos and tests. Syntax is familiar if you know C, Rust, or JavaScript:

```utah
fn add(a: i64, b: i64) -> i64 {
    return a + b;
}

fn main() -> i64 {
    let x = 10;
    let y = 20;
    return add(x, y);
}
```

### Supported constructs (v0.2)

| Feature | Example |
|---------|---------|
| Functions | `fn name(params) -> type { ... }` |
| Variables | `let x = 10;` or `let x: i64 = 10;` |
| Control flow | `if (cond) { ... } else { ... }`, `while` |
| Arithmetic / logic | `+`, `-`, `*`, `/`, `%`, comparisons, `&&`, `\|\|` |
| Calls | `factorial(n - 1)` |
| Return | `return expr;` |
| Types | `i64`, `f64`, `bool`, pointers, arrays, tensors (IR-level) |

### Intent comments

Document stated goals; the compiler reports alignment with implemented functions:

```utah
// GOAL: compute factorial recursively

fn factorial(n: i64) -> i64 {
    if (n <= 1) {
        return 1;
    } else {
        return n * factorial(n - 1);
    }
}
```

---

## Quick Start

### Prerequisites

- **Rust 1.70+** ([rustup](https://rustup.rs/))
- **Windows:** MSVC toolchain recommended for native `.obj` emission
- **Optional:** Z3 library for `--features z3` on `utah-verify`

### Build

```bash
git clone https://github.com/utahisnotastate/utahcompiler.git
cd utahcompiler
cargo build --release
```

### Run examples

```bash
# Utah language — IR interpreter
cargo run --release -- run examples/hello.utah          # → 30
cargo run --release -- run examples/factorial.utah      # → 120

# Cross-language fusion (minimal subset parsers)
cargo run --release -- run examples/hello.c
cargo run --release -- run examples/hello.py
cargo run --release -- run examples/hello.rs

# Native machine code via Cranelift JIT
cargo run --release -- native examples/hello.utah -v

# Emit a native object file (COFF on Windows, ELF elsewhere)
cargo run --release -- compile examples/hello.utah --format object -o hello.obj

# Inspect compiler capabilities
cargo run --release -- features
```

---

## CLI Reference

```
utah compile <file>   Compile source to a chosen output format
utah run <file>       Execute via the Utah IR interpreter
utah native <file>    Execute via Cranelift JIT (machine code)
utah hash <file>      Print semantic hash(es) for the module
utah lsp <file>       Export diagnostics as JSON (IDE bridge)
utah features         List active Golden Master runtime features
utah cache-clear      Remove local semantic cache entries
utah cache-serve      Start HTTP cache federation server
```

### `compile` flags

| Flag | Default | Description |
|------|---------|-------------|
| `-o`, `--output` | stdout / derived name | Output file path |
| `-O` | `o2` | Optimization level: `o0`–`o3`, `ofast`, `oz` |
| `--target` | `x86_64-windows` | Target triple string |
| `--format` | `asm` | `asm`, `wasm`, `llvm`, `uml`, `json`, `object` |
| `--run` | off | Interpret after compile |
| `--potato` | off | Potato mode (reduced feature set) |
| `--no-ml` | off | Disable ML phase ordering / GNN regalloc |
| `--no-verify` | off | Skip SMT / bounds verification |
| `--no-distributed-cache` | off | Local cache only |
| `-v`, `--verbose` | off | Debug logging (`utah=debug`) |

### Global flags

- `-v`, `--verbose` — enable detailed tracing (also respects `RUST_LOG`)

---

## Compilation Pipeline

Each `compile` / `run` / `native` invocation walks the same logical stages:

1. **Language detection** — file extension → Utah, C, Python, or Rust frontend.
2. **Parse & fuse** — unified AST via `utah-frontend::fusion`.
3. **Semantic lowering** — AST → `utah_ir::Module` with `SemanticHash` per function.
4. **Cache lookup** — BLAKE3-keyed local store; optional HTTP peer fetch (`UTAH_CACHE_PEERS`).
5. **Intent analysis** — compare `// GOAL:` comments to symbol table (alignment score).
6. **ML phase ordering** — `RlPhaseOrderer` selects pass permutation (unless `--no-ml`).
7. **Optimization** — constant fold, CSE, LICM, DCE; polyhedral loop-nest hints at higher `-O`.
8. **Shadow branches** — instrumentation pass on conditional control flow.
9. **Verification** — `SmtSolver::verify_module`, optional `BoundsChecker` guard insertion.
10. **Register allocation** — GNN-inspired graph coloring on interference graph.
11. **Omni-backend** — progressive lowering through dialect levels to UML.
12. **Emission** — chosen backend: text formats, interpreter, Cranelift JIT, or object file.

Native JIT runs skip distributed cache writes to avoid stale machine-code artifacts across hosts.

---

## Workspace & Crates

```
utahcompiler/
├── utah/                    CLI binary + driver orchestration
├── crates/
│   ├── utah-ir/             Dialect IR, ops, UML lattice, semantic hashing
│   ├── utah-frontend/       Lexer, parser, fusion, intent, LSP bridge
│   ├── utah-passes/         Classical opts, polyhedral, shadow, superopt
│   ├── utah-verify/         SMT solver, bounds checking, translation validation
│   ├── utah-ml/             RL phase ordering, GNN register allocation
│   ├── utah-backend/        Interpreter, Cranelift, multi-target emit
│   └── utah-runtime/        Semantic cache, cPGO, distributed HTTP cache
├── examples/                Sample .utah, .c, .py, .rs programs
└── docs/                    Audience-specific guides
```

| Crate | Responsibility |
|-------|----------------|
| `utah` | Clap CLI, `UtahCompiler` driver, compile reports |
| `utah-ir` | `Module`, `OpKind`, dialect levels, `MorphicLattice`, BLAKE3 hashes |
| `utah-frontend` | Utah language frontend, C/Python/Rust fusion, diagnostics, LSP JSON |
| `utah-passes` | `PassPipeline`, optimization levels, shadow branch pass |
| `utah-verify` | Enhanced SMT + optional Z3, translation validator |
| `utah-ml` | `RlPhaseOrderer`, `GnnRegisterAllocator` |
| `utah-backend` | `Interpreter`, `CraneliftBackend`, `CodeEmitter` (ASM/LLVM/WASM/UML) |
| `utah-runtime` | `SemanticCache`, `DistributedCache`, `ContinuousPgo`, feature flags |

---

## Formal Verification (Z3)

By default, `utah-verify` uses a built-in solver for overflow and loop-bound heuristics — no external dependencies.

For Z3-backed proofs:

```bash
# Install Z3 on your system first (package manager or https://github.com/Z3Prover/z3)
cargo build --release -p utah-verify --features z3
cargo build --release   # relinks workspace with Z3-enabled verify crate
```

Z3 can prove absence of signed overflow and infer simple loop bounds. `TranslationValidator` performs structural checks (e.g., side-effecting op counts) across passes — sanity checking, not full refinement proofs like CompCert.

Skip verification for faster iteration: `utah compile file.utah --no-verify`.

---

## Semantic Cache & Distributed Federation

Utah caches **lowered IR artifacts** keyed by semantic hash, not file modification time.

### Local cache

- Default directory: `.utah-cache/` (gitignored)
- Clear: `utah cache-clear`

### Distributed peers

Start a cache server on one machine:

```bash
cargo run --release -- cache-serve --port 9847
```

On clients, point to peers:

```bash
# PowerShell
$env:UTAH_CACHE_PEERS = "http://192.168.1.10:9847"

# bash
export UTAH_CACHE_PEERS=http://192.168.1.10:9847
```

### HTTP protocol (minimal)

| Method | Path | Body |
|--------|------|------|
| `GET` | `/utah-cache/{hash}` | — → JSON `CacheEntry` |
| `PUT` | `/utah-cache/{hash}` | JSON `CacheEntry` |

This is a demonstration protocol — not compatible with Bazel remote cache or GitHub Actions cache.

---

## Intent Analysis

Developers can declare goals in comments:

```utah
// GOAL: compute factorial recursively
```

`IntentAnalyzer` compares declared goals against function names and structure, reporting **alignment gaps** in compile diagnostics. This is a lightweight static check — not NLP-based code understanding.

---

## Configuration

| Variable | Purpose |
|----------|---------|
| `UTAH_CACHE_PEERS` | Comma-separated `http://host:port` list for distributed cache |
| `RUST_LOG` | Override tracing filter (e.g., `utah=debug`) |

Compile-time feature flags:

| Feature | Crate | Effect |
|---------|-------|--------|
| `z3` | `utah-verify` | Link against Z3 for SMT proofs |

---

## Examples

| File | Demonstrates | Expected (`utah run`) |
|------|--------------|----------------------|
| `examples/hello.utah` | Functions, `let`, arithmetic | `30` |
| `examples/factorial.utah` | Recursion, conditionals | `120` |
| `examples/factorial_intent.utah` | `// GOAL:` intent comments | `120` |
| `examples/parallel.utah` | Parallel / tensor hints in IR | (program-specific) |
| `examples/hello.c` | C fusion frontend | `30` |
| `examples/hello.py` | Python fusion frontend | `30` |
| `examples/hello.rs` | Rust fusion frontend | `30` |

---

## Building from Source

```bash
# Full release build
cargo build --release

# Build only the CLI crate
cargo build --release -p utah

# Run tests (if present)
cargo test --workspace

# Verbose compile of hello.utah to LLVM IR text
cargo run --release -- compile examples/hello.utah --format llvm -v
```

**Platform notes:**

- **Windows:** Native JIT may be blocked by Windows Defender Application Control (WDAC error 4551) on locked-down systems. The IR interpreter (`utah run`) still works.
- **macOS / Linux:** Cranelift uses the System V AMD64 ABI; Windows uses `WindowsFastcall`.

---

## Known Limitations

Transparency matters for a demo project:

| Area | Limitation |
|------|------------|
| **Language coverage** | Utah is a small language; C/Python/Rust frontends are stubs |
| **Native JIT** | Best for straight-line code + calls; complex CFG may differ from interpreter |
| **LLVM emission** | Textual LLVM IR for inspection — not fed into `llc` without manual fixes |
| **Verification** | Heuristic / SMT hooks — not end-to-end formal proof |
| **ML components** | RL and GNN modules are research proxies, not trained production models |
| **Distributed cache** | Minimal HTTP server; no TLS, auth, or cache eviction policy |
| **Production readiness** | Not fuzzed, not benchmarked against LLVM, not security-audited |

These boundaries are intentional: Utah is a **Golden Master integration build** for architectural discussion, not a shipping compiler.

---

## What's New in v0.2

| Feature | Module | Status |
|---------|--------|--------|
| Cranelift native JIT + object files | `utah-backend::cranelift` | JIT + COFF/ELF emission |
| Z3 SMT proofs | `utah-verify` | `cargo build -p utah-verify --features z3` |
| Cross-language fusion | `utah-frontend::fusion` | C, Python, Rust → Utah IR |
| Distributed semantic cache | `utah-runtime::distributed_cache` | HTTP peer federation |
| Shadow branch pass | `utah-passes::shadow` | Conditional-branch instrumentation |
| Intent analysis | `utah-frontend::intent` | Goal comment alignment |
| LSP diagnostics bridge | `utah-frontend::lsp` | JSON export for IDE tooling |

---

## Documentation

Additional guides for different audiences live in [`docs/`](docs/README.md):

| Guide | Audience |
|-------|----------|
| [Technical Guide](docs/technical-guide.md) | Engineers — pipeline, IR, Cranelift, cache protocol |
| [Non-Technical Guide](docs/non-technical-guide.md) | PMs and curious humans |
| [Children's Guide](docs/childrens-guide.md) | Explained simply |
| [Xbox CEO Guide](docs/xbox-ceo-guide.md) | Executive / industry briefing (condescending tone) |

---

## License

MIT — see [LICENSE](LICENSE) (or crate `license = "MIT"` in `Cargo.toml`).

---

*Utah Omni-Compiler — because the future of compilation is semantic, cached, verified, and occasionally shadow-branched.*
