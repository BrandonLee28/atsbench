use serde_json::Value;
use std::process::{Command, Output};

const RESUME: &str = "resume=tests/fixtures/resume.md";

fn cli() -> Command {
    Command::new(env!("CARGO_BIN_EXE_atsbench"))
}

fn run(args: &[&str]) -> Output {
    cli().args(args).output().unwrap()
}

fn json(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn parse_extracts_resume_fields() {
    let output = run(&["parse", RESUME, "json"]);
    assert_eq!(output.status.code(), Some(0));
    let resume = json(&output);
    assert_eq!(resume["contact"]["email"], "ada@example.com");
    assert_eq!(resume["contact"]["phone"], "+1 (415) 555-0100");
    assert_eq!(
        resume["contact"]["linkedin"],
        "https://www.linkedin.com/in/ada"
    );
    assert_eq!(resume["contact"]["github"], "https://github.com/ada");
    for section in ["experience", "education", "skills", "projects", "summary"] {
        assert!(resume["sections"][section].is_string());
    }
    let job = &resume["employment"][0];
    assert_eq!(job["title"], "Software Engineer");
    assert_eq!(job["employer"], "Example Labs");
    assert_eq!(job["start"], "2020-01");
    assert_eq!(job["end"], "2023-06");
    assert_eq!(resume["employment"][1]["start"], "2018");
    assert_eq!(
        resume["skills"],
        serde_json::json!(["Kubernetes", "PostgreSQL", "Rust", "TypeScript"])
    );
    assert_eq!(resume["layout_checks"], "skipped");
}

const STRONG: &str = "jd-spec=tests/fixtures/strong.json";

#[test]
fn scoring_is_deterministic_and_accepts_stdin() {
    use std::io::Write;
    use std::process::Stdio;
    let file = run(&["score", RESUME, STRONG, "json"]);
    assert_eq!(file.status.code(), Some(0));
    let report = json(&file);
    assert_eq!(report["verdict"], "pass");
    assert_eq!(report["vendor"], "workday");
    assert_eq!(report["minimum_score"], 80);
    assert!(report["score"]
        .as_u64()
        .is_some_and(|score| (80..100).contains(&score)));
    assert_eq!(report["category_scores"]["parseability"], 100);
    assert_eq!(report["parsed_resume"]["layout_checks"], "skipped");
    assert_eq!(report["diagnostics"][0]["code"], "missing_preferred_skill");
    assert_eq!(report["diagnostics"][0]["severity"], "info");
    assert!(report["diagnostics"][0]["fix_hint"].is_string());

    let mut child = cli()
        .args(["score", RESUME, "jd-spec=-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(include_bytes!("fixtures/strong.json"))
        .unwrap();
    let piped = child.wait_with_output().unwrap();
    assert_eq!(piped.status.code(), Some(0));
    assert_eq!(file.stdout, piped.stdout);
}

#[test]
fn distinguishes_threshold_failure_from_blockers() {
    let threshold = run(&["score", RESUME, STRONG, "min=100"]);
    assert_eq!(threshold.status.code(), Some(1));
    let report = json(&threshold);
    assert_eq!(report["verdict"], "fail");
    assert!(report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .all(|diagnostic| diagnostic["severity"] != "blocker"));

    let blocked = run(&[
        "score",
        RESUME,
        "jd-spec=tests/fixtures/blocked.json",
        "min=0",
    ]);
    assert_eq!(blocked.status.code(), Some(1));
    let report = json(&blocked);
    assert_eq!(report["verdict"], "fail");
    assert_eq!(report["diagnostics"][0]["code"], "missing_required_skill");
    assert_eq!(report["diagnostics"][0]["severity"], "blocker");
}

#[test]
fn parses_plain_text_and_defaults_to_json_when_piped() {
    let output = run(&["parse", "resume=tests/fixtures/resume.txt"]);
    assert_eq!(output.status.code(), Some(0));
    let resume = json(&output);
    assert_eq!(resume["layout_checks"], "skipped");
    let job = &resume["employment"][0];
    assert_eq!(job["title"], "Principal Engineer");
    assert_eq!(job["employer"], "Example Systems");
    assert_eq!(job["start"], "2020-02");
    assert_eq!(job["end"], "present");
}

#[test]
fn invalid_arguments_and_inputs_exit_two() {
    let cases: &[(&[&str], &str)] = &[
        (
            &["parse", "resume=tests/fixtures/missing.md"],
            "cannot read Resume",
        ),
        (&["parse", RESUME, "unknown"], "unknown flag"),
        (&["parse", RESUME, "unknown=value"], "unknown parameter"),
        (
            &["parse", RESUME, "json", "human"],
            "choose one output format",
        ),
        (&["parse"], "missing resume="),
        (&["score", RESUME], "missing jd-spec="),
        (&["score", RESUME, STRONG, "min=101"], "min= must be"),
        (
            &["score", RESUME, "jd-spec=tests/fixtures/missing.json"],
            "cannot read Job Spec",
        ),
        (
            &["score", RESUME, "jd-spec=tests/fixtures/malformed.json"],
            "invalid Job Spec JSON",
        ),
    ];

    for (args, error) in cases {
        let output = run(args);
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty(), "{args:?}");
        assert!(
            String::from_utf8_lossy(&output.stderr).contains(error),
            "{args:?}: {:?}",
            output.stderr
        );
    }
}

#[test]
fn standard_help_and_version_options_exit_zero() {
    for flag in ["-h", "--help"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert!(String::from_utf8_lossy(&output.stdout).contains("atsbench score"));
    }
    for flag in ["-V", "--version"] {
        let output = run(&[flag]);
        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            concat!("atsbench ", env!("CARGO_PKG_VERSION"))
        );
    }
}

#[test]
fn human_overrides_piped_json_default() {
    let output = run(&["score", RESUME, STRONG, "human"]);
    assert_eq!(output.status.code(), Some(0));
    let text = String::from_utf8(output.stdout).unwrap();
    assert!(text.starts_with("PASS"));
    assert!(text.contains("workday"));
    assert!(text.contains("Binary layout checks: skipped"));
}

#[cfg(unix)]
#[test]
fn terminal_defaults_to_human_and_json_overrides_it() {
    let human = run_in_terminal(&["parse", RESUME]);
    assert!(human.starts_with("Parsed Resume"));

    let json = run_in_terminal(&["parse", RESUME, "json"]);
    let resume: Value = serde_json::from_str(&json).unwrap();
    assert_eq!(resume["contact"]["email"], "ada@example.com");
}

#[cfg(unix)]
fn run_in_terminal(args: &[&str]) -> String {
    use std::{
        fs::File,
        io::{self, Read},
        os::fd::FromRawFd,
        process::Stdio,
        ptr,
    };

    let (mut master, mut slave) = (-1, -1);
    // openpty initializes two owned descriptors on success.
    let result = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            ptr::null_mut(),
            ptr::null_mut(),
            ptr::null_mut(),
        )
    };
    assert_eq!(result, 0, "{}", io::Error::last_os_error());
    let (mut master, slave) = unsafe { (File::from_raw_fd(master), File::from_raw_fd(slave)) };
    let mut command = cli();
    let mut child = command
        .args(args)
        .stdout(Stdio::from(slave))
        .spawn()
        .unwrap();
    drop(command);

    let mut bytes = Vec::new();
    if let Err(error) = master.read_to_end(&mut bytes) {
        // Some Unix systems report a closed terminal as EIO.
        assert_eq!(error.raw_os_error(), Some(libc::EIO), "{error}");
    }
    assert_eq!(child.wait().unwrap().code(), Some(0));
    String::from_utf8(bytes).unwrap()
}
