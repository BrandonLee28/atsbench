use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Serialize)]
pub struct ParsedResume {
    pub text: String,
    pub layout_checks: LayoutChecks,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub layout_diagnostics: Vec<Diagnostic>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub page_count: Option<usize>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub embedded_images: Vec<EmbeddedImage>,
    pub contact: Contact,
    pub sections: BTreeMap<&'static str, String>,
    pub employment: Vec<Employment>,
    pub skills: Vec<String>,
    #[serde(skip)]
    pub nonstandard_experience_heading: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LayoutChecks {
    Skipped,
    Passed,
    Failed,
}

impl LayoutChecks {
    pub fn label(&self) -> &'static str {
        match self {
            Self::Skipped => "skipped",
            Self::Passed => "passed",
            Self::Failed => "failed",
        }
    }
}

#[derive(Serialize)]
pub struct EmbeddedImage {
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Serialize)]
pub struct Contact {
    pub email: Option<String>,
    pub phone: Option<String>,
    pub linkedin: Option<String>,
    pub github: Option<String>,
}

#[derive(Serialize)]
pub struct Employment {
    pub title: Option<String>,
    pub employer: Option<String>,
    pub start: String,
    pub end: String,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct JobSpec {
    pub target_title: String,
    #[serde(default)]
    pub required_skills: Vec<String>,
    #[serde(default)]
    pub preferred_skills: Vec<String>,
    #[serde(default)]
    pub min_years_experience: Option<f64>,
    #[serde(default)]
    pub education: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Blocker,
    Warning,
    Info,
}

#[derive(Clone, Serialize)]
pub struct Diagnostic {
    pub code: &'static str,
    pub severity: Severity,
    pub category: &'static str,
    pub explanation: String,
    pub fix_hint: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Pass,
    Fail,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CategoryScores<SkillCoverage = u32> {
    pub parseability: u32,
    pub skill_coverage: SkillCoverage,
    pub title_experience_alignment: u32,
    pub hygiene: u32,
}

#[derive(Serialize)]
pub struct BenchmarkReport {
    pub verdict: Verdict,
    pub minimum_score: u32,
    pub parsed_resume: ParsedResume,
    pub job_spec: JobSpec,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_warning: Option<Diagnostic>,
    pub vendors: Vec<VendorResult>,
}

#[derive(Serialize)]
pub struct VendorResult {
    pub vendor: String,
    pub verdict: Verdict,
    pub score: u32,
    pub category_scores: CategoryScores<Option<u32>>,
    pub diagnostics: Vec<Diagnostic>,
}
