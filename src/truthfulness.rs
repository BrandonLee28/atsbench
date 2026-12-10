use crate::model::{Diagnostic, ParsedResume, Severity};

pub fn compare(tailored: &ParsedResume, master: &ParsedResume) -> Vec<Diagnostic> {
    let mut diagnostics = Vec::new();
    for skill in &tailored.skills {
        if !master.skills.contains(skill) {
            diagnostics.push(finding(
                "unverified_skill",
                Severity::Blocker,
                format!("Skill {skill:?} does not appear in the Master Resume."),
                "Remove the skill or verify it in the Master Resume.",
            ));
        }
    }

    for job in &tailored.employment {
        let employer = job.employer.as_deref().map(normalize_label);
        let same_employer = master.employment.iter().filter(|candidate| {
            employer.is_none() || employer == candidate.employer.as_deref().map(normalize_label)
        });
        if let Some(name) = &job.employer {
            if same_employer.clone().next().is_none() {
                diagnostics.push(finding(
                    "unverified_employer",
                    Severity::Blocker,
                    format!("Employer {name:?} does not appear in the Master Resume."),
                    "Use the verified employer name from the Master Resume.",
                ));
                continue;
            }
        }

        let mut same_range = same_employer
            .filter(|candidate| candidate.start == job.start && candidate.end == job.end)
            .peekable();
        let label = job
            .employer
            .as_deref()
            .or(job.title.as_deref())
            .unwrap_or("Unlabeled employment");
        if same_range.peek().is_none() {
            diagnostics.push(finding(
                "altered_employment_dates",
                Severity::Blocker,
                format!(
                    "{label:?} has no verified employment with dates {} to {} in the Master Resume.",
                    job.start, job.end
                ),
                "Restore the employment dates from the corresponding Master Resume role.",
            ));
            continue;
        }

        if let Some(title) = &job.title {
            let normalized = normalize_label(title);
            let verified_titles: Vec<_> = same_range
                .filter_map(|candidate| candidate.title.as_deref())
                .collect();
            if !verified_titles.is_empty()
                && !verified_titles
                    .iter()
                    .any(|title| normalize_label(title) == normalized)
            {
                diagnostics.push(finding(
                    "rephrased_job_title",
                    Severity::Warning,
                    format!(
                        "Title {title:?} for {label:?} differs from the verified title(s): {}.",
                        verified_titles.join(", ")
                    ),
                    "Confirm the revised title accurately reflects the verified role.",
                ));
            }
        }
    }
    diagnostics
}

fn normalize_label(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn finding(
    code: &'static str,
    severity: Severity,
    explanation: String,
    fix_hint: &'static str,
) -> Diagnostic {
    Diagnostic {
        code,
        severity,
        category: "truthfulness",
        explanation,
        fix_hint,
    }
}
