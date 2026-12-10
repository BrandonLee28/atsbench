use std::{fs, path::Path};

pub fn resume(path: &str) -> Result<String, String> {
    let extension = Path::new(path).extension().and_then(|value| value.to_str());
    if extension.is_some_and(|ext| {
        !["md", "markdown", "txt", "text"]
            .iter()
            .any(|value| ext.eq_ignore_ascii_case(value))
    }) {
        return Err(format!(
            "unsupported Resume format for {path:?}; use Markdown or plain text"
        ));
    }

    read_text(path, "Resume")
}

pub fn read_text(path: &str, kind: &str) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("cannot read {kind} {path:?}: {error}"))
}

pub fn job_spec(path: &str) -> Result<crate::model::JobSpec, String> {
    use std::io::{self, Read};

    let text = if path == "-" {
        let mut text = String::new();
        io::stdin()
            .lock()
            .read_to_string(&mut text)
            .map_err(|error| format!("cannot read Job Spec from stdin: {error}"))?;
        text
    } else {
        read_text(path, "Job Spec")?
    };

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
