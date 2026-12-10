use crate::{ingest, model::CategoryScores};
use serde::{Deserialize, Serialize};

pub const DESCRIPTION: &str = "Vendor Profiles model documented ATS parsing and search archetypes.";

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VendorProfile {
    pub name: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub weights: CategoryScores,
    pub gates: Vec<String>,
    #[serde(default)]
    pub layout_penalty: u32,
    #[serde(default)]
    pub exact_keyword_weight: u32,
    #[serde(default)]
    pub exact_title: bool,
    #[serde(default = "default_title_weight")]
    pub title_weight: u32,
    #[serde(default)]
    pub impact_weight: u32,
}

fn default_title_weight() -> u32 {
    1
}

impl VendorProfile {
    pub fn matches(&self, name: &str) -> bool {
        self.name.eq_ignore_ascii_case(name)
            || self
                .aliases
                .iter()
                .any(|alias| alias.eq_ignore_ascii_case(name))
    }

    pub fn from_file(path: &str) -> Result<Self, String> {
        let text = ingest::read_text(path, "Vendor Profile")?;
        Self::parse(&text).map_err(|error| format!("invalid Vendor Profile {path:?}: {error}"))
    }

    fn parse(text: &str) -> Result<Self, String> {
        let profile: Self = serde_json::from_str(text).map_err(|error| error.to_string())?;
        let weights = &profile.weights;
        if [
            weights.parseability,
            weights.skill_coverage,
            weights.title_experience_alignment,
            weights.hygiene,
        ]
        .into_iter()
        .map(u64::from)
        .sum::<u64>()
            != 100
        {
            return Err("category weights must sum to 100".to_owned());
        }
        if profile.layout_penalty > 100
            || profile.exact_keyword_weight > 100
            || !(1..=100).contains(&profile.title_weight)
            || profile.impact_weight > 100
        {
            return Err(
                "scoring parameters must be in range (title_weight 1–100, others 0–100)".to_owned(),
            );
        }
        let mut names = std::collections::BTreeSet::new();
        for name in std::iter::once(&profile.name).chain(&profile.aliases) {
            if name.is_empty()
                || name.chars().any(char::is_whitespace)
                || name.eq_ignore_ascii_case("all")
                || !names.insert(name.to_ascii_lowercase())
            {
                return Err(format!(
                    "invalid or duplicate profile name or alias {name:?}"
                ));
            }
        }
        if let Some(gate) = profile
            .gates
            .iter()
            .find(|gate| !crate::score::GATE_CODES.contains(&gate.as_str()))
        {
            return Err(format!("unknown hard-fail gate {gate:?}"));
        }
        Ok(profile)
    }
}

pub fn bundled() -> Vec<VendorProfile> {
    [
        include_str!("../data/workday.json"),
        include_str!("../data/greenhouse.json"),
        include_str!("../data/ashby.json"),
    ]
    .iter()
    .map(|text| VendorProfile::parse(text).expect("bundled Vendor Profile"))
    .collect()
}

pub fn select(name: Option<&str>, path: Option<&str>) -> Result<Vec<VendorProfile>, String> {
    let custom = path.map(VendorProfile::from_file).transpose()?;
    let mut profiles = bundled();
    if let Some(mut custom) = custom {
        if let Some(index) = profiles
            .iter()
            .position(|profile| profile.name.eq_ignore_ascii_case(&custom.name))
        {
            for alias in &profiles[index].aliases {
                if !custom.matches(alias) {
                    custom.aliases.push(alias.clone());
                }
            }
            profiles[index] = custom;
        } else {
            profiles.push(custom);
        }
        for (index, profile) in profiles.iter().enumerate() {
            if std::iter::once(&profile.name)
                .chain(&profile.aliases)
                .any(|name| {
                    profiles[index + 1..]
                        .iter()
                        .any(|other| other.matches(name))
                })
            {
                return Err(format!(
                    "Vendor Profile {:?} has a name or alias shared by another profile",
                    profile.name
                ));
            }
        }
    }
    match name {
        None => Ok(profiles),
        Some(name) if name.eq_ignore_ascii_case("all") => Ok(profiles),
        Some(name) => profiles
            .into_iter()
            .find(|profile| profile.matches(name))
            .map(|profile| vec![profile])
            .ok_or_else(|| format!("unknown Vendor Profile {name:?}; see atsbench vendors")),
    }
}
