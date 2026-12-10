use crate::{ingest, parse, report, score, taxonomy::SkillTaxonomy};
use std::{
    collections::BTreeMap,
    env,
    io::{self, IsTerminal},
};

const HELP: &str = "Usage:
  atsbench parse resume=<file> [json|human]
  atsbench score resume=<file> jd-spec=<file|-> [min=80] [json|human]
  atsbench -h|--help
  atsbench -V|--version";

pub fn run() -> Result<u8, String> {
    let mut args = env::args_os().skip(1).map(|arg| {
        arg.into_string()
            .map_err(|_| "arguments must be valid UTF-8".to_owned())
    });
    let command = args
        .next()
        .transpose()?
        .ok_or("expected a command; see --help")?;
    let args = args.collect::<Result<Vec<_>, _>>()?;
    match (command.as_str(), args.as_slice()) {
        ("-h" | "--help", []) => return report::print(HELP).map(|()| 0),
        ("-V" | "--version", []) => {
            return report::print(concat!("atsbench ", env!("CARGO_PKG_VERSION"))).map(|()| 0)
        }
        ("parse" | "score", [flag]) if matches!(flag.as_str(), "-h" | "--help") => {
            return report::print(HELP).map(|()| 0)
        }
        ("parse" | "score", _) => {}
        _ => return Err(format!("unknown command {command:?}; see --help")),
    }

    let mut params = BTreeMap::new();
    let mut human = None;
    for arg in &args {
        match arg.as_str() {
            "json" | "human" => {
                if human.replace(arg == "human").is_some() {
                    return Err("choose one output format, json or human".to_owned());
                }
            }
            _ => {
                let (key, value) = arg
                    .split_once('=')
                    .ok_or_else(|| format!("unknown flag {arg:?}"))?;
                if key != "resume" && !(command == "score" && matches!(key, "jd-spec" | "min")) {
                    return Err(format!("unknown parameter {key:?}"));
                }
                if value.is_empty() || params.insert(key, value).is_some() {
                    return Err(format!("{key}= requires exactly one nonempty value"));
                }
            }
        }
    }

    let path = params.get("resume").ok_or("missing resume=<file>")?;
    let threshold = params.get("min").map_or(Ok(80), |value| {
        value
            .parse::<u32>()
            .ok()
            .filter(|score| *score <= 100)
            .ok_or("min= must be an integer from 0 to 100")
    })?;
    let taxonomy = SkillTaxonomy::bundled();
    let resume = parse::resume(ingest::resume(path)?, &taxonomy);
    let human = human.unwrap_or_else(|| io::stdout().is_terminal());
    if command == "parse" {
        return report::parsed_resume(&resume, human).map(|()| 0);
    }

    let spec_path = params.get("jd-spec").ok_or("missing jd-spec=<file|->")?;
    let spec = ingest::job_spec(spec_path)?;
    let matches = crate::matcher::compare(&resume, &spec, &taxonomy);
    let benchmark = score::evaluate(resume, matches, threshold, &crate::vendor::workday());
    let failed = matches!(benchmark.verdict, crate::model::Verdict::Fail);
    report::benchmark(&benchmark, human)?;
    Ok(u8::from(failed))
}
