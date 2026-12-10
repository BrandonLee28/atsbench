use crate::model::{Contact, Employment, LayoutChecks, ParsedResume};
use crate::taxonomy::SkillTaxonomy;
use regex::Regex;
use std::collections::BTreeMap;

pub fn resume(input: crate::ingest::Resume, taxonomy: &SkillTaxonomy) -> ParsedResume {
    let text = input.text;
    let layout_checks = match &input.binary_layout {
        None => LayoutChecks::Skipped,
        Some(findings) if findings.is_empty() => LayoutChecks::Passed,
        Some(_) => LayoutChecks::Failed,
    };
    let contact = contact(&text);
    let mut sections = BTreeMap::<_, String>::new();
    let mut section = None;
    let mut unrecognized_section = String::new();
    for line in text.lines() {
        let heading = clean_heading(line)
            .trim_end_matches(':')
            .to_ascii_lowercase();
        let recognized = match heading.as_str() {
            "experience" | "work experience" | "professional experience" | "employment" => {
                Some("experience")
            }
            "education" => Some("education"),
            "skills" | "technical skills" => Some("skills"),
            "projects" => Some("projects"),
            "summary" | "professional summary" | "profile" => Some("summary"),
            _ => None,
        };
        if let Some(name) = recognized {
            section = Some(name);
            sections.entry(name).or_default();
        } else if line.trim_start().starts_with("## ") && section != Some("experience") {
            section = None;
            unrecognized_section.push_str(line);
            unrecognized_section.push('\n');
        } else if let Some(name) = section {
            let content = sections.get_mut(name).expect("active section");
            if !content.is_empty() {
                content.push('\n');
            }
            content.push_str(line);
        } else {
            unrecognized_section.push_str(line);
            unrecognized_section.push('\n');
        }
    }

    let mut jobs = sections
        .get("experience")
        .map_or_else(Vec::new, |value| employment(value));
    let mut nonstandard_experience_heading = false;
    if jobs.is_empty() {
        jobs = employment(&unrecognized_section);
        nonstandard_experience_heading = !jobs.is_empty();
    }
    let skills = taxonomy.extract(&text);
    ParsedResume {
        text,
        layout_checks,
        layout_diagnostics: input.binary_layout.unwrap_or_default(),
        page_count: input.page_count,
        embedded_images: input.embedded_images,
        contact,
        sections,
        employment: jobs,
        skills,
        nonstandard_experience_heading,
    }
}

fn find(text: &str, pattern: &str) -> Option<String> {
    Regex::new(pattern)
        .expect("contact pattern")
        .find(text)
        .map(|value| value.as_str().trim_end_matches(['.', ',', ';']).to_owned())
}

pub(crate) fn contact(text: &str) -> Contact {
    let phone_pattern = Regex::new(r"(?m)(?:^|[^0-9\w+./-])(\+?(?:[0-9]{1,3}[ .-])?(?:\([0-9]{2,4}\)|[0-9]{3})[ .-]?[0-9]{3}[ .-]?[0-9]{4})(?:$|[^0-9\w./-])")
        .expect("phone pattern");
    Contact {
        email: find(
            text,
            r"(?i)[\w.!#$%&'*+/=?^_{|}~-]+@(?:[a-z0-9-]+\.)+[a-z]{2,}",
        ),
        phone: phone_pattern
            .captures(text)
            .map(|captures| captures[1].to_owned()),
        linkedin: find(
            text,
            r"(?i)(?:https?://)?(?:www\.)?linkedin\.com/in/[a-z0-9_%.-]+",
        ),
        github: find(text, r"(?i)(?:https?://)?(?:www\.)?github\.com/[a-z0-9-]+"),
    }
}

fn clean_heading(line: &str) -> &str {
    line.trim()
        .trim_start_matches('#')
        .trim()
        .trim_matches(['*', '_'])
        .trim()
}

const MONTHS: [&str; 12] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
];

fn normalized_date(value: &str) -> Option<String> {
    let value = value.to_ascii_lowercase();
    if matches!(value.as_str(), "present" | "current" | "now") {
        return Some("present".to_owned());
    }

    if let Some((year, month)) = value.split_once('-') {
        let month = month.parse::<usize>().ok()?;
        return (1..=12)
            .contains(&month)
            .then(|| format!("{year}-{month:02}"));
    }

    if let Some((month, year)) = value.split_once(' ') {
        let month = MONTHS.iter().position(|prefix| month.starts_with(prefix))? + 1;
        return Some(format!("{}-{month:02}", year.trim()));
    }

    Some(value)
}

fn employment(text: &str) -> Vec<Employment> {
    let year = r"(?:19|20)\d{2}";
    let date = format!(
        r"(?:{year}-[0-9]{{2}}|(?:Jan(?:uary)?|Feb(?:ruary)?|Mar(?:ch)?|Apr(?:il)?|May|Jun(?:e)?|Jul(?:y)?|Aug(?:ust)?|Sep(?:t(?:ember)?)?|Oct(?:ober)?|Nov(?:ember)?|Dec(?:ember)?)\.?\s+{year}|{year})"
    );
    let ranges = Regex::new(&format!(
        r"(?i)\b({date})\s*(?:[-–—]|\bto\b)\s*({date}|present|current|now)\b"
    ))
    .expect("date range pattern");
    let mut jobs = Vec::new();
    let mut previous_lines = Vec::new();
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        if ["- ", "* ", "+ "]
            .iter()
            .any(|prefix| line.starts_with(prefix))
        {
            previous_lines.clear();
            continue;
        }
        let Some(captures) = ranges.captures(line) else {
            if line.starts_with('#') {
                previous_lines.clear();
            }
            previous_lines.push(clean_heading(line));
            continue;
        };
        let (Some(start), Some(end)) =
            (normalized_date(&captures[1]), normalized_date(&captures[2]))
        else {
            previous_lines.clear();
            continue;
        };
        let range = captures.get(0).expect("full date range");
        let label = clean_heading(
            line[..range.start()].trim_end_matches([' ', '|', ',', '(', '*', '–', '—', '-']),
        );
        let (title, employer) = job_labels(label, &previous_lines);
        if end == "present" || date_month(&end) >= date_month(&start) {
            jobs.push(Employment {
                title,
                employer,
                start,
                end,
            });
        }
        previous_lines.clear();
    }

    jobs.sort_by_key(|job| std::cmp::Reverse(date_month(&job.start)));
    jobs
}

fn job_labels(label: &str, previous: &[&str]) -> (Option<String>, Option<String>) {
    let label = if label.is_empty() {
        previous.last().copied().unwrap_or_default()
    } else {
        label
    };
    let pair = [" at ", " @ ", " | ", " – ", " — ", " - ", ", "]
        .iter()
        .find_map(|separator| label.split_once(separator));
    if let Some((title, employer)) = pair {
        return (
            Some(clean_heading(title).to_owned()),
            Some(clean_heading(employer).to_owned()),
        );
    }
    if let [.., title, employer] = previous {
        return (Some((*title).to_owned()), Some((*employer).to_owned()));
    }
    ((!label.is_empty()).then(|| label.to_owned()), None)
}

pub fn date_month(date: &str) -> Option<u32> {
    let (year, month) = date.split_once('-').unwrap_or((date, "01"));
    Some(year.parse::<u32>().ok()? * 12 + month.parse::<u32>().ok()? - 1)
}
