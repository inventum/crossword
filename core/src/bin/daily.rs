//! Writes a rolling window of daily bundles. The lexicon directory is not published.

use std::collections::BTreeSet;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use xword_core::app::{PuzzleSource, SeedSource};
use xword_core::daily::{self, SCAN_CALLS};
use xword_core::lexicon::{self, production_pins};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("{err}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), String> {
    let args = Args::parse()?;
    lexicon::check_hashes(&args.lexicon, &production_pins()).map_err(|err| err.to_string())?;
    for name in ["LICENSE", "LICENSE-DATA.md"] {
        if !args.lexicon.join(name).is_file() {
            return Err(format!("missing {name}"));
        }
    }
    let lexicon = lexicon::load(&args.lexicon).map_err(|err| err.to_string())?;
    let thesaurus_json = fs::read_to_string(args.lexicon.join("thesaurus.json"))
        .map_err(|_| "missing thesaurus.json".to_string())?;
    let source = SeedSource::new(&lexicon);
    fs::create_dir_all(&args.out).map_err(|_| "could not create the output directory".to_string())?;

    let mut reserved = BTreeSet::new();
    let mut pending = Vec::new();
    let mut year = args.year;
    let mut month = args.month;
    let mut day = args.day;
    for _ in 0..args.days {
        let date = daily::format_date(year, month, day);
        let origin = daily::date_seed(year, month, day);
        let mut solved = None;
        for call in 0..SCAN_CALLS {
            let Some(seed) = daily::candidate_seed(origin, &reserved, call) else {
                break;
            };
            match source.puzzle_for_seed(seed) {
                Ok(puzzle) => {
                    solved = Some((seed, puzzle));
                    break;
                }
                Err(_) => {}
            }
        }
        let Some((seed, puzzle)) = solved else {
            return Err(format!("no puzzle for {date}"));
        };
        let bundle = daily::bundle(&date, seed, &puzzle, &thesaurus_json)
            .map_err(|_| format!("could not build {date}"))?;
        let bytes = serde_json::to_vec_pretty(&bundle).map_err(|_| format!("could not write {date}"))?;
        pending.push((date, bytes));
        reserved.insert(seed);
        (year, month, day) = daily::add_utc_days(year, month, day, 1);
    }

    for (date, bytes) in pending {
        let path = args.out.join(format!("{date}.json"));
        fs::write(&path, bytes).map_err(|_| format!("could not write {date}"))?;
    }

    for name in ["LICENSE", "LICENSE-DATA.md"] {
        fs::copy(args.lexicon.join(name), args.out.join(name))
            .map_err(|_| format!("could not copy {name}"))?;
    }
    Ok(())
}

struct Args {
    lexicon: PathBuf,
    out: PathBuf,
    days: u32,
    year: i32,
    month: u32,
    day: u32,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut lexicon = None;
        let mut out = None;
        let mut days = 14u32;
        let mut from = None;
        let mut argv = env::args().skip(1);
        while let Some(flag) = argv.next() {
            let value = argv.next().ok_or_else(|| format!("missing value for {flag}"))?;
            match flag.as_str() {
                "--lexicon" => lexicon = Some(PathBuf::from(value)),
                "--out" => out = Some(PathBuf::from(value)),
                "--days" => {
                    days = value.parse().map_err(|_| "--days is not a number".to_string())?;
                }
                "--from" => from = Some(value),
                _ => return Err(format!("unknown argument {flag}")),
            }
        }
        let lexicon = lexicon.ok_or("--lexicon is required")?;
        let out = out.ok_or("--out is required")?;
        let (year, month, day) = match from {
            Some(text) => parse_date(&text)?,
            None => utc_today()?,
        };
        if days == 0 {
            return Err("--days must be at least 1".to_string());
        }
        Ok(Self { lexicon, out, days, year, month, day })
    }
}

fn parse_date(text: &str) -> Result<(i32, u32, u32), String> {
    let mut parts = text.split('-');
    let year = parts
        .next()
        .and_then(|text| text.parse().ok())
        .ok_or("--from is not YYYY-MM-DD")?;
    let month = parts
        .next()
        .and_then(|text| text.parse().ok())
        .ok_or("--from is not YYYY-MM-DD")?;
    let day = parts
        .next()
        .and_then(|text| text.parse().ok())
        .ok_or("--from is not YYYY-MM-DD")?;
    if parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return Err("--from is not YYYY-MM-DD".to_string());
    }
    Ok((year, month, day))
}

fn utc_today() -> Result<(i32, u32, u32), String> {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|_| "the system clock is before 1970".to_string())?
        .as_secs();
    Ok(daily::utc_date(secs))
}
