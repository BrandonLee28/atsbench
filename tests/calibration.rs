#[path = "support/binary.rs"]
mod binary;

use binary::{severity, Fixture};
use serde_json::Value;
use std::process::Command;

const PROFILES: [&str; 3] = ["workday", "greenhouse", "ashby"];
const JOBS: [&str; 2] = [
    "jd-spec=tests/fixtures/strong.json",
    "jd=tests/fixtures/raw-strong.txt",
];

fn score(resume: &str, job: &str, extra: &[&str], exit: i32) -> Value {
    let run = || {
        Command::new(env!("CARGO_BIN_EXE_atsbench"))
            .args(["score", resume, job, "json"])
            .args(extra)
            .output()
            .unwrap()
    };
    let context = format!("{resume} {job} {extra:?}");
    let output = run();
    let repeated = run();
    assert_eq!(output.status.code(), Some(exit), "{context}");
    assert_eq!(repeated.status, output.status, "{context}");
    assert!(
        output.stderr.is_empty() && repeated.stderr.is_empty(),
        "{context}"
    );
    assert_eq!(output.stdout, repeated.stdout, "{context}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    let vendors = report["vendors"].as_array().unwrap();
    assert_eq!(vendors.len(), PROFILES.len(), "{context}");
    for (vendor, profile) in vendors.iter().zip(PROFILES) {
        assert_eq!(vendor["vendor"], profile, "{context}");
    }
    assert_eq!(
        report["verdict"],
        if exit == 0 { "pass" } else { "fail" },
        "{context}"
    );
    report
}

fn fixture(name: &str) -> String {
    format!("resume=tests/fixtures/{name}")
}

#[test]
fn formats_calibrate_across_job_inputs_and_vendor_profiles() {
    for (job, clean_scores, column_scores) in [
        (JOBS[0], [96, 97, 87], [89, 93, 86]),
        (JOBS[1], [93, 94, 83], [86, 90, 82]),
    ] {
        for (name, layout) in [
            ("calibration-strong.pdf", "passed"),
            ("calibration-strong.docx", "passed"),
            ("resume.md", "skipped"),
        ] {
            let report = score(&fixture(name), job, &[], 0);
            assert_eq!(report["parsed_resume"]["layout_checks"], layout, "{name}");
            assert_eq!(
                report["parsed_resume"]["employment"][0]["employer"],
                "Example Labs"
            );
            for (i, expected) in clean_scores.into_iter().enumerate() {
                assert_eq!(report["vendors"][i]["score"], expected, "{name} {job}");
                assert_eq!(report["vendors"][i]["verdict"], "pass");
            }
        }

        // The plain-text fixture uses aliases, which affect Workday's raw-posting score.
        let (text_exit, text_scores) = if job == JOBS[0] {
            (0, [96, 97, 87])
        } else {
            (1, [75, 89, 83])
        };
        let text = score(&fixture("truthful-tailoring.txt"), job, &[], text_exit);
        assert_eq!(text["parsed_resume"]["layout_checks"], "skipped");
        for (i, expected) in text_scores.into_iter().enumerate() {
            assert_eq!(text["vendors"][i]["score"], expected);
        }

        let weak = score(&fixture("calibration-weak.pdf"), job, &[], 1);
        let columns = score(&fixture("calibration-columns.pdf"), job, &[], 1);
        assert_eq!(weak["parsed_resume"]["layout_checks"], "passed");
        assert_eq!(columns["parsed_resume"]["layout_checks"], "failed");
        for (i, (weak_score, column_score)) in
            [40, 50, 33].into_iter().zip(column_scores).enumerate()
        {
            assert_eq!(weak["vendors"][i]["verdict"], "fail");
            assert_eq!(weak["vendors"][i]["score"], weak_score);
            assert_eq!(columns["vendors"][i]["score"], column_score);
            assert!(weak_score < column_score && column_score < clean_scores[i]);
            let (verdict, level) = if PROFILES[i] == "workday" {
                ("fail", "blocker")
            } else {
                ("pass", "warning")
            };
            assert_eq!(columns["vendors"][i]["verdict"], verdict);
            assert_eq!(severity(&columns, i, "pdf_multi_column"), level);
        }
        assert_ne!(column_scores[1], column_scores[2]);
    }
}

#[test]
fn keyword_stuffing_lowers_hygiene_without_improving_skill_coverage() {
    for (job, exit) in [(JOBS[0], 0), (JOBS[1], 1)] {
        let natural = score(&fixture("resume.md"), job, &[], 0);
        let stuffed = score(&fixture("stuffed.md"), job, &[], exit);
        for i in 0..PROFILES.len() {
            let natural_vendor = &natural["vendors"][i];
            let stuffed_vendor = &stuffed["vendors"][i];
            assert_eq!(
                natural_vendor["category_scores"]["skill_coverage"],
                stuffed_vendor["category_scores"]["skill_coverage"]
            );
            assert!(
                natural_vendor["category_scores"]["hygiene"]
                    .as_u64()
                    .unwrap()
                    > stuffed_vendor["category_scores"]["hygiene"]
                        .as_u64()
                        .unwrap()
            );
            assert!(
                natural_vendor["score"].as_u64().unwrap()
                    > stuffed_vendor["score"].as_u64().unwrap()
            );
            assert_eq!(severity(&stuffed, i, "keyword_stuffing"), "warning");
        }
    }
}

#[test]
fn master_resume_checks_truthfulness_for_each_vendor() {
    let base = "base=tests/fixtures/resume.md";
    let truthful = include_str!("fixtures/truthful-tailoring.txt");
    let cases = [
        (truthful.to_owned(), None, "pass"),
        (
            truthful.replace("Rust, k8s", "Rust, PyTorch, k8s"),
            Some(("unverified_skill", "blocker")),
            "fail",
        ),
        (
            truthful.replace("example labs", "Invented Company"),
            Some(("unverified_employer", "blocker")),
            "fail",
        ),
        (
            truthful.replace("2020-01 to 2023-06", "2018 to 2020"),
            Some(("altered_employment_dates", "blocker")),
            "fail",
        ),
        (
            truthful.replace("Software Engineer", "Backend Software Engineer"),
            Some(("rephrased_job_title", "warning")),
            "pass",
        ),
    ];
    for (resume, expected, verdict) in cases {
        let tailored = Fixture::new("txt", resume.as_bytes());
        let resume = format!("resume={}", tailored.path().display());
        assert_eq!(tailored.score(0)["verdict"], "pass");
        let exit = i32::from(verdict == "fail");
        for job in JOBS {
            let report = score(&resume, job, &[base, "min=0"], exit);
            for (index, vendor) in report["vendors"].as_array().unwrap().iter().enumerate() {
                assert_eq!(vendor["verdict"], verdict);
                let findings: Vec<_> = vendor["diagnostics"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .filter(|diagnostic| diagnostic["category"] == "truthfulness")
                    .collect();
                if let Some((code, level)) = expected {
                    assert_eq!(findings.len(), 1, "{vendor}");
                    assert_eq!(findings[0]["code"], code);
                    assert_eq!(severity(&report, index, code), level);
                } else {
                    assert!(findings.is_empty(), "{vendor}");
                }
            }
        }
    }
}
