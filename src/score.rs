use crate::{
    matcher::Matches,
    model::{
        BenchmarkReport, CategoryScores, Diagnostic, JobSpec, ParsedResume, Severity, VendorResult,
        Verdict,
    },
    vendor::VendorProfile,
};
use regex::Regex;
use std::{collections::BTreeMap, sync::LazyLock};

pub const GATE_CODES: &[&str] = &[
    "empty_resume",
    "missing_contact",
    "missing_dated_experience",
    "text_layout_trap",
    "empty_text_layer",
    "pdf_multi_column",
    "pdf_fragmented_layout",
    "pdf_broken_unicode",
    "header_footer_contact",
    "pdf_excessive_pages",
    "docx_layout_table",
    "docx_text_box",
    "nonstandard_experience_heading",
    "missing_required_skill",
    "missing_preferred_skill",
    "alias_only_keyword_match",
    "title_mismatch",
    "experience_below_floor",
    "education_mismatch",
    "missing_quantified_impact",
    "repeated_content",
    "keyword_stuffing",
];

pub fn evaluate(
    resume: ParsedResume,
    job_spec: JobSpec,
    raw_posting: bool,
    matches: &Matches,
    minimum_score: u32,
    profiles: &[VendorProfile],
) -> BenchmarkReport {
    let layout = TEXT_TABLE.is_match(&resume.text);
    let repeated = repeated_lines(&resume.text);
    let impact = ["experience", "projects"].iter().any(|name| {
        resume.sections.get(name).is_some_and(|section| {
            section.lines().any(|line| {
                ["- ", "* ", "+ "]
                    .iter()
                    .any(|prefix| line.trim_start().starts_with(prefix))
                    && IMPACT.is_match(line)
            })
        })
    });
    let vendors: Vec<_> = profiles
        .iter()
        .map(|profile| {
            evaluate_vendor(
                &resume,
                matches,
                minimum_score,
                profile,
                layout,
                repeated,
                impact,
            )
        })
        .collect();
    let verdict = if vendors.iter().all(|result| result.verdict == Verdict::Pass) {
        Verdict::Pass
    } else {
        Verdict::Fail
    };
    let job_warning = (raw_posting && matches.required_total == 0 && matches.preferred_total == 0)
        .then(|| Diagnostic {
            code: "no_skills_extracted",
            severity: Severity::Warning,
            category: "skill_coverage",
            explanation: "No skills extracted from the posting.".to_owned(),
            fix_hint: "Check the extracted job requirements or provide a structured Job Spec.",
        });
    BenchmarkReport {
        job_spec,
        job_warning,
        verdict,
        minimum_score,
        parsed_resume: resume,
        vendors,
    }
}

static TEXT_TABLE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?m)^ *\|? *:?-{3,}:? *(?:\| *:?-{3,}:? *)+\|? *$|^[^\t\n]+\t[^\t\n]+\t[^\t\n]+")
        .expect("text table pattern")
});

static IMPACT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\d[\d,.]*\s*%|\$\d|\b\d[\d,.]*\s*(?:x\b|users?\b|requests?\b|hours?\b|minutes?\b|seconds?\b|ms\b|customers?\b|services?\b|teams?\b)")
        .expect("quantified impact pattern")
});

fn evaluate_vendor(
    resume: &ParsedResume,
    matches: &Matches,
    minimum_score: u32,
    vendor: &VendorProfile,
    layout_trap: bool,
    repeated_lines: bool,
    quantified_impact: bool,
) -> VendorResult {
    let mut diagnostics = matches.truthfulness.clone();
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

    for diagnostic in &resume.layout_diagnostics {
        add(
            diagnostic.code,
            diagnostic.severity,
            diagnostic.category,
            diagnostic.explanation.clone(),
            diagnostic.fix_hint,
        );
    }
    let binary_penalties = resume
        .layout_diagnostics
        .iter()
        .filter(|diagnostic| diagnostic.code != "pdf_excessive_pages")
        .count() as u32;
    let has_text = !resume.text.trim().is_empty();
    let has_contact = resume.contact.email.is_some() || resume.contact.phone.is_some();
    let has_experience = !resume.employment.is_empty();
    if !has_text {
        add(
            "empty_resume",
            Severity::Warning,
            "parseability",
            "The Resume contains no text.".to_owned(),
            "Provide a Resume with selectable text and candidate details.",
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

    if layout_trap {
        add(
            "text_layout_trap",
            Severity::Warning,
            "parseability",
            "Tabular text can put related fields out of reading order.".to_owned(),
            "Use linear text for dates, employers, titles, and skills.",
        );
    }
    if resume.nonstandard_experience_heading {
        add(
            "nonstandard_experience_heading",
            Severity::Warning,
            "parseability",
            "Dated roles appear outside a recognized Experience section.".to_owned(),
            "Place dated roles under a standard heading such as Work Experience.",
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

    let alias_only_skill_points =
        matches.alias_only_required as u64 * 3 + matches.alias_only_preferred as u64;
    if vendor.exact_keyword_weight > 0 && alias_only_skill_points > 0 {
        add(
            "alias_only_keyword_match",
            Severity::Info,
            "skill_coverage",
            "Some Job Spec skills match only through a taxonomy alias.".to_owned(),
            "Use the Job Spec wording or canonical skill name where it accurately describes your work.",
        );
    }

    let title = if vendor.exact_title {
        matches.exact_title
    } else {
        matches.title
    };
    let mut alignment_points = vendor.title_weight * u32::from(title);
    let mut possible_alignment_points = vendor.title_weight;
    if !title {
        add(
            "title_mismatch",
            Severity::Warning,
            "title_experience_alignment",
            "No extracted job title matches the target title.".to_owned(),
            "Use recognizable, accurate job titles in the Experience section.",
        );
    }
    if let Some((years, minimum)) = matches.experience_floor {
        possible_alignment_points += 1;
        alignment_points += u32::from(years >= minimum);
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
        possible_alignment_points += 1;
        alignment_points += u32::from(education);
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

    if vendor.impact_weight > 0 {
        possible_alignment_points += vendor.impact_weight;
        alignment_points += vendor.impact_weight * u32::from(quantified_impact);
        if !quantified_impact {
            add(
                "missing_quantified_impact",
                Severity::Info,
                "title_experience_alignment",
                "No quantified accomplishment was found in Experience or Projects bullets."
                    .to_owned(),
                "Include a measurable change or scale where you have supporting evidence.",
            );
        }
    }

    if !matches.stuffed_skills.is_empty() {
        add(
            "keyword_stuffing",
            Severity::Warning,
            "hygiene",
            format!("Unusually concentrated skill repetition: {}.", matches.stuffed_skills.join(", ")),
            "List each skill once and mention it again only where it supports a specific accomplishment.",
        );
    }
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
            (50_u32 + 30 * u32::from(has_contact) + 20 * u32::from(has_experience)).saturating_sub(
                vendor.layout_penalty
                    * (u32::from(layout_trap)
                        + u32::from(resume.nonstandard_experience_heading)
                        + binary_penalties),
            )
        } else {
            0
        },
        skill_coverage: (100 * (eligible_skill_points - missing_skill_points)
            - u64::from(vendor.exact_keyword_weight) * alias_only_skill_points)
            .checked_div(eligible_skill_points)
            .map(|coverage| coverage as u32),
        title_experience_alignment: 100 * alignment_points / possible_alignment_points,
        hygiene: 100
            - 50 * u32::from(repeated_lines)
            - 50 * u32::from(!matches.stuffed_skills.is_empty()),
    };
    let mut weighted_points = category_scores.parseability * vendor.weights.parseability
        + category_scores.title_experience_alignment * vendor.weights.title_experience_alignment
        + category_scores.hygiene * vendor.weights.hygiene;
    let mut assessed_weight = 100 - vendor.weights.skill_coverage;
    if let Some(coverage) = category_scores.skill_coverage {
        weighted_points += coverage * vendor.weights.skill_coverage;
        assessed_weight += vendor.weights.skill_coverage;
    }
    let score = (weighted_points + assessed_weight / 2)
        .checked_div(assessed_weight)
        .unwrap_or(0);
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
    VendorResult {
        vendor: vendor.name.clone(),
        verdict,
        score,
        category_scores,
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
