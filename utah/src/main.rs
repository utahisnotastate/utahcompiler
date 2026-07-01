use clap::{Parser, Subcommand, ValueEnum};
use std::path::PathBuf;
use tracing_subscriber::EnvFilter;
use utah_backend::{EmitFormat, TargetTriple};
use utah_frontend::LspBridge;
use utah_passes::OptLevel;
use utah::{CompileOptions, UtahCompiler};

#[derive(Parser)]
#[command(
    name = "utah",
    version,
    about = "Utah Omni-Compiler — Semantic-to-Hardware Transducer (Golden Master)",
    long_about = "The Utah compiler: MLIR dialects, ML optimization, formal verification, cPGO, UML lattice, polymorphic ISA synthesis."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Compile source to target output
    Compile {
        input: PathBuf,
        #[arg(short, long)]
        output: Option<PathBuf>,
        #[arg(short = 'O', long, default_value = "o2")]
        opt: OptLevelArg,
        #[arg(short, long, default_value = "x86_64-windows")]
        target: String,
        #[arg(short, long, default_value = "asm")]
        format: FormatArg,
        #[arg(long)]
        run: bool,
        #[arg(long)]
        potato: bool,
        #[arg(long)]
        no_ml: bool,
        #[arg(long)]
        no_verify: bool,
        #[arg(long)]
        no_distributed_cache: bool,
    },

    /// Run via IR interpreter
    Run { input: PathBuf },

    /// Run via Cranelift native JIT (machine code)
    Native { input: PathBuf },

    /// Show compiler capabilities
    Features,

    /// Semantic hash of source
    Hash { input: PathBuf },

    /// Clear local semantic cache
    CacheClear {
        #[arg(default_value = ".utah-cache")]
        dir: PathBuf,
    },

    /// Serve local cache for distributed federation
    CacheServe {
        #[arg(short, long, default_value = "9847")]
        port: u16,
        #[arg(default_value = ".utah-cache")]
        dir: PathBuf,
    },

    /// Export LSP diagnostics JSON for a source file
    Lsp { input: PathBuf },
}

#[derive(Clone, Copy, ValueEnum)]
enum OptLevelArg {
    O0,
    O1,
    O2,
    O3,
    Ofast,
    Oz,
}

#[derive(Clone, Copy, ValueEnum)]
enum FormatArg {
    Asm,
    Wasm,
    Llvm,
    Uml,
    Json,
    Object,
}

fn main() {
    let cli = Cli::parse();
    let filter = if cli.verbose { "utah=debug" } else { "utah=info" };
    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(filter)))
        .init();

    match cli.command {
        Commands::Compile {
            input,
            output,
            opt,
            target,
            format,
            run,
            potato,
            no_ml,
            no_verify,
            no_distributed_cache,
        } => {
            let wrote_file = output.is_some();
            let options = CompileOptions {
                opt_level: map_opt(opt),
                target: TargetTriple::parse(&target),
                emit_format: map_format(format),
                output_path: output.map(|p| p.display().to_string()),
                verify: !no_verify,
                ml_optimize: !no_ml,
                run_after_compile: run,
                potato_mode: potato,
                distributed_cache: !no_distributed_cache,
                ..Default::default()
            };

            let compiler = UtahCompiler::new(options);
            let result = compiler.compile_file(&input);

            if !result.success {
                eprintln!("error: compilation failed");
                for d in &result.diagnostics {
                    eprintln!("  {d}");
                }
                std::process::exit(1);
            }

            if !wrote_file && result.object_bytes.is_none() {
                print!("{}", result.output);
            }

            if cli.verbose {
                print_report(&result);
            }
        }

        Commands::Run { input } => {
            let compiler = UtahCompiler::new(CompileOptions {
                run_after_compile: true,
                emit_format: EmitFormat::Json,
                ..Default::default()
            });
            let result = compiler.compile_file(&input);
            if !result.success {
                eprintln!("error: {}", result.diagnostics.join("; "));
                std::process::exit(1);
            }
            std::process::exit(result.interpret_result.unwrap_or(0) as i32);
        }

        Commands::Native { input } => {
            let compiler = UtahCompiler::new(CompileOptions {
                run_native: true,
                emit_format: EmitFormat::Object,
                ..Default::default()
            });
            let result = compiler.compile_file(&input);
            if !result.success {
                eprintln!("error: {}", result.diagnostics.join("; "));
                std::process::exit(1);
            }
            if cli.verbose {
                print_report(&result);
            }
            std::process::exit(result.native_result.unwrap_or(0) as i32);
        }

        Commands::Features => print_features(),

        Commands::Hash { input } => {
            let source = std::fs::read_to_string(&input).expect("read input");
            println!("{}", utah_ir::SemanticHasher::hash_source_normalized(&source).0);
        }

        Commands::CacheClear { dir } => {
            let _ = std::fs::remove_dir_all(&dir);
            println!("cache cleared: {}", dir.display());
        }

        Commands::CacheServe { port, dir } => {
            let dist = utah_runtime::DistributedCache::from_env(&dir);
            dist.publish_local_cache(port).expect("serve cache");
            println!("Utah cache server on http://127.0.0.1:{port}/utah-cache/{{hash}}");
            println!("Set UTAH_CACHE_PEERS=http://127.0.0.1:{port} on other machines");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            }
        }

        Commands::Lsp { input } => {
            let source = std::fs::read_to_string(&input).expect("read input");
            let lang = utah_frontend::SourceLanguage::detect(input.to_str().unwrap_or(""), &source);
            let program = utah_frontend::parse_source(lang, &source).expect("parse failed");
            let module = utah_frontend::analyze(&program, "lsp").expect("analyze failed");
            println!("{}", LspBridge::export_json_diagnostics(&module));
        }
    }
}

fn print_report(result: &utah::CompileResult) {
    eprintln!("\n--- Utah Compile Report ---");
    for d in &result.diagnostics {
        eprintln!("  {d}");
    }
    eprintln!("  features: {}", result.features_active.join(", "));
    eprintln!(
        "  cache: {} hits, {} misses",
        result.cache_hits, result.cache_misses
    );
}

fn map_opt(opt: OptLevelArg) -> OptLevel {
    match opt {
        OptLevelArg::O0 => OptLevel::O0,
        OptLevelArg::O1 => OptLevel::O1,
        OptLevelArg::O2 => OptLevel::O2,
        OptLevelArg::O3 => OptLevel::O3,
        OptLevelArg::Ofast => OptLevel::Ofast,
        OptLevelArg::Oz => OptLevel::Oz,
    }
}

fn map_format(fmt: FormatArg) -> EmitFormat {
    match fmt {
        FormatArg::Asm => EmitFormat::UtahAsm,
        FormatArg::Wasm => EmitFormat::WasmText,
        FormatArg::Llvm => EmitFormat::LlvmIr,
        FormatArg::Uml => EmitFormat::UmlLattice,
        FormatArg::Json => EmitFormat::Json,
        FormatArg::Object => EmitFormat::Object,
    }
}

fn print_features() {
    let features = utah_runtime::RuntimeFeatureSet::golden_master();
    println!("Utah Omni-Compiler v0.2.0 — Golden Master");
    println!("==========================================\n");
    println!("NEW in v0.2:");
    println!("  • Cranelift native JIT + object file emission");
    println!("  • Z3 SMT integration (cargo build --features z3 -p utah-verify)");
    println!("  • Cross-language fusion: C, Python, Rust frontends");
    println!("  • Distributed semantic cache (HTTP peer federation)");
    println!("  • Shadow branch pass (non-deterministic branching)");
    println!("  • Intent analysis (syntactic consciousness)");
    println!("  • LSP diagnostics bridge\n");
    println!("Core: MLIR dialects, UML lattice, polymorphic ISA, ML opts, cPGO, formal verification");
    println!("\nTargets:");
    for t in utah_backend::TargetRegistry::default().targets {
        println!("  • {}", t.name());
    }
    println!("\nGolden Master features ({}):", features.active_features().len());
    for f in features.active_features() {
        println!("  ✓ {f}");
    }
}
