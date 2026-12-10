use crate::model::ParsedResume;
use serde::Serialize;
use std::io::{self, Write};

pub fn json(value: &impl Serialize) -> Result<(), String> {
    let output = serde_json::to_string_pretty(value).map_err(|error| error.to_string())?;
    print(&output)
}

pub fn print(value: &str) -> Result<(), String> {
    writeln!(io::stdout().lock(), "{value}")
        .map_err(|error| format!("cannot write output: {error}"))
}

pub fn parsed_resume(resume: &ParsedResume, human: bool) -> Result<(), String> {
    if !human {
        return json(resume);
    }
    let mut lines = vec![
        "Parsed Resume".to_owned(),
        "Binary layout checks: skipped".to_owned(),
    ];
    for (label, value) in [
        ("Email", &resume.contact.email),
        ("Phone", &resume.contact.phone),
        ("LinkedIn", &resume.contact.linkedin),
        ("GitHub", &resume.contact.github),
    ] {
        if let Some(value) = value {
            lines.push(format!("{label}: {value}"));
        }
    }
    lines.push(format!(
        "Sections: {}",
        resume
            .sections
            .keys()
            .copied()
            .collect::<Vec<_>>()
            .join(", ")
    ));
    lines.push(format!("Skills: {}", resume.skills.join(", ")));
    for job in &resume.employment {
        lines.push(format!(
            "{} | {} | {} to {}",
            job.title.as_deref().unwrap_or("Unknown title"),
            job.employer.as_deref().unwrap_or("Unknown employer"),
            job.start,
            job.end
        ));
    }
    print(&lines.join("\n"))
}

pub fn benchmark(report: &crate::model::BenchmarkReport, human: bool) -> Result<(), String> {
    use crate::model::{Severity, Verdict};

    if !human {
        return json(report);
    }
    let verdict = match report.verdict {
        Verdict::Pass => "PASS",
        Verdict::Fail => "FAIL",
    };
    let scores = &report.category_scores;
    let mut lines = vec![
        format!("{verdict} · {} · {}/100 (minimum {})", report.vendor, report.score, report.minimum_score),
        format!("Parseability: {} · Skill coverage: {} · Title & experience alignment: {} · Hygiene: {}",
            scores.parseability, scores.skill_coverage, scores.title_experience_alignment, scores.hygiene),
        "Binary layout checks: skipped".to_owned(),
    ];
    for diagnostic in &report.diagnostics {
        let severity = match diagnostic.severity {
            Severity::Blocker => "blocker",
            Severity::Warning => "warning",
            Severity::Info => "info",
        };
        lines.push(format!(
            "[{severity}] {}: {} {}",
            diagnostic.code, diagnostic.explanation, diagnostic.fix_hint
        ));
    }
    print(&lines.join("\n"))
}
