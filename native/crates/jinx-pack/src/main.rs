//! `jinx-pack`: builds `render.pack`, `render.raw.pack`, and `render.more.pack`
//! from the player's own game files or collected `VICPSHD1` shader containers.
use std::cell::Cell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
use std::time::{Duration, Instant};

use jinx_native_shader::emit::validator::Validator;
use jinx_pack::{Card, Made, has_raw, hash, make, make_others, make_raw, of_game, of_game_raw};

/// Minimum wall-clock interval between rate-limited `--progress` updates.
const PROGRESS_INTERVAL: Duration = Duration::from_millis(250);
/// Emit a `--progress` update when at least this many additional shaders finish.
const PROGRESS_STEP: u64 = 100;
/// Sanity cap on collected `VICPSHD1` mod-shader files (matches `programs.rs`).
const MAX_COLLECTED_BYTES: u64 = 256 << 20;

const USAGE: &str = "\
Usage:
  jinx-pack <game_dir|created-shaders.bin> <out/render.pack> [options]
  jinx-pack <game_dir|created-shaders.bin> <out/render.raw.pack> --raw [options]
  jinx-pack --more <wanted.bin> <out/render.more.pack> [options]

Options:
  --raw                  Build the Beer Ray Reconstruction raw pack (render.raw.pack)
  --more                 Build a mod/extra shaders pack from a VICPSHD1 file (render.more.pack)
  --before <pack>        Reuse unchanged shaders from a previous pack for the same card
  --work <dir>           Directory for resumable scratch files (default: <out>.work)
  --card <kind>          Target card string (default: nvidia-32; e.g. amd-64-later, amd-64-rdna2,
                         amd-64-rdna2-going-on, other-32, nvidia-32-without-rays)
  --amd                  Shorthand for amd-64-later
  --rdna2                Shorthand for amd-64-rdna2
  --rdna2-going-on       Shorthand for amd-64-rdna2-going-on
  --other                Shorthand for other-32
  --no-rays              Disable DXR 1.1 ray queries in the target card profile
  --threads <n>          Worker thread count (default: logical CPU count)
  --check                Validate every emitted program with Windows SDK DXIL validator
  --against <pack>       Compare emitted program keys against an existing pack
  --progress             Emit machine-readable `PROGRESS <done>/<total>` lines on stderr
  -h, --help             Print this usage message and exit";

/// The containers of a collected shader file: `VICPSHD1`, then each behind its LE u32 length.
fn collected(data: &[u8], tolerate_missing_header: bool) -> Result<Vec<&[u8]>, String> {
    let Some(mut rest) = data.strip_prefix(b"VICPSHD1") else {
        if tolerate_missing_header {
            return Ok(Vec::new());
        }
        return Err("no file of collected programs (expected VICPSHD1 header)".to_owned());
    };
    let mut out = Vec::new();
    while let Some((len, behind)) = rest.split_first_chunk::<4>() {
        let Some((one, behind)) = behind.split_at_checked(u32::from_le_bytes(*len) as usize) else {
            break;
        };
        out.push(one);
        rest = behind;
    }
    Ok(out)
}

/// The programs of a pack that the renderer looks for: hash, stage, form.
fn listed(path: &str) -> Result<BTreeSet<(u64, u8, u8)>, String> {
    use std::io::Read;
    let of = |e: std::io::Error| format!("{path}: {e}");
    let mut file = std::fs::File::open(path).map_err(of)?;
    let mut head = [0; 16];
    file.read_exact(&mut head).map_err(of)?;
    let mut list = vec![0; 56 * u32::from_le_bytes(head[8..12].try_into().expect("four")) as usize];
    file.read_exact(&mut list).map_err(of)?;
    Ok(list
        .chunks_exact(56)
        .map(|e| (u64::from_le_bytes(e[..8].try_into().expect("eight")), e[8], e[9]))
        .filter(|e| matches!(e.2, 0 | 2))
        .collect())
}

/// The validator of the Windows SDK: `dxil.dll`, or the compiler, which has had it inside since.
fn validator() -> Option<PathBuf> {
    Validator::default_path().or_else(|| {
        let kits = std::fs::read_dir(r"C:\Program Files (x86)\Windows Kits\10\bin").ok()?;
        kits.flatten()
            .map(|v| v.path().join(r"x64\dxcompiler.dll"))
            .filter(|p| p.is_file())
            .max()
    })
}

fn next_arg(arguments: &mut impl Iterator<Item = String>, flag: &str) -> Result<String, String> {
    arguments.next().ok_or_else(|| format!("{flag} wants a value"))
}

fn cleanup_work(work: &Path, card: Card, owns_work_dir: bool, created_work_dir: bool) {
    if owns_work_dir {
        let _ = std::fs::remove_dir_all(work);
        return;
    }
    let _ = std::fs::remove_file(work.join(format!("programs-{card}")));
    let _ = std::fs::remove_file(work.join(format!("list-{card}")));
    if created_work_dir {
        let _ = std::fs::remove_dir(work);
    }
}

fn run() -> Result<(), String> {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();
    if raw_args.is_empty() || raw_args.iter().any(|a| a == "-h" || a == "--help") {
        println!("{USAGE}");
        return Ok(());
    }

    let mut files = Vec::new();
    let mut check = false;
    let mut against: Option<String> = None;
    let mut threads = std::thread::available_parallelism().map_or(4, |n| n.get());
    let mut raw = false;
    let mut more = false;
    let mut progress = false;
    let mut before: Option<PathBuf> = None;
    let mut work_arg: Option<PathBuf> = None;
    let mut card = Card { nvidia: true, amd: false, rdna2: false, going_on: false, lanes: 32, rays: true };

    let mut arguments = raw_args.into_iter();
    while let Some(a) = arguments.next() {
        match a.as_str() {
            "--check" => check = true,
            "--raw" => raw = true,
            "--more" => more = true,
            "--progress" => progress = true,
            "--against" => against = Some(next_arg(&mut arguments, "--against")?),
            // The pack of the version before, for the same card: what has not changed comes from it.
            "--before" => before = Some(PathBuf::from(next_arg(&mut arguments, "--before")?)),
            "--work" => work_arg = Some(PathBuf::from(next_arg(&mut arguments, "--work")?)),
            "--threads" => {
                let value = next_arg(&mut arguments, "--threads")?;
                let parsed: usize = value.parse().map_err(|_| "--threads wants a number".to_owned())?;
                if parsed == 0 {
                    return Err("--threads must be at least 1".to_owned());
                }
                threads = parsed;
            }
            "--card" => {
                let value = next_arg(&mut arguments, "--card")?;
                card = value.parse().map_err(|()| format!("unknown card kind `{value}` (expected e.g. nvidia-32, amd-64-later, amd-64-rdna2, amd-64-rdna2-going-on, other-32)"))?;
            }
            "--amd" => card = Card { nvidia: false, amd: true, rdna2: false, going_on: false, lanes: 64, ..card },
            "--rdna2" => card = Card { nvidia: false, amd: true, rdna2: true, going_on: false, lanes: 64, ..card },
            "--rdna2-going-on" => card = Card { nvidia: false, amd: true, rdna2: true, going_on: true, lanes: 64, ..card },
            "--other" => card = Card { nvidia: false, amd: false, rdna2: false, going_on: false, lanes: 32, ..card },
            "--no-rays" => card.rays = false,
            flag if flag.starts_with("--") => return Err(format!("unknown option `{flag}`\n\n{USAGE}")),
            _ => files.push(a),
        }
    }

    if raw && more {
        return Err("--raw and --more cannot be used together".to_owned());
    }

    let [from, to] = &files[..] else {
        return Err(USAGE.to_owned());
    };

    let of = |e: std::io::Error| format!("{from}: {e}");
    let from_path = Path::new(from);
    let containers = if more {
        if !from_path.is_file() {
            return Err(format!("{from}: file not found"));
        }
        let len = std::fs::metadata(from_path).map_err(of)?.len();
        if len > MAX_COLLECTED_BYTES {
            return Err(format!("{from}: file too large ({len} bytes, limit {MAX_COLLECTED_BYTES})"));
        }
        let bytes = std::fs::read(from_path).map_err(of)?;
        collected(&bytes, true)?
            .into_iter()
            .map(|c| (hash(c), c.to_vec()))
            .collect()
    } else if from_path.is_dir() {
        if raw {
            of_game_raw(from_path, threads)
        } else {
            of_game(from_path, threads)
        }
        .map_err(of)?
    } else {
        collected(&std::fs::read(from_path).map_err(of)?, false)?
            .into_iter()
            .map(|c| (hash(c), c.to_vec()))
            .filter(|c| !raw || has_raw(c.0))
            .collect()
    };

    // One each: a validator takes one program at a time.
    let validators: Vec<Mutex<Validator>> = if check {
        (0..threads)
            .map(|_| Validator::load(validator().as_deref()).map(Mutex::new))
            .collect::<Result<_, _>>()?
    } else {
        Vec::new()
    };
    let turn = AtomicUsize::new(0);
    let refused = Mutex::new(Vec::new());
    std::panic::set_hook(Box::new(|_| {}));

    let began = Instant::now();
    let out = Path::new(to);
    if let Some(parent) = out.parent().filter(|p| !p.as_os_str().is_empty()) {
        std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    }
    let owns_work_dir = work_arg.is_none();
    let work = work_arg.unwrap_or_else(|| PathBuf::from(format!("{to}.work")));
    let created_work_dir = !work.exists();
    std::fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;

    let said_decile = Cell::new(0);
    let last_progress: Cell<Option<(Instant, u64)>> = Cell::new(None);

    let looked_at = |m: &Made| {
        if check {
            let v = &validators[turn.fetch_add(1, Relaxed) % validators.len()];
            // A copy: the validator writes its own digest into what it is shown.
            if let Err(why) = v.lock().unwrap_or_else(|e| e.into_inner()).validate(&mut m.code.clone()) {
                refused.lock().unwrap_or_else(|e| e.into_inner()).push((m.hash, m.stage, why));
            }
        }
        Ok(())
    };

    let tell = |done: u64, all: u64| {
        if progress {
            let now = Instant::now();
            let should_emit = match last_progress.get() {
                None => true,
                Some((prev_at, prev_done)) => {
                    if done >= all {
                        prev_done < all
                    } else {
                        done > prev_done
                            && (now.duration_since(prev_at) >= PROGRESS_INTERVAL
                                || done.saturating_sub(prev_done) >= PROGRESS_STEP)
                    }
                }
            };
            if should_emit {
                eprintln!("PROGRESS {done}/{all}");
                last_progress.set(Some((now, done)));
            }
        } else if 10 * done / all.max(1) > said_decile.replace(10 * done / all.max(1)) {
            eprintln!("{done} of {all}, {:.0} s", began.elapsed().as_secs_f64());
        }
    };

    let went = if more {
        make_others(&containers, card, &work, out, threads, &looked_at, &tell)?
    } else if raw {
        make_raw(&containers, card, &work, out, threads, &looked_at, &tell)?
    } else {
        make(&containers, card, before.as_deref(), &work, out, threads, &looked_at, &tell)?
    };
    cleanup_work(&work, card, owns_work_dir, created_work_dir);

    println!(
        "{} containers in {:.0} s: quad {}, vertex {}, pixel {}, compute {}, mesh {} made ({} ours), {} joined, {} kept from a stopped start, {} taken from the pack before",
        containers.len(),
        began.elapsed().as_secs_f64(),
        went.made[0],
        went.made[1],
        went.made[2],
        went.made[3],
        went.made[4],
        went.ours,
        went.joined,
        went.kept,
        went.taken
    );
    let mut why: BTreeMap<&str, usize> = BTreeMap::new();
    went.missing.iter().for_each(|m| *why.entry(&m.why).or_default() += 1);
    println!("{} not made", went.missing.len());
    why.iter().for_each(|(why, n)| println!("  {n}: {why}"));

    let refused = refused.into_inner().unwrap_or_else(|e| e.into_inner());
    if check {
        println!("{} refused by the validator", refused.len());
        let mut kinds: BTreeMap<String, (usize, String)> = BTreeMap::new();
        for (hash, stage, why) in &refused {
            let first = why.lines().find(|l| l.contains("error")).or(why.lines().next()).unwrap_or_default();
            let class: String = first.chars().filter(|c| !c.is_ascii_digit()).take(150).collect();
            kinds.entry(class).or_insert_with(|| (0, format!("{hash:016x} {stage:?}: {first}"))).0 += 1;
        }
        kinds.values().for_each(|(n, one)| println!("  {n}: such as {one}"));
    }
    if let Some(ready) = against {
        let (ready, made) = (listed(&ready)?, listed(to)?);
        let lacks: Vec<_> = ready.difference(&made).collect();
        println!(
            "the ready pack has {}, ours {}; {} of the ready one's are not in ours, {} of ours not in the ready one",
            ready.len(),
            made.len(),
            lacks.len(),
            made.difference(&ready).count()
        );
        for form in [0, 2] {
            println!(
                "  form {form}: {:?}",
                (0..5).map(|s| lacks.iter().filter(|l| l.1 == s && l.2 == form).count()).collect::<Vec<_>>()
            );
        }
        lacks.iter().filter(|l| l.2 == 0).take(40).for_each(|l| println!("  {:016x} stage {}", l.0, l.1));
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}
