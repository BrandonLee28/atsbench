use std::collections::BTreeMap;

pub struct SkillTaxonomy(BTreeMap<String, Vec<String>>);

impl SkillTaxonomy {
    pub fn bundled() -> Self {
        Self(
            serde_json::from_str(include_str!("../data/skills.json"))
                .expect("bundled Skill Taxonomy"),
        )
    }

    pub fn canonical(&self, skill: &str) -> String {
        let skill = skill.to_lowercase();
        self.0
            .iter()
            .find_map(|(name, aliases)| {
                (name.to_lowercase() == skill || aliases.iter().any(|alias| alias == &skill))
                    .then(|| name.clone())
            })
            .unwrap_or(skill)
    }

    pub fn extract(&self, text: &str) -> Vec<String> {
        self.0
            .iter()
            .filter(|(name, aliases)| {
                std::iter::once(name.as_str())
                    .chain(aliases.iter().map(String::as_str))
                    .any(|term| mentions(text, term))
            })
            .map(|(name, _)| name.clone())
            .collect()
    }
}

pub fn mentions(text: &str, term: &str) -> bool {
    let text = text.to_lowercase();
    let term = term.to_lowercase();
    let is_skill_char = |ch: char| ch.is_alphanumeric() || matches!(ch, '_' | '+' | '#');
    text.match_indices(&term).any(|(start, matched)| {
        let end = start + matched.len();
        !text[..start].chars().next_back().is_some_and(is_skill_char)
            && !text[end..].chars().next().is_some_and(is_skill_char)
    })
}
