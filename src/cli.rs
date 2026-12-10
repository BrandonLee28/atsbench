use crate::{ingest, parse, posting, report, score, taxonomy::SkillTaxonomy, vendor};
use std::{
    collections::BTreeMap,
    env,
    io::{self, IsTerminal},
};

const HELP: &str = "Usage:
  atsbench parse resume=<file> [json|human]
  atsbench score resume=<file> (jd=<file|-> | jd-spec=<file|->) [min=80] [vendor=<name|alias|all>]
                 [base=<master-resume>] [vendor-file=<JSON file>] [taxonomy=<JSON file>] [json|human]
  atsbench jd file=<file|-> [taxonomy=<JSON file>] [json|human]
  atsbench vendors [json|human]
  atsbench -h|--help
  atsbench -V|--version

Scoring defaults to all bundled Vendor Profiles. vendor-file= replaces a
profile of the same name or adds a profile selectable by name. taxonomy=
adds or replaces skill entries. base= checks claims against a Master Resume.";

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
        ("parse" | "score" | "jd" | "vendors", [flag])
            if matches!(flag.as_str(), "-h" | "--help") =>
        {
            return report::print(HELP).map(|()| 0)
        }
        ("parse" | "score" | "jd" | "vendors", _) => {}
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
                let allowed = match command.as_str() {
                    "parse" => key == "resume",
                    "jd" => matches!(key, "file" | "taxonomy"),
                    "score" => matches!(
                        key,
                        "resume"
                            | "base"
                            | "jd"
                            | "jd-spec"
                            | "min"
                            | "vendor"
                            | "vendor-file"
                            | "taxonomy"
                    ),
                    _ => false,
                };
                if !allowed {
                    return Err(format!("unknown parameter {key:?}"));
                }
                if value.is_empty() || params.insert(key, value).is_some() {
                    return Err(format!("{key}= requires exactly one nonempty value"));
                }
            }
        }
    }

    let human = human.unwrap_or_else(|| io::stdout().is_terminal());
    if command == "vendors" {
        return report::vendors(&vendor::bundled(), human).map(|()| 0);
    }

    let job_input = if command == "score" {
        match (params.get("jd"), params.get("jd-spec")) {
            (Some(path), None) => Some((*path, true)),
            (None, Some(path)) => Some((*path, false)),
            (None, None) => return Err("missing jd-spec= or jd=; supply exactly one".to_owned()),
            (Some(_), Some(_)) => return Err("supply exactly one of jd= and jd-spec=".to_owned()),
        }
    } else {
        None
    };
    let taxonomy = SkillTaxonomy::with_override(params.get("taxonomy").copied())?;
    if command == "jd" {
        let path = params.get("file").ok_or("missing file=<file|->")?;
        return report::job_spec(&posting::read(path, &taxonomy)?, human).map(|()| 0);
    }

    let path = params.get("resume").ok_or("missing resume=<file>")?;
    let threshold = params.get("min").map_or(Ok(80), |value| {
        value
            .parse::<u32>()
            .ok()
            .filter(|score| *score <= 100)
            .ok_or("min= must be an integer from 0 to 100")
    })?;
    let resume = parse::resume(ingest::resume(path)?, &taxonomy);
    let Some((spec_path, raw)) = job_input else {
        return report::parsed_resume(&resume, human).map(|()| 0);
    };
    let profiles = vendor::select(
        params.get("vendor").copied(),
        params.get("vendor-file").copied(),
    )?;
    let spec = if raw {
        posting::read(spec_path, &taxonomy)?
    } else {
        ingest::job_spec(spec_path)?
    };
    let master = params
        .get("base")
        .map(|path| ingest::resume(path).map(|input| parse::resume(input, &taxonomy)))
        .transpose()?;
    let matches = crate::matcher::compare(&resume, &spec, &taxonomy, master.as_ref());
    let benchmark = score::evaluate(resume, spec, raw, &matches, threshold, &profiles);
    let failed = matches!(benchmark.verdict, crate::model::Verdict::Fail);
    report::benchmark(&benchmark, human)?;
    Ok(u8::from(failed))
}
