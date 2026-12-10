use crate::{
    matcher::Matches,
    model::{BenchmarkReport, CategoryScores, Diagnostic, ParsedResume, Severity, Verdict},
    vendor::VendorProfile,
};
use std::collections::BTreeMap;

pub fn evaluate(
    resume: ParsedResume,
    matches: Matches,
    minimum_score: u32,
    vendor: &VendorProfile,
) -> BenchmarkReport {
    let mut diagnostics = Vec::new();
    let mut add = |code, severity, category, explanation, fix_hint| {
        let severity = if vendor.gates.iter().any(|gate| gate == code) {
            Severity::Blocker
        } else {
            severity
        };
        diagnostics.push(Diagnostic {
            code,
            severity,
            category,
            explanation,
            fix_hint,
        });
    };

    let has_text = !resume.text.trim().is_empty();
    let has_contact = resume.contact.email.is_some() || resume.contact.phone.is_some();
    let has_experience = !resume.employment.is_empty();
    if !has_text {
        add(
            "empty_resume",
            Severity::Warning,
            "parseability",
            "The Resume contains no text.".to_owned(),
            "Provide a Markdown or plain-text Resume with candidate details.",
        );
    }
    if !has_contact {
        add(
            "missing_contact",
            Severity::Warning,
            "parseability",
            "No email address or phone number was extracted.".to_owned(),
            "Put a plain-text email address or phone number near the top.",
        );
    }
    if !has_experience {
        add(
            "missing_dated_experience",
            Severity::Warning,
            "parseability",
            "No dated employment entries were extracted.".to_owned(),
            "Use an Experience heading and add a date range for each role.",
        );
    }

    for skill in &matches.missing_required {
        add(
            "missing_required_skill",
            Severity::Warning,
            "skill_coverage",
            format!("Required skill {skill} is missing."),
            "Name the skill in the Resume if it reflects your experience.",
        );
    }
    for skill in &matches.missing_preferred {
        add(
            "missing_preferred_skill",
            Severity::Info,
            "skill_coverage",
            format!("Preferred skill {skill} is missing."),
            "Name the skill if you can support it with an example.",
        );
    }
    let eligible_skill_points = matches.required_total as u64 * 3 + matches.preferred_total as u64;
    let missing_skill_points =
        matches.missing_required.len() as u64 * 3 + matches.missing_preferred.len() as u64;

    let mut alignment = vec![matches.title];
    if !matches.title {
        add(
            "title_mismatch",
            Severity::Warning,
            "title_experience_alignment",
            "No extracted job title matches the target title.".to_owned(),
            "Use recognizable, accurate job titles in the Experience section.",
        );
    }
    if let Some((years, minimum)) = matches.experience_floor {
        alignment.push(years >= minimum);
        if years < minimum {
            add(
                "experience_below_floor",
                Severity::Warning,
                "title_experience_alignment",
                format!(
                    "Dated employment covers {years:.2} years. The Job Spec asks for {minimum}."
                ),
                "Check that your relevant roles include accurate start and end dates.",
            );
        }
    }
    if let Some(education) = matches.education {
        alignment.push(education);
        if !education {
            add(
                "education_mismatch",
                Severity::Warning,
                "title_experience_alignment",
                "The Education section does not mention the requested qualification.".to_owned(),
                "List the qualification in Education if you hold it.",
            );
        }
    }

    let repeated_lines = repeated_lines(&resume.text);
    if repeated_lines {
        add(
            "repeated_content",
            Severity::Warning,
            "hygiene",
            "The same substantive line appears at least three times.".to_owned(),
            "Keep one copy and use the remaining space for distinct accomplishments.",
        );
    }

    let category_scores = CategoryScores {
        parseability: if has_text {
            50 + 30 * u32::from(has_contact) + 20 * u32::from(has_experience)
        } else {
            0
        },
        skill_coverage: (100 * (eligible_skill_points - missing_skill_points))
            .checked_div(eligible_skill_points)
            .unwrap_or(100) as u32,
        title_experience_alignment: (100 * alignment.iter().filter(|matched| **matched).count()
            / alignment.len()) as u32,
        hygiene: if repeated_lines { 50 } else { 100 },
    };
    let score = (category_scores.parseability * vendor.weights.parseability
        + category_scores.skill_coverage * vendor.weights.skill_coverage
        + category_scores.title_experience_alignment * vendor.weights.title_experience_alignment
        + category_scores.hygiene * vendor.weights.hygiene
        + 50)
        / 100;
    diagnostics.sort_by_key(|diagnostic| (diagnostic.severity, diagnostic.code));
    let verdict = if score < minimum_score
        || diagnostics
            .iter()
            .any(|diagnostic| diagnostic.severity == Severity::Blocker)
    {
        Verdict::Fail
    } else {
        Verdict::Pass
    };
    BenchmarkReport {
        vendor: vendor.name.clone(),
        verdict,
        score,
        minimum_score,
        category_scores,
        parsed_resume: resume,
        diagnostics,
    }
}

fn repeated_lines(text: &str) -> bool {
    let mut counts = BTreeMap::new();
    text.lines()
        .map(str::trim)
        .filter(|line| line.split_whitespace().count() >= 3)
        .any(|line| {
            let count = counts.entry(line.to_lowercase()).or_insert(0);
            *count += 1;
            *count >= 3
        })
}
