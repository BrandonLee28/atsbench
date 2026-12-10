use std::{fs, path::Path};

mod docx;
mod pdf;

use crate::model::{Diagnostic, Severity};

#[derive(Default)]
pub struct Resume {
    pub text: String,
    pub binary_layout: Option<Vec<Diagnostic>>,
    pub page_count: Option<usize>,
    pub embedded_images: Vec<crate::model::EmbeddedImage>,
}

fn finding(
    code: &'static str,
    explanation: impl Into<String>,
    fix_hint: &'static str,
) -> Diagnostic {
    Diagnostic {
        code,
        severity: if code == "empty_text_layer" {
            Severity::Blocker
        } else {
            Severity::Warning
        },
        category: "parseability",
        explanation: explanation.into(),
        fix_hint,
    }
}

pub fn resume(path: &str) -> Result<Resume, String> {
    let extension = Path::new(path).extension().and_then(|value| value.to_str());
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("docx")) {
        return docx::read(path).map_err(|error| format!("cannot parse DOCX {path:?}: {error}"));
    }
    if extension.is_some_and(|ext| ext.eq_ignore_ascii_case("pdf")) {
        return pdf::read(path).map_err(|error| format!("cannot parse PDF {path:?}: {error}"));
    }
    if extension.is_some_and(|ext| {
        !["md", "markdown", "txt", "text"]
            .iter()
            .any(|value| ext.eq_ignore_ascii_case(value))
    }) {
        return Err(format!(
            "unsupported Resume format for {path:?}; use PDF, DOCX, Markdown, or plain text"
        ));
    }

    Ok(Resume {
        text: read_text(path, "Resume")?,
        ..Resume::default()
    })
}

fn peripheral_contact(body: &str, periphery: &str) -> bool {
    if periphery.is_empty() {
        return false;
    }
    let body = crate::parse::contact(body);
    let periphery = crate::parse::contact(periphery);
    [
        (body.email, periphery.email),
        (body.phone, periphery.phone),
        (body.linkedin, periphery.linkedin),
        (body.github, periphery.github),
    ]
    .into_iter()
    .any(|(body, periphery)| body.is_none() && periphery.is_some())
}

pub fn read_text(path: &str, kind: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {kind} {path:?}: {error}"))
}

pub fn read_job_input(path: &str, kind: &str) -> Result<String, String> {
    use std::io::{self, Read};

    if path == "-" {
        let mut text = String::new();
        io::stdin()
            .lock()
            .read_to_string(&mut text)
            .map_err(|error| format!("cannot read {kind} from stdin: {error}"))?;
        Ok(text)
    } else {
        read_text(path, kind)
    }
}

pub fn job_spec(path: &str) -> Result<crate::model::JobSpec, String> {
    let text = read_job_input(path, "Job Spec")?;

    let mut spec: crate::model::JobSpec = serde_json::from_str(&text)
        .map_err(|error| format!("invalid Job Spec JSON from {path:?}: {error}"))?;
    spec.target_title = spec.target_title.trim().to_owned();
    if spec.target_title.is_empty() {
        return Err("invalid Job Spec: target_title must contain text".to_owned());
    }
    if spec
        .min_years_experience
        .is_some_and(|years| !years.is_finite() || years < 0.0)
    {
        return Err(
            "invalid Job Spec: min_years_experience must be finite and nonnegative".to_owned(),
        );
    }
    for value in spec
        .required_skills
        .iter_mut()
        .chain(&mut spec.preferred_skills)
        .chain(&mut spec.education)
    {
        *value = value.trim().to_owned();
        if value.is_empty() {
            return Err("invalid Job Spec: skills and education must contain text".to_owned());
        }
    }
    Ok(spec)
}
