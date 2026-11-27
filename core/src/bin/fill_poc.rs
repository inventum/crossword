use std::env;
use std::fs;
use std::process::ExitCode;
use std::time::Duration;

use xword_core::template::render_text;
use xword_core::{
    fill, generate_template, Dir, FillParams, FillResult, GenError, GenParams, Status, Template,
    WordList,
};

const USAGE: &str = "usage: fill_poc (--template <path> | --generate ROWSxCOLS [--attempts N]) \
--words <path> [--seed N] [--time SECS] [--node-budget N]\n\
  --time applies to each phase separately (generation, then fill)";

enum Source {
    /// A template file. It may hold several grids; the first valid one is filled.
    File(String),
    Generate { rows: usize, cols: usize },
}

struct Args {
    source: Source,
    words: String,
    seed: u64,
    time: Duration,
    node_budget: u64,
    attempts: Option<u64>,
}

fn parse_args() -> Result<Args, String> {
    let mut template = None;
    let mut generate_size = None;
    let mut words = None;
    let mut seed = 1;
    let mut time = Duration::from_secs(10);
    let mut node_budget = 20_000;
    let mut attempts = None;
    let mut argv = env::args().skip(1);
    while let Some(flag) = argv.next() {
        let value = argv.next().ok_or_else(|| format!("{flag} needs a value"))?;
        let bad = |what: &str| format!("bad value for {flag}: {value} ({what})");
        match flag.as_str() {
            "--template" => template = Some(value.clone()),
            "--generate" => {
                let size = value.split_once('x').and_then(|(r, c)| {
                    Some((r.parse::<usize>().ok()?, c.parse::<usize>().ok()?))
                });
                generate_size = Some(size.ok_or_else(|| bad("expected ROWSxCOLS"))?);
            }
            "--words" => words = Some(value.clone()),
            "--seed" => seed = value.parse().map_err(|_| bad("expected u64"))?,
            "--time" => {
                let secs: f64 = value.parse().map_err(|_| bad("expected seconds"))?;
                time = Duration::try_from_secs_f64(secs).map_err(|_| bad("expected seconds >= 0"))?;
            }
            "--node-budget" => node_budget = value.parse().map_err(|_| bad("expected u64"))?,
            "--attempts" => attempts = Some(value.parse().map_err(|_| bad("expected u64"))?),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let source = match (template, generate_size) {
        (Some(path), None) => Source::File(path),
        (None, Some((rows, cols))) => Source::Generate { rows, cols },
        (None, None) => return Err("missing --template or --generate".to_string()),
        (Some(_), Some(_)) => return Err("--template and --generate cannot be used together".to_string()),
    };
    if attempts.is_some() && matches!(source, Source::File(_)) {
        return Err("--attempts needs --generate".to_string());
    }
    Ok(Args {
        source,
        words: words.ok_or("missing --words")?,
        seed,
        time,
        node_budget,
        attempts,
    })
}

fn dir_name(dir: Dir) -> &'static str {
    match dir {
        Dir::Across => "across",
        Dir::Down => "down",
    }
}

fn print_result(result: &FillResult, seed: u64) {
    for row in &result.grid {
        let line: String = row.iter().map(|cell| cell.unwrap_or('#')).collect();
        println!("{line}");
    }
    println!();
    println!("entries ({}):", result.entries.len());
    for e in &result.entries {
        println!("  {:<6} r{} c{}  {:<15} {}", dir_name(e.dir), e.row + 1, e.col + 1, e.answer, e.score);
    }
    let mean = if result.entries.is_empty() {
        "n/a".to_string()
    } else {
        let total: u64 = result.entries.iter().map(|e| u64::from(e.score)).sum();
        format!("{:.2}", total as f64 / result.entries.len() as f64)
    };
    println!();
    println!("status: {:?}", result.status);
    println!("seed: {seed}");
    println!("attempts: {}", result.attempts);
    println!("nodes: {}", result.nodes);
    println!("elapsed: {:.3} s", result.elapsed.as_secs_f64());
    println!("mean word score: {mean}");
}

// Parses every grid in a template file, reports each one, and returns the first valid grid.
fn load_template(path: &str) -> Result<Template, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{path}: {e}"))?;
    let results = Template::parse_all(&text);
    let count = results.len();
    let mut first = None;
    for (k, result) in results.into_iter().enumerate() {
        match result {
            Ok(t) => {
                println!("grid {}: ok ({}x{})", k + 1, t.rows, t.cols);
                if first.is_none() {
                    first = Some((k + 1, t));
                }
            }
            Err(e) => println!("grid {}: error: {e}", k + 1),
        }
    }
    match first {
        Some((k, t)) => {
            println!("using grid {k} of {count}");
            Ok(t)
        }
        None => {
            println!("status: NoTemplate");
            Err(format!("template error: no valid grid in {path}"))
        }
    }
}

// Generates a template, prints it, and returns it.
fn generate(args: &Args, rows: usize, cols: usize) -> Result<Template, String> {
    let mut params = GenParams::for_size(rows, cols);
    params.time_budget = args.time;
    if let Some(attempts) = args.attempts {
        params.max_attempts = attempts;
    }
    println!(
        "generate: {rows}x{cols}, black {}..={}, max 3-letter {}, max attempts {}, time {:.3} s, seed {}",
        params.black_min,
        params.black_max,
        params.max_three_letter,
        params.max_attempts,
        params.time_budget.as_secs_f64(),
        args.seed
    );
    match generate_template(rows, cols, &params, args.seed) {
        Ok(g) => {
            println!(
                "generated after {} attempts in {:.3} s",
                g.attempts,
                g.elapsed.as_secs_f64()
            );
            println!("backtracks: {}", g.backtracks);
            println!();
            print!("{}", render_text(g.template.rows, g.template.cols, &g.template.white));
            println!();
            Ok(g.template)
        }
        Err(e) => {
            if let GenError::Exhausted { attempts, backtracks, elapsed, .. } = &e {
                println!(
                    "generate: no template after {attempts} attempts and {backtracks} backtracks in {:.3} s",
                    elapsed.as_secs_f64()
                );
            }
            Err(format!("generate error: {e}"))
        }
    }
}

fn run() -> Result<bool, String> {
    let args = parse_args().map_err(|e| format!("{e}\n{USAGE}"))?;
    let words_text = fs::read_to_string(&args.words).map_err(|e| format!("{}: {e}", args.words))?;
    let wordlist = WordList::parse(&words_text);
    println!("words: kept {}, dropped {}", wordlist.words().len(), wordlist.dropped());

    let template = match &args.source {
        Source::File(path) => load_template(path)?,
        Source::Generate { rows, cols } => generate(&args, *rows, *cols)?,
    };
    let params = FillParams {
        seed: args.seed,
        time_budget: args.time,
        node_budget_per_attempt: args.node_budget,
    };
    let result = fill(&template, &wordlist, &params);
    print_result(&result, args.seed);
    Ok(result.status == Status::Solved)
}

fn main() -> ExitCode {
    match run() {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(1),
        Err(message) => {
            eprintln!("{message}");
            ExitCode::from(1)
        }
    }
}
