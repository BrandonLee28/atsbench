#[path = "support/binary.rs"]
mod binary;

use binary::{severity, Fixture};
use std::io::{Cursor, Write};
use zip::{write::SimpleFileOptions, CompressionMethod, ZipWriter};

const WORD: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const BODY: &str = "<w:p><w:r><w:t>Experience</w:t></w:r></w:p><w:p><w:r><w:t>Software Engineer at Example Labs 2020 - Present</w:t></w:r></w:p><w:p><w:r><w:t>Skills</w:t></w:r></w:p><w:p><w:r><w:t>Rust TypeScript Kubernetes PostgreSQL</w:t></w:r></w:p>";
const CONTACT: &str = "<w:p><w:r><w:t>ada@example.com</w:t></w:r></w:p>";

fn docx(body: &str, extras: &[(&str, &[u8])]) -> Fixture {
    let mut archive = ZipWriter::new(Cursor::new(Vec::new()));
    let options = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let xml = format!("<w:document xmlns:w=\"{WORD}\"><w:body>{body}</w:body></w:document>");
    archive.start_file("word/document.xml", options).unwrap();
    archive.write_all(xml.as_bytes()).unwrap();
    for (name, bytes) in extras {
        archive.start_file(*name, options).unwrap();
        archive.write_all(bytes).unwrap();
    }
    Fixture::new("docx", &archive.finish().unwrap().into_inner())
}

#[test]
fn docx_parses_run_boundaries_entities_and_sections() {
    let fixture = docx(&format!("{CONTACT}<w:p><w:r><w:t>Ada &amp; Co</w:t></w:r><w:r><w:t xml:space=\"preserve\"> Resume</w:t></w:r></w:p>{BODY}"), &[]);
    let resume = fixture.run("parse", &[], 0);
    assert_eq!(resume["layout_checks"], "passed");
    assert_eq!(resume["contact"]["email"], "ada@example.com");
    assert_eq!(resume["employment"][0]["employer"], "Example Labs");
    assert!(resume["text"]
        .as_str()
        .unwrap()
        .starts_with("ada@example.com\nAda & Co Resume\nExperience"));
    assert_eq!(fixture.score(0)["verdict"], "pass");
}

#[test]
fn docx_layout_table_uses_vendor_strictness() {
    let fixture = docx(&format!("{CONTACT}<w:tbl><w:tr><w:tc><w:p><w:r><w:t>Left cell</w:t></w:r></w:p></w:tc><w:tc><w:p><w:r><w:t>Right cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>{BODY}"), &[]);
    let report = fixture.score(1);
    assert_eq!(severity(&report, 0, "docx_layout_table"), "blocker");
    for vendor in 1..3 {
        assert_eq!(severity(&report, vendor, "docx_layout_table"), "warning");
        assert_eq!(report["vendors"][vendor]["verdict"], "pass");
        assert!(
            report["vendors"][vendor]["category_scores"]["parseability"]
                .as_u64()
                .unwrap()
                < 100
        );
    }
    assert!(report["parsed_resume"]["text"]
        .as_str()
        .unwrap()
        .contains("Left cell\nRight cell"));
}

#[test]
fn docx_text_box_is_detected_and_retained_in_order() {
    let fixture = docx(
        &format!(
            r#"{CONTACT}<w:p><w:r><w:t>Before box</w:t><w:pict><v:shape xmlns:v="urn:schemas-microsoft-com:vml"><v:textbox><w:txbxContent><w:p><w:r><w:t>Box content</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict><w:t>After box</w:t></w:r></w:p>{BODY}"#
        ),
        &[],
    );
    let report = fixture.score(1);
    assert_eq!(severity(&report, 0, "docx_text_box"), "blocker");
    assert_eq!(severity(&report, 1, "docx_text_box"), "warning");
    assert!(report["parsed_resume"]["text"]
        .as_str()
        .unwrap()
        .contains("Before box\nBox content\nAfter box"));
}

#[test]
fn docx_flags_contact_only_in_header_or_footer() {
    let footer =
        format!("<x:ftr xmlns:x=\"{WORD}\"><x:p><x:r><x:t>415-555-0100</x:t></x:r></x:p></x:ftr>");
    let header = format!("<w:hdr xmlns:w=\"{WORD}\">{CONTACT}</w:hdr>");
    let parts = [
        ("word/header1.xml", header.as_bytes()),
        ("word/footer1.xml", footer.as_bytes()),
    ];
    let report = docx(BODY, &parts).score(0);
    assert_eq!(severity(&report, 0, "header_footer_contact"), "warning");
    assert_eq!(
        report["parsed_resume"]["contact"]["email"],
        "ada@example.com"
    );
    assert_eq!(report["parsed_resume"]["contact"]["phone"], "415-555-0100");
    let body = format!("{CONTACT}<w:p><w:r><w:t>415-555-0100</w:t></w:r></w:p>{BODY}");
    assert_eq!(
        docx(&body, &parts).run("parse", &[], 0)["layout_checks"],
        "passed"
    );
}

#[test]
fn docx_image_only_fails_every_vendor_and_reports_image_metadata() {
    let fixture = docx(r#"<w:p><w:r><w:drawing xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:blip xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" r:embed="rId1"/></w:drawing></w:r></w:p>"#,
        &[("word/media/image1.svg", br#"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"/>"#),
          ("word/_rels/document.xml.rels", br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/image" Target="media/image1.svg"/></Relationships>"#)]);
    let report = fixture.score(1);
    assert_eq!(report["parsed_resume"]["layout_checks"], "failed");
    assert_eq!(
        report["parsed_resume"]["embedded_images"][0]["path"],
        "word/media/image1.svg"
    );
    assert!(
        report["parsed_resume"]["embedded_images"][0]["size_bytes"]
            .as_u64()
            .unwrap()
            > 0
    );
    for vendor in 0..3 {
        assert_eq!(severity(&report, vendor, "empty_text_layer"), "blocker");
        assert_eq!(report["vendors"][vendor]["verdict"], "fail");
    }
}

#[test]
fn uses_docx_as_master_resume_for_plain_text_tailoring() {
    let master = docx(&format!("{CONTACT}{BODY}"), &[]);
    let resume = Fixture::new(
        "txt",
        b"ada@example.com\nExperience\nSoftware Engineer at Example Labs 2020 - Present\nSkills\nRust TS k8s Postgres\n",
    );
    let base = format!("base={}", master.path().display());
    let report = resume.run(
        "score",
        &[
            "jd=tests/fixtures/raw-partial.txt",
            &base,
            "min=0",
            "vendor=ashby",
        ],
        0,
    );
    assert!(!report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .any(|diagnostic| { diagnostic["category"] == "truthfulness" }));
}
