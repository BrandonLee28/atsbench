use crate::{
    model::{Diagnostic, JobSpec, ParsedResume},
    parse::date_month,
    taxonomy::{mentions, occurrences, SkillTaxonomy},
};
use std::collections::BTreeSet;

pub struct Matches {
    pub required_total: usize,
    pub preferred_total: usize,
    pub missing_required: Vec<String>,
    pub missing_preferred: Vec<String>,
    pub title: bool,
    pub exact_title: bool,
    pub alias_only_required: usize,
    pub alias_only_preferred: usize,
    pub stuffed_skills: Vec<String>,
    pub experience_floor: Option<(f64, f64)>,
    pub education: Option<bool>,
    pub truthfulness: Vec<Diagnostic>,
}

pub fn compare(
    resume: &ParsedResume,
    spec: &JobSpec,
    taxonomy: &SkillTaxonomy,
    master: Option<&ParsedResume>,
) -> Matches {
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
    let coverage = |skills: &BTreeSet<String>, requested: &[String]| {
        let mut missing = Vec::new();
        let mut alias_only = 0;
        for skill in skills {
            let exact = mentions(&resume.text, skill)
                || requested
                    .iter()
                    .any(|term| taxonomy.canonical(term) == *skill && mentions(&resume.text, term));
            if !exact {
                if resume.skills.contains(skill) {
                    alias_only += 1;
                } else {
                    missing.push(skill.clone());
                }
            }
        }
        (missing, alias_only)
    };
    let (missing_required, alias_only_required) = coverage(&required, &spec.required_skills);
    let (missing_preferred, alias_only_preferred) = coverage(&preferred, &spec.preferred_skills);

    let titles = resume
        .employment
        .iter()
        .filter_map(|job| job.title.as_deref());
    let title = titles
        .clone()
        .any(|title| mentions(title, &spec.target_title));
    let exact_title = titles
        .map(str::to_lowercase)
        .any(|title| title == spec.target_title.to_lowercase());
    let skills: BTreeSet<_> = required
        .iter()
        .chain(&preferred)
        .chain(&resume.skills)
        .collect();
    let stuffed_skills = stuffed_skills(&resume.text, skills, taxonomy);
    let experience_floor = spec
        .min_years_experience
        .map(|minimum| (experience_years(resume), minimum));
    let education = spec.education.as_ref().map(|requirement| {
        resume
            .sections
            .get("education")
            .is_some_and(|text| crate::posting::education_matches(text, requirement))
    });
    Matches {
        required_total: required.len(),
        preferred_total: preferred.len(),
        missing_required,
        missing_preferred,
        title,
        exact_title,
        alias_only_required,
        alias_only_preferred,
        stuffed_skills,
        experience_floor,
        education,
        truthfulness: master.map_or_else(Vec::new, |master| {
            crate::truthfulness::compare(resume, master)
        }),
    }
}

fn stuffed_skills(text: &str, skills: BTreeSet<&String>, taxonomy: &SkillTaxonomy) -> Vec<String> {
    let text = text.to_lowercase();
    let total_words = text.split_whitespace().count();
    skills
        .into_iter()
        .filter(|skill| {
            let terms: Vec<_> = taxonomy.terms(skill).map(str::to_lowercase).collect();
            let mut total = 0;
            for line in text.lines() {
                let starts: BTreeSet<_> = terms
                    .iter()
                    .flat_map(|term| occurrences(line, term))
                    .collect();
                let count = starts.len();
                if count >= 4 && count >= line.split_whitespace().count().div_ceil(4) {
                    return true;
                }
                total += count;
            }
            total >= 8 && total >= total_words.div_ceil(20)
        })
        .cloned()
        .collect()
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
