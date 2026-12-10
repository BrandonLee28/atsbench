use crate::model::{JobSpec, LayoutChecks, ParsedResume};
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

pub fn job_spec(spec: &JobSpec, human: bool) -> Result<(), String> {
    if !human {
        return json(spec);
    }
    print(&job_spec_lines(spec).join("\n"))
}

fn job_spec_lines(spec: &JobSpec) -> Vec<String> {
    let mut lines = vec![
        format!("Target title: {}", spec.target_title),
        format!("Required skills: {}", spec.required_skills.join(", ")),
        format!("Preferred skills: {}", spec.preferred_skills.join(", ")),
    ];
    if let Some(years) = spec.min_years_experience {
        lines.push(format!("Minimum experience: {years} years"));
    }
    if let Some(education) = &spec.education {
        lines.push(format!("Education: {education}"));
    }
    lines
}

pub fn parsed_resume(resume: &ParsedResume, human: bool) -> Result<(), String> {
    if !human {
        return json(resume);
    }
    let mut lines = vec![
        "Parsed Resume".to_owned(),
        format!("Binary layout checks: {}", resume.layout_checks.label()),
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
    if !matches!(resume.layout_checks, LayoutChecks::Skipped) {
        lines.push(format!("\nExtracted text\n{}", resume.text));
    }
    print(&lines.join("\n"))
}

pub fn benchmark(report: &crate::model::BenchmarkReport, human: bool) -> Result<(), String> {
    use crate::model::{BenchmarkReport, CategoryScores, Diagnostic, Severity};

    if !human {
        if let [vendor] = report.vendors.as_slice() {
            #[derive(Serialize)]
            struct SingleVendorReport<'a> {
                #[serde(flatten)]
                report: &'a BenchmarkReport,
                vendor: &'a str,
                score: u32,
                category_scores: &'a CategoryScores<Option<u32>>,
                diagnostics: &'a [Diagnostic],
            }
            return json(&SingleVendorReport {
                report,
                vendor: &vendor.vendor,
                score: vendor.score,
                category_scores: &vendor.category_scores,
                diagnostics: &vendor.diagnostics,
            });
        }
        return json(report);
    }

    let mut lines = vec![
        format!(
            "{} · Minimum score {}/100",
            verdict_label(report.verdict),
            report.minimum_score
        ),
        format!(
            "Binary layout checks: {}",
            report.parsed_resume.layout_checks.label()
        ),
    ];
    lines.push(String::new());
    lines.push("Job requirements used".to_owned());
    lines.extend(job_spec_lines(&report.job_spec));
    if let Some(warning) = &report.job_warning {
        lines.push(format!(
            "[warning] {} {}",
            warning.explanation, warning.fix_hint
        ));
    }
    for vendor in &report.vendors {
        lines.push(String::new());
        lines.push(format!(
            "{} · {} · {}/100",
            verdict_label(vendor.verdict),
            vendor.vendor,
            vendor.score
        ));
        lines.push(format!(
            "  Parseability: {}",
            vendor.category_scores.parseability
        ));
        lines.push(format!(
            "  Skill coverage: {}",
            vendor.category_scores.skill_coverage.map_or_else(
                || "Not assessed".to_owned(),
                |coverage| coverage.to_string(),
            )
        ));
        lines.push(format!(
            "  Title & experience alignment: {}",
            vendor.category_scores.title_experience_alignment
        ));
        lines.push(format!("  Hygiene: {}", vendor.category_scores.hygiene));
        for diagnostic in &vendor.diagnostics {
            let severity = match diagnostic.severity {
                Severity::Blocker => "blocker",
                Severity::Warning => "warning",
                Severity::Info => "info",
            };
            lines.push(format!(
                "  [{severity}] {}: {} {}",
                diagnostic.code, diagnostic.explanation, diagnostic.fix_hint
            ));
        }
    }
    print(&lines.join("\n"))
}

fn verdict_label(verdict: crate::model::Verdict) -> &'static str {
    match verdict {
        crate::model::Verdict::Pass => "PASS",
        crate::model::Verdict::Fail => "FAIL",
    }
}

fn category_values(scores: &crate::model::CategoryScores) -> String {
    format!(
        "Parseability: {} · Skill coverage: {} · Title & experience alignment: {} · Hygiene: {}",
        scores.parseability,
        scores.skill_coverage,
        scores.title_experience_alignment,
        scores.hygiene
    )
}

pub fn vendors(profiles: &[crate::vendor::VendorProfile], human: bool) -> Result<(), String> {
    use crate::vendor::DESCRIPTION;

    if !human {
        #[derive(Serialize)]
        struct VendorList<'a> {
            description: &'static str,
            vendors: &'a [crate::vendor::VendorProfile],
        }
        return json(&VendorList {
            description: DESCRIPTION,
            vendors: profiles,
        });
    }

    let mut lines = vec![DESCRIPTION.to_owned()];
    for profile in profiles {
        let aliases = if profile.aliases.is_empty() {
            "none".to_owned()
        } else {
            profile.aliases.join(", ")
        };
        let gates = if profile.gates.is_empty() {
            "none".to_owned()
        } else {
            profile.gates.join(", ")
        };
        lines.push(format!("{} (aliases: {aliases})", profile.name));
        lines.push(format!("  Weights · {}", category_values(&profile.weights)));
        lines.push(format!("  Hard-fail gates: {gates}"));
        lines.push(format!(
            "  Layout penalty: {} points",
            profile.layout_penalty
        ));
    }
    print(&lines.join("\n"))
}
