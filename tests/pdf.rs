#[path = "support/binary.rs"]
mod binary;

use binary::{severity, Fixture};
use lopdf::{dictionary, Document, Object, Stream};

fn pdf(pages: &[&str]) -> Fixture {
    let mut doc = Document::with_version("1.4");
    let root = doc.new_object_id();
    let font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "Encoding" => "WinAnsiEncoding",
    });
    let unicode_map = doc.add_object(Stream::new(
        dictionary! {},
        br#"
        /CIDInit /ProcSet findresource begin
        12 dict begin
        begincmap
        /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def
        /CMapName /ResumeIcons def
        /CMapType 2 def
        1 begincodespacerange
        <00> <FF>
        endcodespacerange
        1 beginbfchar
        <41> <E000>
        endbfchar
        endcmap
        CMapName currentdict /CMap defineresource pop
        end
        end
    "#
        .to_vec(),
    ));
    let icon_font = doc.add_object(dictionary! {
        "Type" => "Font", "Subtype" => "Type1", "BaseFont" => "Helvetica",
        "ToUnicode" => unicode_map,
    });
    let image = doc.add_object(Stream::new(
        dictionary! {
            "Type" => "XObject", "Subtype" => "Image", "Width" => 1, "Height" => 1,
            "ColorSpace" => "DeviceGray", "BitsPerComponent" => 8,
        },
        vec![0],
    ));
    let kids: Vec<Object> = pages
        .iter()
        .map(|content| {
            let stream = doc.add_object(Stream::new(dictionary! {}, content.as_bytes().to_vec()));
            doc.add_object(dictionary! {
                "Type" => "Page", "Parent" => root, "Contents" => stream,
            })
            .into()
        })
        .collect();
    doc.objects.insert(
        root,
        dictionary! {
            "Type" => "Pages", "Count" => kids.len() as i64, "Kids" => kids,
            "MediaBox" => vec![0.into(), 0.into(), 612.into(), 792.into()],
            "Resources" => dictionary! {
                "Font" => dictionary! { "F1" => font, "Icon" => icon_font }, "XObject" => dictionary! { "Im" => image },
            },
        }
        .into(),
    );
    let catalog = doc.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
    doc.trailer.set("Root", catalog);
    let mut bytes = Vec::new();
    doc.save_to(&mut bytes).unwrap();
    Fixture::new("pdf", &bytes)
}

const CLEAN: &str = "BT /F1 12 Tf 72 700 Td (ada@example.com) Tj 0 -20 Td (Experience) Tj 0 -20 Td (Software Engineer at Example Labs 2020 - Present) Tj 0 -20 Td (Skills) Tj 0 -20 Td (Rust TypeScript Kubernetes PostgreSQL) Tj ET";

#[test]
fn pdf_parses_sections_contact_and_linear_text() {
    let fixture = pdf(&[CLEAN]);
    let resume = fixture.run("parse", &[], 0);
    assert_eq!(resume["page_count"], 1);
    assert_eq!(resume["layout_checks"], "passed");
    assert_eq!(resume["contact"]["email"], "ada@example.com");
    assert_eq!(resume["employment"][0]["employer"], "Example Labs");
    assert_eq!(resume["text"], "ada@example.com\nExperience\nSoftware Engineer at Example Labs 2020 - Present\nSkills\nRust TypeScript Kubernetes PostgreSQL");
}

#[test]
fn pdf_image_only_fails_every_vendor_at_zero_threshold() {
    let fixture = pdf(&["q 612 0 0 792 0 0 cm /Im Do Q"]);
    let report = fixture.score(1);
    assert_eq!(report["parsed_resume"]["layout_checks"], "failed");
    for vendor in 0..3 {
        assert_eq!(severity(&report, vendor, "empty_text_layer"), "blocker");
        assert_eq!(report["vendors"][vendor]["verdict"], "fail");
    }
}

#[test]
fn pdf_columns_preserve_stream_order_and_use_vendor_strictness() {
    let fixture = pdf(&[CLEAN, "BT /F1 12 Tf 1 0 0 1 330 700 Tm (Right one) Tj 0 -20 Td (Right two) Tj 1 0 0 1 72 700 Tm (Left one) Tj 0 -20 Td (Left two) Tj ET"]);
    let report = fixture.score(1);
    assert!(report["parsed_resume"]["text"]
        .as_str()
        .unwrap()
        .ends_with("Right one\nRight two\nLeft one\nLeft two"));
    assert_eq!(severity(&report, 0, "pdf_multi_column"), "blocker");
    for vendor in 1..3 {
        assert_eq!(severity(&report, vendor, "pdf_multi_column"), "warning");
        assert_eq!(report["vendors"][vendor]["verdict"], "pass");
        assert!(
            report["vendors"][vendor]["category_scores"]["parseability"]
                .as_u64()
                .unwrap()
                < 100
        );
    }
}

#[test]
fn pdf_reports_peripheral_contact_and_page_count() {
    let fixture = pdf(&[
        "BT /F1 12 Tf 72 760 Td (ada@example.com) Tj 0 -80 Td (Experience) Tj 0 -20 Td (Software Engineer at Example Labs 2020 - Present) Tj ET",
        "BT /F1 12 Tf 72 22 Td (415-555-0100) Tj ET",
        "BT /F1 12 Tf 72 700 Td (Skills) Tj 0 -20 Td (Rust TypeScript Kubernetes PostgreSQL) Tj ET",
    ]);
    let report = fixture.score(0);
    assert_eq!(report["parsed_resume"]["page_count"], 3);
    assert_eq!(severity(&report, 0, "header_footer_contact"), "warning");
    assert_eq!(severity(&report, 0, "pdf_excessive_pages"), "warning");
}

#[test]
fn pdf_flags_fragmented_cells_and_private_use_glyphs() {
    let cells = "BT /F1 12 Tf 72 700 Td (A) Tj 60 0 Td (B) Tj -60 -20 Td (C) Tj 60 0 Td (D) Tj ET";
    let icons = "BT /Icon 12 Tf 72 700 Td (A) Tj ET";
    let report = pdf(&[CLEAN, cells, icons]).score(1);
    assert_eq!(severity(&report, 0, "pdf_fragmented_layout"), "blocker");
    assert_eq!(severity(&report, 1, "pdf_fragmented_layout"), "warning");
    assert_eq!(severity(&report, 0, "pdf_broken_unicode"), "warning");
    assert!(report["parsed_resume"]["text"]
        .as_str()
        .unwrap()
        .ends_with('\u{e000}'));
}

#[test]
fn checks_pdf_tailoring_against_plain_text_master_resume() {
    let master = Fixture::new(
        "txt",
        b"ada@example.com\nExperience\nSoftware Engineer at Example Labs 2020 - Present\nSkills\nRust TS k8s Postgres\n",
    );
    let tailored = CLEAN.replace("2020 - Present", "2019 - Present");
    let base = format!("base={}", master.path().display());
    let report = pdf(&[&tailored]).run(
        "score",
        &["jd-spec=tests/fixtures/strong.json", &base, "min=0"],
        1,
    );
    for vendor in 0..3 {
        assert_eq!(
            severity(&report, vendor, "altered_employment_dates"),
            "blocker"
        );
    }
}
