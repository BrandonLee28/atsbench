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
    let vendors = report["vendors"].as_array().unwrap();
    assert_eq!(vendors.len(), 3);
    assert_eq!(vendors[0]["vendor"], "workday");
    assert_eq!(vendors[1]["vendor"], "greenhouse");
    assert_eq!(vendors[2]["vendor"], "ashby");
    for vendor in vendors {
        assert_eq!(vendor["verdict"], "pass");
        assert!(vendor["score"]
            .as_u64()
            .is_some_and(|score| (80..100).contains(&score)));
        assert_eq!(vendor["category_scores"]["parseability"], 100);
        assert!(has_diagnostic(vendor, "missing_preferred_skill", "info"));
    }
    assert_eq!(report["minimum_score"], 80);
    assert_eq!(report["parsed_resume"]["layout_checks"], "skipped");
    assert!(vendors[0]["diagnostics"][0]["fix_hint"].is_string());
    assert_eq!(
        run(&["score", RESUME, STRONG, "vendor=all"]).stdout,
        file.stdout
    );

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
    for vendor in report["vendors"].as_array().unwrap() {
        assert_eq!(vendor["verdict"], "fail");
        assert!(vendor["diagnostics"]
            .as_array()
            .unwrap()
            .iter()
            .all(|diagnostic| diagnostic["severity"] != "blocker"));
    }

    let mixed = run(&["score", RESUME, STRONG, "min=90"]);
    assert_eq!(mixed.status.code(), Some(1));
    let mixed = json(&mixed);
    assert_eq!(mixed["vendors"][0]["verdict"], "pass");
    assert_eq!(mixed["vendors"][1]["verdict"], "pass");
    assert_eq!(mixed["vendors"][2]["verdict"], "fail");

    let blocked = run(&[
        "score",
        RESUME,
        "jd-spec=tests/fixtures/blocked.json",
        "min=0",
    ]);
    assert_eq!(blocked.status.code(), Some(1));
    let report = json(&blocked);
    assert_eq!(report["verdict"], "fail");
    assert_eq!(report["vendors"][0]["verdict"], "fail");
    assert!(has_diagnostic(
        &report["vendors"][0],
        "missing_required_skill",
        "blocker"
    ));
    assert_eq!(report["vendors"][1]["verdict"], "pass");
    assert_eq!(report["vendors"][2]["verdict"], "pass");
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
            &["score", RESUME, STRONG, "vendor=unknown"],
            "unknown Vendor Profile",
        ),
        (
            &[
                "score",
                RESUME,
                STRONG,
                "vendor-file=tests/fixtures/missing.json",
            ],
            "cannot read Vendor Profile",
        ),
        (
            &[
                "score",
                RESUME,
                STRONG,
                "vendor-file=tests/fixtures/malformed.json",
            ],
            "invalid Vendor Profile",
        ),
        (
            &[
                "score",
                RESUME,
                STRONG,
                "taxonomy=tests/fixtures/malformed.json",
            ],
            "invalid Skill Taxonomy",
        ),
        (&["vendors", RESUME], "unknown parameter"),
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
    for vendor in ["workday", "greenhouse", "ashby"] {
        assert!(text.contains(vendor));
    }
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

fn has_diagnostic(result: &Value, code: &str, severity: &str) -> bool {
    result["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| diagnostic["code"] == code && diagnostic["severity"] == severity)
}

#[test]
fn vendor_aliases_select_the_canonical_profile() {
    for (alias, name) in [
        ("taleo", "workday"),
        ("icims", "workday"),
        ("lever", "greenhouse"),
        ("ashby", "ashby"),
    ] {
        let canonical = run(&["score", RESUME, STRONG, &format!("vendor={name}")]);
        let aliased = run(&["score", RESUME, STRONG, &format!("vendor={alias}")]);
        assert_eq!(canonical.status.code(), Some(0));
        assert_eq!(aliased.status.code(), Some(0));
        assert_eq!(canonical.stdout, aliased.stdout);
        let report = json(&aliased);
        assert_eq!(report["vendor"], name);
        assert_eq!(report["vendors"].as_array().unwrap().len(), 1);
    }
}

#[test]
fn lists_vendor_profiles_in_json_and_human_formats() {
    let output = run(&["vendors", "json"]);
    assert_eq!(output.status.code(), Some(0));
    let list = json(&output);
    assert!(list["description"]
        .as_str()
        .unwrap()
        .contains("documented ATS parsing and search archetypes"));
    let profiles = list["vendors"].as_array().unwrap();
    assert_eq!(profiles.len(), 3);

    let human = run(&["vendors", "human"]);
    assert_eq!(human.status.code(), Some(0));
    let human = String::from_utf8(human.stdout).unwrap();
    assert!(human.contains("documented ATS parsing and search archetypes"));
    for (profile, name, aliases) in [
        (
            &profiles[0],
            "workday",
            serde_json::json!(["taleo", "icims"]),
        ),
        (&profiles[1], "greenhouse", serde_json::json!(["lever"])),
        (&profiles[2], "ashby", serde_json::json!([])),
    ] {
        assert_eq!(profile["name"], name);
        assert_eq!(profile["aliases"], aliases);
        let weights = profile["weights"].as_object().unwrap();
        assert_eq!(weights.len(), 4);
        assert_eq!(
            weights
                .values()
                .map(|value| value.as_u64().unwrap())
                .sum::<u64>(),
            100
        );
        assert!(human.contains(name));
        for term in profile["aliases"]
            .as_array()
            .unwrap()
            .iter()
            .chain(profile["gates"].as_array().unwrap())
        {
            assert!(human.contains(term.as_str().unwrap()));
        }
    }
    assert_eq!(human.matches("Weights").count(), 3);
    assert_eq!(human.matches("Hard-fail gates").count(), 3);
}

#[test]
fn stuffing_penalizes_the_same_skill_coverage() {
    let natural = json(&run(&["score", RESUME, STRONG, "min=0"]));
    let stuffed = json(&run(&[
        "score",
        "resume=tests/fixtures/stuffed.md",
        STRONG,
        "min=0",
    ]));
    for (natural, stuffed) in natural["vendors"]
        .as_array()
        .unwrap()
        .iter()
        .zip(stuffed["vendors"].as_array().unwrap())
    {
        assert!(!has_diagnostic(natural, "keyword_stuffing", "warning"));
        assert!(has_diagnostic(stuffed, "keyword_stuffing", "warning"));
        assert_eq!(
            natural["category_scores"]["skill_coverage"],
            stuffed["category_scores"]["skill_coverage"]
        );
        assert!(
            stuffed["category_scores"]["hygiene"].as_u64()
                < natural["category_scores"]["hygiene"].as_u64()
        );
        assert!(stuffed["score"].as_u64() < natural["score"].as_u64());
    }
}

#[test]
fn vendor_profiles_differ_on_text_layout_and_quantified_impact() {
    let output = run(&["score", "resume=tests/fixtures/layout.md", STRONG, "min=0"]);
    assert_eq!(output.status.code(), Some(1));
    let report = json(&output);
    let vendors = report["vendors"].as_array().unwrap();
    for code in ["text_layout_trap", "nonstandard_experience_heading"] {
        assert!(has_diagnostic(&vendors[0], code, "blocker"));
        assert!(has_diagnostic(&vendors[1], code, "warning"));
        assert!(has_diagnostic(&vendors[2], code, "warning"));
    }
    assert!(
        vendors[2]["category_scores"]["parseability"].as_u64()
            > vendors[1]["category_scores"]["parseability"].as_u64()
    );
    assert_eq!(vendors[1]["verdict"], "pass");
    assert_eq!(vendors[2]["verdict"], "pass");

    let natural = json(&run(&["score", RESUME, STRONG]));
    assert!(has_diagnostic(
        &natural["vendors"][2],
        "missing_quantified_impact",
        "info"
    ));
    assert!(!has_diagnostic(
        &vendors[2],
        "missing_quantified_impact",
        "info"
    ));
    assert!(
        vendors[2]["category_scores"]["title_experience_alignment"].as_u64()
            > natural["vendors"][2]["category_scores"]["title_experience_alignment"].as_u64()
    );
}

#[test]
fn vendor_file_changes_scoring_and_can_replace_a_bundled_profile() {
    let custom = "vendor-file=tests/fixtures/vendor-override.json";
    let original = json(&run(&["score", RESUME, STRONG, "vendor=workday"]));
    let output = run(&["score", RESUME, STRONG, custom, "vendor=workday"]);
    assert_eq!(output.status.code(), Some(0));
    let report = json(&output);
    assert_eq!(report["score"], 100);
    assert_ne!(report["score"], original["score"]);
    assert_eq!(report["vendor"], "workday");
    assert_eq!(report["vendors"].as_array().unwrap().len(), 1);
    assert_eq!(
        output.stdout,
        run(&["score", RESUME, STRONG, custom, "vendor=taleo"]).stdout
    );
    let all = json(&run(&["score", RESUME, STRONG, custom, "vendor=all"]));
    assert_eq!(all["vendors"].as_array().unwrap().len(), 3);
    assert_eq!(all["vendors"][0]["score"], 100);
    assert_eq!(json(&run(&["score", RESUME, STRONG, custom])), all);
}

#[test]
fn taxonomy_override_changes_matching_without_removing_other_bundled_skills() {
    let args = [
        "score",
        RESUME,
        "jd-spec=tests/fixtures/taxonomy-job.json",
        "vendor=workday",
        "min=0",
    ];
    let before = run(&args);
    assert_eq!(before.status.code(), Some(1));
    let before = json(&before);
    assert!(has_diagnostic(&before, "missing_required_skill", "blocker"));
    let mut args = args.to_vec();
    args.push("taxonomy=tests/fixtures/taxonomy-override.json");
    let after = run(&args);
    assert_eq!(after.status.code(), Some(0));
    let after = json(&after);
    assert!(!has_diagnostic(&after, "missing_required_skill", "blocker"));
    let skills = after["parsed_resume"]["skills"].as_array().unwrap();
    assert!(skills.contains(&Value::from("Kubernetes")));
    assert!(after["score"].as_u64() > before["score"].as_u64());
}

#[test]
fn raw_posting_extraction_reports_job_spec() {
    let file = "file=tests/fixtures/raw-strong.txt";
    let output = run(&["jd", file, "json"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        json(&output),
        serde_json::json!({
            "target_title": "Software Engineer",
            "required_skills": ["Kubernetes", "PostgreSQL", "TypeScript"],
            "preferred_skills": ["CI/CD", "React", "Rust"],
            "min_years_experience": 4.0,
            "education": "Bachelor's degree in Computer Science"
        })
    );
    assert_eq!(run(&["jd", file]).stdout, output.stdout);
    let human = run(&["jd", file, "human"]);
    assert_eq!(human.status.code(), Some(0));
    assert!(String::from_utf8_lossy(&human.stdout).contains("Minimum experience: 4 years"));
}

#[test]
fn empty_skill_lists_are_unassessed_and_only_raw_postings_warn() {
    use std::io::Write;
    use std::process::Stdio;

    for (flag, input, warning) in [
        ("jd=-", "Title: Product Manager\n", true),
        ("jd-spec=-", r#"{"target_title":"Product Manager"}"#, false),
    ] {
        for format in ["json", "human"] {
            let mut child = cli()
                .args(["score", RESUME, flag, "vendor=greenhouse", format])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()
                .unwrap();
            child
                .stdin
                .take()
                .unwrap()
                .write_all(input.as_bytes())
                .unwrap();
            let output = child.wait_with_output().unwrap();
            assert_eq!(output.status.code(), Some(1));
            if format == "json" {
                let report = json(&output);
                assert_eq!(report["score"], 62);
                assert_eq!(report["job_spec"]["target_title"], "Product Manager");
                assert_eq!(report["job_spec"]["required_skills"], serde_json::json!([]));
                assert_eq!(
                    report["category_scores"].get("skill_coverage"),
                    Some(&Value::Null)
                );
                assert_eq!(
                    report["vendors"][0]["category_scores"],
                    report["category_scores"]
                );
                assert_eq!(report.get("job_warning").is_some(), warning);
                if warning {
                    assert_eq!(report["job_warning"]["code"], "no_skills_extracted");
                }
            } else {
                let report = String::from_utf8(output.stdout).unwrap();
                assert!(report.contains("Target title: Product Manager"));
                assert!(report.contains("Skill coverage: Not assessed"));
                assert!(report.contains("62/100"));
                assert_eq!(
                    report.contains("No skills extracted from the posting."),
                    warning
                );
            }
        }
    }
}

#[test]
fn raw_postings_calibrate_scores_and_accept_stdin() {
    use std::io::Write;
    use std::process::Stdio;

    let strong = run(&["score", RESUME, "jd=tests/fixtures/raw-strong.txt"]);
    let partial = run(&["score", RESUME, "jd=tests/fixtures/raw-partial.txt"]);
    let weak = run(&["score", RESUME, "jd=tests/fixtures/raw-weak.txt"]);
    assert_eq!(strong.status.code(), Some(0));
    assert_eq!(partial.status.code(), Some(1));
    assert_eq!(weak.status.code(), Some(1));
    for vendor in 0..3 {
        let score = |output| json(output)["vendors"][vendor]["score"].as_u64().unwrap();
        assert!(score(&strong) > score(&partial));
        assert!(score(&partial) > score(&weak));
    }

    let mut child = cli()
        .args(["score", RESUME, "jd=-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(include_bytes!("fixtures/raw-strong.txt"))
        .unwrap();
    let stdin = child.wait_with_output().unwrap();
    assert_eq!(stdin.status.code(), Some(0));
    assert_eq!(stdin.stdout, strong.stdout);

    let both = run(&["score", RESUME, STRONG, "jd=-"]);
    let neither = run(&["score", RESUME]);
    for invalid in [both, neither] {
        assert_eq!(invalid.status.code(), Some(2));
        let error = String::from_utf8_lossy(&invalid.stderr);
        assert!(
            error.contains("exactly one") && error.contains("jd=") && error.contains("jd-spec=")
        );
    }
}

#[test]
fn raw_posting_matches_resume_skill_aliases() {
    let report = run(&[
        "score",
        "resume=tests/fixtures/raw-alias-resume.md",
        "jd=tests/fixtures/raw-strong.txt",
        "vendor=ashby",
    ]);
    assert_eq!(report.status.code(), Some(0));
    let report = json(&report);
    let canonical = json(&run(&[
        "score",
        RESUME,
        "jd=tests/fixtures/raw-strong.txt",
        "vendor=ashby",
    ]));
    assert_eq!(
        report["category_scores"]["skill_coverage"],
        canonical["category_scores"]["skill_coverage"]
    );
    assert!(!report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| { diagnostic["code"] == "missing_required_skill" }));
}

#[test]
fn bundled_skill_examples_match_cli_behavior() {
    let skill = include_str!("../skills/atsbench/SKILL.md");
    let commands: Vec<_> = skill
        .lines()
        .filter_map(|line| line.strip_prefix("atsbench "))
        .collect();

    let expected_json = [
        ("/verdict", serde_json::json!("pass")),
        ("/verdict", serde_json::json!("fail")),
        ("/contact/email", serde_json::json!("ada@example.com")),
        ("/target_title", serde_json::json!("Software Engineer")),
        ("/vendors/0/name", serde_json::json!("workday")),
    ];
    assert_eq!(commands.len(), expected_json.len() + 1);
    for ((command, (pointer, expected)), exit) in
        commands.iter().zip(expected_json).zip([0, 1, 0, 0, 0])
    {
        let args: Vec<_> = command.split_whitespace().collect();
        let output = run(&args);
        assert_eq!(output.status.code(), Some(exit), "{command}");
        assert!(output.stderr.is_empty(), "{command}");
        assert_eq!(json(&output).pointer(pointer), Some(&expected), "{command}");
    }

    let args: Vec<_> = commands.last().unwrap().split_whitespace().collect();
    let output = run(&args);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(String::from_utf8_lossy(&output.stderr).contains("missing jd-spec= or jd="));
}
