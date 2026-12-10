use crate::{
    ingest,
    model::JobSpec,
    taxonomy::{mentions, SkillTaxonomy},
};
use regex::Regex;
use std::{collections::BTreeSet, sync::LazyLock};

pub fn read(path: &str, taxonomy: &SkillTaxonomy) -> Result<JobSpec, String> {
    let text = ingest::read_job_input(path, "Job Posting")?;
    let title_label = Regex::new(r"(?i)^(?:job title|position|role|title)\s*:\s*").unwrap();
    let preferred =
        Regex::new(r"(?i)\b(?:preferred|nice[- ]to[- ]have|bonus|optional|desirable|a plus)\b")
            .unwrap();
    let required = Regex::new(
        r"(?i)\b(?:required|requirements|minimum|must[- ]have|essential|basic qualifications)\b",
    )
    .unwrap();
    let years = Regex::new(
        r"(?i)\b(\d+(?:\.\d+)?)\s*(?:[-–—]\s*\d+(?:\.\d+)?)?\s*(?:\+|or more)?\s*years?\b",
    )
    .unwrap();
    let experience =
        Regex::new(r"(?i)\b(?:experience|working|building|developing|using)\b").unwrap();

    let lines = text.lines().map(clean_line).filter(|line| !line.is_empty());
    let target_title = lines
        .clone()
        .find_map(|line| {
            title_label
                .find(line)
                .map(|label| line[label.end()..].trim())
        })
        .filter(|title| !title.is_empty())
        .or_else(|| {
            lines.clone().find(|line| {
                !matches!(
                    line.to_ascii_lowercase().as_str(),
                    "job posting" | "job description" | "careers" | "about the job"
                )
            })
        })
        .filter(|title| required.find(title).is_none_or(|cue| cue.start() > 0))
        .ok_or("Job Posting must contain a job title")?;

    let mut required_skills = BTreeSet::new();
    let mut preferred_skills = BTreeSet::new();
    let mut min_years_experience: Option<f64> = None;
    let mut education = None;
    let mut section = Section::Required;

    for line in lines.filter(|line| *line != target_title && !title_label.is_match(line)) {
        // A recognized heading scopes subsequent bullets. Cues in a bullet
        // apply only to that clause. Keep periods in aliases such as Node.js.
        let (heading, body) = line.split_once(':').unwrap_or((line, ""));
        let lower = heading.to_ascii_lowercase();
        let lower = lower.trim();
        let classified = if matches!(
            lower,
            "qualifications"
                | "skills"
                | "what you bring"
                | "what you'll need"
                | "about you"
                | "education"
                | "experience"
        ) || required.find(lower).is_some_and(|cue| cue.start() == 0)
        {
            Some(Section::Required)
        } else if preferred.find(lower).is_some_and(|cue| cue.start() == 0) {
            Some(Section::Preferred)
        } else if matches!(
            lower,
            "responsibilities"
                | "about us"
                | "about the role"
                | "benefits"
                | "perks"
                | "compensation"
                | "what you'll do"
                | "equal opportunity"
        ) {
            Some(Section::Other)
        } else {
            None
        };

        let content = if let Some(heading_section) = classified.filter(|_| {
            line.contains(':')
                || (heading.split_whitespace().count() <= 4
                    && !heading.ends_with(['.', '!', '?'])
                    && taxonomy.extract(heading).is_empty()
                    && !years.is_match(heading))
        }) {
            section = heading_section;
            body
        } else {
            line
        };

        for clause in content.split([';', '!', '?']).flat_map(sentences) {
            let kind = if preferred.is_match(clause) {
                Section::Preferred
            } else if required.is_match(clause) {
                Section::Required
            } else {
                section
            };
            match kind {
                Section::Required => {
                    required_skills.extend(taxonomy.extract(clause));
                    if experience.is_match(clause) || required.is_match(clause) {
                        for captures in years.captures_iter(clause) {
                            if let Some(value) = captures[1]
                                .parse::<f64>()
                                .ok()
                                .filter(|value| value.is_finite())
                            {
                                min_years_experience = Some(
                                    min_years_experience.map_or(value, |floor| floor.max(value)),
                                );
                            }
                        }
                    }
                    if education.is_none() {
                        education = DEGREE.captures(clause).map(|captures| {
                            let matched = captures.get(0).unwrap();
                            let end = captures
                                .name("field")
                                .map_or(matched.end(), |field| field.end());
                            clause[matched.start()..end]
                                .trim_end_matches('.')
                                .to_owned()
                        });
                    }
                }
                Section::Preferred => preferred_skills.extend(taxonomy.extract(clause)),
                Section::Other => {}
            }
        }
    }

    Ok(JobSpec {
        target_title: target_title.to_owned(),
        preferred_skills: preferred_skills
            .difference(&required_skills)
            .cloned()
            .collect(),
        required_skills: required_skills.into_iter().collect(),
        min_years_experience,
        education,
    })
}

// Match sentence breaks after words while preserving abbreviations such as B.S.
static SENTENCE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\b[\p{L}]{2,}(\.)\s+").unwrap());

fn sentences(text: &str) -> impl Iterator<Item = &str> {
    let mut boundaries = SENTENCE.find_iter(text);
    let mut remaining = Some(text);
    std::iter::from_fn(move || {
        let current = remaining.take()?;
        if let Some(boundary) = boundaries.next() {
            let start = text.len() - current.len();
            let (sentence, rest) = current.split_at(boundary.end() - start);
            remaining = Some(rest);
            Some(sentence)
        } else {
            Some(current)
        }
    })
}

static DEGREE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?ix)\b(?:
        (?P<associate> associate(?:['’]s|s|\s+degree) )
        | (?P<bachelor> bachelor(?:['’]s|s|\s+degree)|b\.?[as](?:c)?\b )
        | (?P<master> master(?:['’]s|s|\s+degree)|m\.?[as](?:c)?\b|mba\b )
        | (?P<doctorate> doctorate|ph\.?d\b )
        | (?P<diploma> high\s+school\s+diploma )
        | (?P<degree> (?:college\s+|university\s+)?degree )
    )\b (?:\s+degree)? \.?
    (?:\s+in\s+(?P<field>[\p{L}][\p{L}\x20/&-]*?)(?:\s+or\b|\s+required\b|[.,;!?]|$))?",
    )
    .unwrap()
});

pub fn education_matches(text: &str, requirement: &str) -> bool {
    if mentions(text, requirement) {
        return true;
    }
    let Some(expected) = DEGREE
        .captures(requirement)
        .filter(|captures| captures[0] == *requirement)
    else {
        return false;
    };
    let degree = |captures: &regex::Captures<'_>| {
        [
            "associate",
            "bachelor",
            "master",
            "doctorate",
            "diploma",
            "degree",
        ]
        .into_iter()
        .find(|name| captures.name(name).is_some())
    };
    text.lines().any(|line| {
        DEGREE.captures_iter(line).any(|actual| {
            (degree(&expected) == degree(&actual)
                || (degree(&expected) == Some("degree") && degree(&actual) != Some("diploma")))
                && expected
                    .name("field")
                    .is_none_or(|field| mentions(line, field.as_str()))
        })
    })
}

#[derive(Clone, Copy)]
enum Section {
    Required,
    Preferred,
    Other,
}

fn clean_line(line: &str) -> &str {
    line.trim()
        .trim_start_matches('\u{feff}')
        .trim_start_matches(['#', '-', '*', '+', '•', ' '])
        .trim_matches(['*', '_', ' '])
}
