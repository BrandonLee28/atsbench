use crate::{
    model::{JobSpec, ParsedResume},
    parse::date_month,
    taxonomy::{mentions, SkillTaxonomy},
};
use std::collections::BTreeSet;

pub struct Matches {
    pub required_total: usize,
    pub preferred_total: usize,
    pub missing_required: Vec<String>,
    pub missing_preferred: Vec<String>,
    pub title: bool,
    pub experience_floor: Option<(f64, f64)>,
    pub education: Option<bool>,
}

pub fn compare(resume: &ParsedResume, spec: &JobSpec, taxonomy: &SkillTaxonomy) -> Matches {
    let required: BTreeSet<_> = spec
        .required_skills
        .iter()
        .map(|skill| taxonomy.canonical(skill))
        .collect();
    let preferred: BTreeSet<_> = spec
        .preferred_skills
        .iter()
        .map(|skill| taxonomy.canonical(skill))
        .filter(|skill| !required.contains(skill))
        .collect();
    let missing = |skills: &BTreeSet<String>| {
        skills
            .iter()
            .filter(|skill| !resume.skills.contains(skill) && !mentions(&resume.text, skill))
            .cloned()
            .collect()
    };

    let title = resume
        .employment
        .iter()
        .filter_map(|job| job.title.as_deref())
        .any(|title| mentions(title, &spec.target_title));
    let experience_floor = spec
        .min_years_experience
        .map(|minimum| (experience_years(resume), minimum));
    let education = spec.education.as_ref().map(|requirement| {
        resume
            .sections
            .get("education")
            .is_some_and(|text| mentions(text, requirement))
    });
    Matches {
        required_total: required.len(),
        preferred_total: preferred.len(),
        missing_required: missing(&required),
        missing_preferred: missing(&preferred),
        title,
        experience_floor,
        education,
    }
}

fn experience_years(resume: &ParsedResume) -> f64 {
    // Use dated evidence from the Resume as the cutoff for open-ended roles.
    let cutoff = resume
        .employment
        .iter()
        .flat_map(|job| [&job.start, &job.end])
        .filter_map(|date| date_month(date))
        .max()
        .unwrap_or(0);
    let mut ranges: Vec<_> = resume
        .employment
        .iter()
        .filter_map(|job| {
            let start = date_month(&job.start)?;
            let end = date_month(&job.end).unwrap_or(cutoff);
            Some((start, end))
        })
        .collect();
    ranges.sort_unstable();

    let mut covered = 0;
    let mut previous_end = 0;
    for (start, end) in ranges {
        covered += end.saturating_sub(start.max(previous_end));
        previous_end = previous_end.max(end);
    }
    f64::from(covered) / 12.0
}
