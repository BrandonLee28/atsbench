use crate::ingest;
use std::collections::BTreeMap;

pub struct SkillTaxonomy(BTreeMap<String, Vec<String>>);

impl SkillTaxonomy {
    pub fn bundled() -> Self {
        Self(
            serde_json::from_str(include_str!("../data/skills.json"))
                .expect("bundled Skill Taxonomy"),
        )
    }

    pub fn with_override(path: Option<&str>) -> Result<Self, String> {
        let mut taxonomy = Self::bundled();
        if let Some(path) = path {
            let text = ingest::read_text(path, "Skill Taxonomy")?;
            let entries: BTreeMap<String, Vec<String>> = serde_json::from_str(&text)
                .map_err(|error| format!("invalid Skill Taxonomy {path:?}: {error}"))?;
            for (name, aliases) in entries {
                if name.trim().is_empty() || aliases.iter().any(|alias| alias.trim().is_empty()) {
                    return Err(format!(
                        "invalid Skill Taxonomy {path:?}: names and aliases must contain text"
                    ));
                }
                let name = name.trim().to_owned();
                let normalized_name = name.to_lowercase();
                taxonomy
                    .0
                    .retain(|name, _| name.to_lowercase() != normalized_name);
                let aliases = aliases
                    .into_iter()
                    .map(|alias| alias.trim().to_owned())
                    .collect();
                taxonomy.0.insert(name, aliases);
            }
        }
        Ok(taxonomy)
    }

    pub fn canonical(&self, skill: &str) -> String {
        let skill = skill.to_lowercase();
        self.0
            .keys()
            .find(|name| name.to_lowercase() == skill)
            .or_else(|| {
                self.0.iter().find_map(|(name, aliases)| {
                    aliases
                        .iter()
                        .any(|alias| alias.to_lowercase() == skill)
                        .then_some(name)
                })
            })
            .cloned()
            .unwrap_or(skill)
    }

    pub fn terms<'a>(&'a self, skill: &'a str) -> impl Iterator<Item = &'a str> {
        std::iter::once(skill).chain(self.0.get(skill).into_iter().flatten().map(String::as_str))
    }

    pub fn extract(&self, text: &str) -> Vec<String> {
        let lower = text.to_lowercase();
        self.0
            .iter()
            .filter(|(name, aliases)| {
                std::iter::once(name.as_str())
                    .chain(aliases.iter().map(String::as_str))
                    .any(|term| {
                        // In prose, lowercase "go" is usually a verb.
                        if matches!(term, "Go" | "C") {
                            return occurrences(text, term).next().is_some();
                        }
                        occurrences(&lower, &term.to_lowercase()).next().is_some()
                    })
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}

pub fn mentions(text: &str, term: &str) -> bool {
    occurrences(&text.to_lowercase(), &term.to_lowercase())
        .next()
        .is_some()
}

// Matching is case-sensitive. Callers can pass lowercased inputs.
pub fn occurrences<'a>(text: &'a str, term: &'a str) -> impl Iterator<Item = usize> + 'a {
    let is_skill_char = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '+' | '#');
    text.match_indices(term)
        .filter_map(move |(start, matched)| {
            let end = start + matched.len();
            let mut before = text[..start].chars().rev();
            let mut after = text[end..].chars();
            let left = before.next();
            let right = after.next();
            (!left.is_some_and(is_skill_char)
                && !(left == Some('.') && before.next().is_some_and(is_skill_char))
                && !right.is_some_and(is_skill_char)
                && !(right == Some('.') && after.next().is_some_and(is_skill_char)))
            .then_some(start)
        })
}
