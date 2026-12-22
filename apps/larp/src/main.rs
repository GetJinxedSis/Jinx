//! `larp`: the command-line front end.
//!
//! Every command reads the user's own files and writes only to stdout or to
//! the user's cache directory (outside the repository).

mod advisor;
mod agility;
mod census;
mod copyback;
#[cfg(windows)]
mod cpu_guard;
mod first_person_fov;
mod hair;
mod heap_events;
mod hooks;
mod host_name;
mod hud_virtual;
mod inspect;
mod jobpool;
mod letterbox;
mod mips;
mod mods;
#[cfg(windows)]
mod nvprofile;
mod pieces;
mod poolfix;
mod poolfull;
mod precompile;
mod prompt_switch;
mod shader_cert;
mod rage_opt;
mod rain;
mod remake;
mod run;
mod shader;
mod subrender;
mod thread_policy;
mod translate;
mod vehfree;
mod vehlock;
mod weather;
mod ziplogs;

use std::path::PathBuf;

use anyhow::Result;
use clap::{Parser, Subcommand, ValueEnum};

/// The process's global allocator: mimalloc v3 (bundled by `mimalloc`, no
/// CRT `malloc` override) so multi-threaded translation and recording avoid
/// Windows system-heap lock contention (PR #2100).
#[cfg(not(feature = "diagnostics"))]
#[global_allocator]
static HEAP: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[cfg(feature = "diagnostics")]
#[global_allocator]
static HEAP: larp_gpu::Counting<mimalloc::MiMalloc> = larp_gpu::Counting(mimalloc::MiMalloc);

/// Note on mimalloc large OS pages: on MSVC, mimalloc initializes inside its
/// PE TLS callback (`.CRT$XLB`) before C/C++ initializers run, so enabling
/// mimalloc OS large pages requires `MIMALLOC_ALLOW_LARGE_OS_PAGES=1` in the
/// launcher environment (with `SeLockMemoryPrivilege` granted). `LARP_LARGE_PAGES`
/// independently controls explicit `VirtualAlloc(MEM_LARGE_PAGES)` buffers in
/// `larp-core::large_pages` and `larp-hle::modules::xmem`.
#[cfg(test)]
mod mimalloc_allocator_tests {
    #[test]
    fn mimalloc_global_allocator_round_trips_and_large_pages_default_off() {
        let mut buf: Vec<u64> = Vec::with_capacity(4096);
        for i in 0..4096u64 {
            buf.push(i.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        }
        assert_eq!(buf[4095], 4095u64.wrapping_mul(0x9E37_79B9_7F4A_7C15));
        if std::env::var_os("LARP_LARGE_PAGES").is_none()
            && std::env::var_os("LARP_OPT_ACTIVE").is_none()
        {
            assert!(!larp_core::large_pages::is_active());
        }
    }
}

#[derive(Parser)]
#[command(
    name = "jinx",
    version,
    about = "Jinx — Performance-engineered Xbox Series D3D12 translation runtime for Windows"
)]
struct Cli {
    /// Display language (e.g. en, de, fr, es, pl, pt-BR, ru, tr, zh-CN, zh-TW, auto).
    #[arg(long, global = true, value_name = "TAG")]
    lang: Option<String>,
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Summarise one PE image: headers, sections, imports, TLS, build id.
    Inspect {
        file: PathBuf,
        /// List every imported function.
        #[arg(long)]
        imports: bool,
        /// List every exported function.
        #[arg(long)]
        exports: bool,
    },
    /// Aggregate the imports of every PE image under the given paths and
    /// show which ones our runtime covers. Defaults to the game directory
    /// (`LARP_GAME_DIR`).
    Census {
        paths: Vec<PathBuf>,
        /// Do not count host pass-through as covered.
        #[arg(long)]
        strict: bool,
        /// List every missing `dll!function`, most used first.
        #[arg(long)]
        missing: bool,
    },
    /// List the `dll!export` pairs an import library describes.
    LibExports {
        lib: PathBuf,
        /// List every export, not just per-DLL counts.
        #[arg(long)]
        list: bool,
    },
    /// Find shader containers in files or directories (also inside engine
    /// archives, if uncompressed) and report their layout.
    ShaderInfo {
        paths: Vec<PathBuf>,
        /// Print one line per container found.
        #[arg(long)]
        verbose: bool,
        /// Also list the decoded native instructions (implies --verbose).
        #[arg(long)]
        disasm: bool,
    },
    /// Run every shader found (containers, SGD5 files) through the
    /// translator and report what it cannot handle yet.
    Translate {
        paths: Vec<PathBuf>,
        /// Check emitted DXIL with dxil.dll's validator (`LARP_DXIL`,
        /// else the newest Windows SDK's).
        #[arg(long)]
        validate: bool,
        /// Also create a host D3D12 pipeline for each emitted shader.
        #[arg(long)]
        pipelines: bool,
        /// Print one line per program and outcome.
        #[arg(long)]
        list: bool,
        /// Worker threads (default: every logical core).
        #[arg(long)]
        jobs: Option<std::num::NonZeroUsize>,
    },
    /// Prepare, map and bind a title executable; with --execute, run it.
    Run {
        exe: PathBuf,
        /// What unimplemented imports do when called.
        #[arg(long, value_enum, default_value_t = Unimplemented::Trap)]
        unimplemented: Unimplemented,
        /// Disable host pass-through (everything must be implemented by us).
        #[arg(long)]
        strict: bool,
        /// Actually start the title. Without it, stop after binding.
        #[arg(long)]
        execute: bool,
        /// The console model the title sees (device type, memory). Without
        /// it, the one chosen in the settings menu, else Series X.
        #[arg(long, value_enum)]
        console: Option<Console>,
        /// The title's budget for streamed memory (texture levels and
        /// geometry) in MB, in place of the one it sets for the console it
        /// sees: for a card with less memory than that console. Lower
        /// only; the title drops levels to fit.
        #[arg(long, value_name = "MB", value_parser = parse_budget_mb)]
        stream_budget: Option<u64>,
        /// The budget of the card's memory the layer goes by, in MB, in
        /// place of the system's where it is lower: for a card other
        /// programs share, or to run as a smaller card.
        #[arg(long, value_name = "MB", value_parser = parse_budget_mb)]
        card_budget: Option<u64>,
        /// Arguments for the title, after `--` (it reads the whole command
        /// line; a title that relaunches itself passes some).
        #[arg(last = true)]
        title_args: Vec<String>,
    },
    /// Show the paths the environment gives (`LARP_GAME_DIR`,
    /// `LARP_CACHE_DIR`, `LARP_DATA_DIR`) and check them.
    Config,
    /// Bundle the latest logs and settings into a `.zip` with the Windows
    /// username stripped out for safe bug reports.
    ZipLogs,
    /// Work with pipeline recipe catalogs.
    Catalog {
        #[command(subcommand)]
        action: CatalogAction,
    },
    /// Precompile cached pipelines ahead of launch.
    Precompile(precompile::Args),
    #[command(about = "Produce or inspect VICCERT2 incremental shader translation certificates")]
    ShaderCert {
        #[command(subcommand)]
        action: shader_cert::Action,
    },
    /// Inspect or set NVIDIA's shader heap (driver setting `0x001ABC0F`) to
    /// 1024 or 2048 MiB to prevent `0x887A0005` Device Lost crashes.
    #[cfg(windows)]
    NvProfile {
        /// Set the shader heap to 1024 or 2048 MiB (requires Administrator).
        #[arg(long, value_name = "MB")]
        mb: Option<u32>,
        /// Remove the "Larp (shader heap)" profile (requires Administrator).
        #[arg(long)]
        remove: bool,
        /// Extra executable names to include alongside `larp.exe`.
        #[arg(long = "exe", value_name = "EXE")]
        exes: Vec<String>,
        /// Additional driver profile settings offered by the launcher (ID=VALUE).
        #[arg(long = "set", value_name = "ID=VALUE", value_parser = nvprofile::parse_driver_setting, requires = "mb", conflicts_with = "remove")]
        settings: Vec<(u32, u32)>,
    },
    #[cfg(windows)]
    #[command(about = "Print the build this CPU should run: znver5, alderlake or x86-64-v3")]
    CpuVariant,
}

#[derive(Subcommand)]
enum CatalogAction {
    /// Merge the drawn and quad key lists and the recipe lists of each input
    /// directory into sorted lists and one sanitized `VICPSOS2` catalog.
    Merge {
        /// Directory to write the merged files into.
        #[arg(long)]
        out: PathBuf,
        /// Directories holding `drawn-pipelines.txt`, `quad-pipelines.txt`
        /// or `created-pipelines.bin`.
        #[arg(required = true)]
        inputs: Vec<PathBuf>,
    },
}

#[derive(Clone, Copy, ValueEnum)]
enum Unimplemented {
    Trap,
    Zero,
}

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Console {
    SeriesX,
    SeriesS,
}

const MAX_BUDGET_MB: u64 = 1_048_576;

fn parse_budget_mb(value: &str) -> Result<u64, String> {
    let mb = value
        .parse::<u64>()
        .map_err(|_| format!("budget must be a positive integer in MB (1..={MAX_BUDGET_MB})"))?;
    if (1..=MAX_BUDGET_MB).contains(&mb) {
        Ok(mb)
    } else {
        Err(format!(
            "budget must be a positive integer in MB (1..={MAX_BUDGET_MB})"
        ))
    }
}

#[cfg(any(windows, test))]
fn only_asks_cpu_variant(args: impl IntoIterator<Item = std::ffi::OsString>) -> bool {
    let mut rest = args.into_iter().skip(1);
    rest.next().is_some_and(|arg| arg == "cpu-variant") && rest.next().is_none()
}

fn main() -> Result<()> {
    #[cfg(windows)]
    if only_asks_cpu_variant(std::env::args_os()) {
        println!("{}", cpu_guard::host_variant());
        return Ok(());
    }
    agility::choose();
    larp_core::logging::init();
    tracing::info!(
        allocator = if cfg!(feature = "diagnostics") {
            "Counting<mimalloc-v3>"
        } else {
            "mimalloc-v3"
        },
        "global allocator: active"
    );
    let _ = larp_core::large_pages::init();
    larp_tracy::thread_name("larp-main");
    larp_tracy::wait_for_profiler();
    let cli = Cli::parse();
    larp_core::i18n::initialize(cli.lang.as_deref());
    let result = match cli.command {
        Command::Inspect {
            file,
            imports,
            exports,
        } => inspect::run(&file, imports, exports),
        Command::Census {
            paths,
            strict,
            missing,
        } => census::run(paths, strict, missing),
        Command::LibExports { lib, list } => inspect::lib_exports(&lib, list),
        Command::ShaderInfo {
            paths,
            verbose,
            disasm,
        } => shader::run(paths, verbose || disasm, disasm),
        Command::Translate {
            paths,
            validate,
            pipelines,
            list,
            jobs,
        } => {
            // `LARP_VIEW_LIMIT=<null slot>`: translate as on a host whose view heap is capped
            // there, with the end of the title's slots that follows from it.
            if let Some(n) = view_limit_from_env(std::env::var("LARP_VIEW_LIMIT").ok().as_deref()) {
                larp_hle::translate_as_host(n);
            }
            translate::run(paths, validate, pipelines, list, jobs.map(std::num::NonZeroUsize::get))
        }
        Command::Run {
            exe,
            unimplemented,
            strict,
            execute,
            console,
            stream_budget,
            card_budget,
            title_args,
        } => {
            // First thing on the execute path, before anything that can load a
            // DLL: `menu_choices` below queries NVIDIA's API, and `nvapi64.dll`
            // pulls in a `winmm.dll` proxy beside larp.exe as its own
            // dependency. A proxy or mod reads the process' name once, in its
            // `DllMain`, so `LARP_HOST_NAME` (see `host_name::apply`) has to
            // be in place by then, or a patch gated on that name stays off.
            let host = execute.then(host_name::apply);
            if execute {
                mods::load_xinput()?;
            }
            // The start options chosen in the settings menu, where the
            // environment and the command line leave them.
            let (stream_budget, card_budget) = run::menu_choices(&exe, stream_budget, card_budget);
            let deferred = host.map(|host| {
                // Load early mods before `advisor::check()` (which pulls in `nvapi64.dll` ->
                // `winmm.dll` proxies like OptiScaler; loading mods first avoids re-entrant
                // DllMain AV / stack overflow).
                let deferred = mods::load_early(host);
                advisor::check();
                thread_policy::start();
                deferred
            }).unwrap_or_default();
            run::run(
                &exe,
                unimplemented,
                strict,
                execute,
                console,
                stream_budget,
                card_budget,
                &title_args,
                deferred,
            )
        }
        Command::Config => show_config(),
        Command::ZipLogs => ziplogs::run(),
        Command::Catalog { action: CatalogAction::Merge { out, inputs } } => {
            larp_pipeline::catalog::merge(&inputs, &out).map(|stats| println!("{stats}"))
        }
        Command::Precompile(args) => precompile::run(&args),
        Command::ShaderCert { action } => shader_cert::run(action),
        #[cfg(windows)]
        Command::NvProfile { mb, remove, exes, settings } => {
            let own = std::env::current_exe()
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()));
            let names = nvprofile::exe_names(own.as_deref(), &exes);
            if remove {
                nvprofile::remove()
            } else if let Some(mb) = mb {
                nvprofile::install(mb, &names, &settings)
            } else {
                nvprofile::status(&names)
            }
        }
        #[cfg(windows)]
        Command::CpuVariant => {
            println!("{}", cpu_guard::host_variant());
            Ok(())
        }
    };
    larp_core::logging::flush(larp_core::logging::FLUSH_LIMIT);
    result
}

#[cfg(test)]
mod tests {
    use super::{only_asks_cpu_variant, parse_budget_mb, CatalogAction, Cli, Command};
    use clap::Parser;

    #[test]
    fn only_a_bare_cpu_variant_takes_the_quiet_path() {
        let asks = |args: &[&str]| only_asks_cpu_variant(args.iter().map(std::ffi::OsString::from));
        assert!(asks(&["larp.exe", "cpu-variant"]));
        assert!(!asks(&["larp.exe"]));
        assert!(!asks(&["larp.exe", "cpu-variant", "extra"]));
        assert!(!asks(&["larp.exe", "--lang", "fr", "cpu-variant"]));
        assert!(!asks(&["larp.exe", "CPU-VARIANT"]));
        assert!(!asks(&["larp.exe", "run"]));
    }

    #[cfg(windows)]
    #[test]
    fn cpu_variant_is_a_subcommand_without_arguments() {
        let parsed = Cli::try_parse_from(["larp", "cpu-variant"]).unwrap();
        assert!(matches!(parsed.command, Command::CpuVariant));
        assert!(Cli::try_parse_from(["larp", "cpu-variant", "extra"]).is_err());
    }

    #[test]
    fn catalog_merge_takes_an_output_and_at_least_one_input() {
        let parsed = Cli::try_parse_from(["larp", "catalog", "merge", "--out", "o", "a", "b"]);
        let Ok(Cli { command: Command::Catalog { action }, .. }) = parsed else {
            panic!("catalog merge did not parse");
        };
        let CatalogAction::Merge { out, inputs } = action;
        assert_eq!(out, std::path::Path::new("o"));
        assert_eq!(inputs, ["a", "b"].map(std::path::PathBuf::from));
        assert!(Cli::try_parse_from(["larp", "catalog", "merge", "--out", "o"]).is_err());
        assert!(Cli::try_parse_from(["larp", "catalog", "merge", "a"]).is_err());
    }

    #[test]
    fn budget_parser_accepts_positive_values_without_shift_overflow() {
        assert_eq!(parse_budget_mb("1").unwrap(), 1);
        assert_eq!(parse_budget_mb("1048576").unwrap(), 1_048_576);
        assert!(parse_budget_mb("0").is_err());
        assert!(parse_budget_mb("1048577").is_err());
        assert!(parse_budget_mb("18446744073709551615").is_err());
    }

    #[test]
    fn run_budgets_reject_zero_and_values_above_one_tib() {
        for option in ["--stream-budget", "--card-budget"] {
            for value in ["0", "1048577"] {
                let parsed = Cli::try_parse_from(["larp", "run", "game.exe", option, value]);
                assert!(parsed.is_err(), "{option} {value} should be rejected");
            }
        }
        assert!(Cli::try_parse_from([
            "larp",
            "run",
            "game.exe",
            "--stream-budget",
            "1048576",
            "--card-budget",
            "1"
        ])
        .is_ok());
    }
}

fn show_config() -> Result<()> {
    let cfg = larp_core::Config::load()?;
    let game = match &cfg.game_dir {
        Some(p) if p.exists() => format!("{}", p.display()),
        Some(p) => format!("{}  (does not exist)", p.display()),
        None => "(not set)".to_owned(),
    };
    let tag = larp_core::i18n::language();
    let lang_name = larp_core::i18n::language_name(tag).unwrap_or(tag);
    println!("language    : {tag} ({lang_name})");
    println!("game_dir    : {game}");
    println!("cache_dir   : {}", cfg.cache_dir.display());
    println!("data_dir    : {}", cfg.data_dir.display());
    for p in cfg.game_dir.iter().chain([&cfg.cache_dir, &cfg.data_dir]) {
        if let Err(e) = larp_core::ensure_outside_repo(p) {
            println!("POLICY VIOLATION: {e}");
        }
    }
    Ok(())
}

#[cfg(test)]
#[test]
fn translate_requires_a_positive_worker_count() {
    let zero = Cli::try_parse_from(["larp", "translate", "--jobs", "0"]);
    assert_eq!(zero.err().unwrap().kind(), clap::error::ErrorKind::ValueValidation);
    assert!(Cli::try_parse_from(["larp", "translate", "--jobs", "1"]).is_ok());
    assert!(Cli::try_parse_from(["larp", "translate"]).is_ok());
}

/// Paths given on the command line, or the game directory (`LARP_GAME_DIR`).
pub(crate) fn default_paths(paths: Vec<PathBuf>) -> Result<Vec<PathBuf>> {
    use anyhow::Context;

    let paths = if paths.is_empty() {
        vec![larp_core::Config::load()?.game_dir.context("no paths given and LARP_GAME_DIR is not set")?]
    } else {
        paths
    };
    for root in &paths {
        std::fs::metadata(root).with_context(|| format!("opening scan root {}", root.display()))?;
    }
    Ok(paths)
}

#[cfg(test)]
#[test]
fn scans_report_a_missing_root_even_when_another_exists() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let missing = file.join("missing");
    assert!(default_paths(vec![file.clone()]).is_ok());
    let err = default_paths(vec![file, missing.clone()]).unwrap_err();
    assert!(err.to_string().contains(&*missing.to_string_lossy()));
}

/// Parses the diagnostic null-slot override. Trim shell-added whitespace, as other LARP switches do.
fn view_limit_from_env(value: Option<&str>) -> Option<u32> {
    value.and_then(|value| value.trim().parse().ok())
}

#[cfg(test)]
mod view_limit_tests {
    use super::view_limit_from_env;

    #[test]
    fn view_limit_accepts_shell_whitespace() {
        assert_eq!(view_limit_from_env(Some(" 1024 ")), Some(1024));
        assert_eq!(view_limit_from_env(Some("1024 ")), Some(1024));
        assert_eq!(view_limit_from_env(Some("\t1024\n")), Some(1024));
    }

    #[test]
    fn view_limit_ignores_missing_or_invalid_values() {
        for value in [None, Some(""), Some("   "), Some("abc"), Some("4294967296")] {
            assert_eq!(view_limit_from_env(value), None, "{value:?}");
        }
    }
}
