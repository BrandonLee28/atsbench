use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    process::Command,
    sync::atomic::{AtomicUsize, Ordering},
};

pub struct Fixture(PathBuf);

impl Fixture {
    pub fn new(extension: &str, bytes: &[u8]) -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "atsbench-{}-{}.{extension}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::write(&path, bytes).unwrap();
        Self(path)
    }

    pub fn path(&self) -> &std::path::Path {
        &self.0
    }

    pub fn run(&self, command: &str, extra: &[&str], expected: i32) -> Value {
        let output = Command::new(env!("CARGO_BIN_EXE_atsbench"))
            .arg(command)
            .arg(format!("resume={}", self.path().display()))
            .args(extra)
            .output()
            .unwrap();
        assert_eq!(
            output.status.code(),
            Some(expected),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice(&output.stdout).unwrap()
    }

    pub fn score(&self, expected: i32) -> Value {
        self.run(
            "score",
            &["jd-spec=tests/fixtures/strong.json", "min=0"],
            expected,
        )
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}

pub fn severity(report: &Value, vendor: usize, code: &str) -> Value {
    report["vendors"][vendor]["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|diagnostic| diagnostic["code"] == code)
        .unwrap_or_else(|| panic!("Missing {code} in {}", report["vendors"][vendor]))["severity"]
        .clone()
}
