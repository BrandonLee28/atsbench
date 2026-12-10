use super::{finding, peripheral_contact, Resume};
use crate::model::EmbeddedImage;
use roxmltree::{Document, Node};
use std::{error::Error, fs::File, io::Read};

const XML_LIMIT: u64 = 16 * 1024 * 1024;

fn word_name<'a>(node: Node<'a, '_>) -> Option<&'a str> {
    let tag = node.tag_name();
    matches!(
        tag.namespace(),
        Some(
            "http://schemas.openxmlformats.org/wordprocessingml/2006/main"
                | "http://purl.oclc.org/ooxml/wordprocessingml/main"
        )
    )
    .then(|| tag.name())
}

fn text(root: Node<'_, '_>) -> String {
    let mut text = String::new();
    let mut paragraph = None;
    for node in root.descendants().filter(Node::is_element) {
        match word_name(node) {
            Some("p" | "txbxContent") => {
                if !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                paragraph = Some(node);
            }
            Some("t" | "tab" | "ptab" | "br" | "cr" | "noBreakHyphen") => {
                let owner = node.ancestors().find(|node| word_name(*node) == Some("p"));
                if paragraph != owner && !text.is_empty() && !text.ends_with('\n') {
                    text.push('\n');
                }
                paragraph = owner;
                match word_name(node) {
                    Some("t") => text.push_str(node.text().unwrap_or_default()),
                    Some("tab" | "ptab") => text.push('\t'),
                    Some("br" | "cr") => text.push('\n'),
                    Some("noBreakHyphen") => text.push('‑'),
                    _ => unreachable!(),
                }
            }
            _ => {}
        }
    }
    text.trim_end_matches('\n').to_owned()
}

fn layout_table(root: Node<'_, '_>) -> bool {
    root.descendants()
        .filter(|node| word_name(*node) == Some("tr"))
        .any(|row| {
            row.children()
                .filter(|node| word_name(*node) == Some("tc"))
                .filter(|cell| {
                    cell.descendants().any(|node| {
                        word_name(node) == Some("t")
                            && node.text().is_some_and(|value| !value.trim().is_empty())
                    })
                })
                .take(2)
                .count()
                == 2
        })
}

fn read_xml(entry: impl Read) -> Result<String, Box<dyn Error>> {
    let mut bytes = Vec::new();
    entry.take(XML_LIMIT + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > XML_LIMIT {
        return Err("DOCX XML part exceeds 16 MiB".into());
    }
    if let [0xff, 0xfe, rest @ ..] | [0xfe, 0xff, rest @ ..] = bytes.as_slice() {
        let (units, remainder) = rest.as_chunks::<2>();
        if !remainder.is_empty() {
            return Err("invalid UTF-16 DOCX XML part".into());
        }
        let units: Vec<_> = units
            .iter()
            .map(|&pair| {
                if bytes[0] == 0xff {
                    u16::from_le_bytes(pair)
                } else {
                    u16::from_be_bytes(pair)
                }
            })
            .collect();
        return Ok(String::from_utf16(&units)?);
    }
    Ok(String::from_utf8(bytes)?)
}

pub fn read(path: &str) -> Result<Resume, Box<dyn Error>> {
    let mut archive = zip::ZipArchive::new(File::open(path)?)?;
    let mut parts: Vec<_> = archive
        .file_names()
        .filter_map(|name| {
            let part = name.strip_prefix("word/")?;
            ((!part.contains('/')
                && part.ends_with(".xml")
                && (part.starts_with("header") || part.starts_with("footer")))
                || (part.starts_with("media/") && !part.ends_with('/')))
            .then(|| name.to_owned())
        })
        .collect();
    parts.sort_unstable();

    let xml = read_xml(archive.by_name("word/document.xml")?)?;
    let document = Document::parse(&xml)?;
    let root = document.root_element();
    let body = root
        .children()
        .find(|node| word_name(*node) == Some("body"))
        .filter(|_| word_name(root) == Some("document"))
        .ok_or("word/document.xml is missing a Word document body")?;
    let has_table = layout_table(body);
    let has_box = body
        .descendants()
        .any(|node| word_name(node) == Some("txbxContent"));

    let body = text(body);
    let mut headers = Vec::new();
    let mut footers = Vec::new();
    let mut images = Vec::new();
    for name in parts {
        let entry = archive.by_name(&name)?;
        if name.starts_with("word/media/") {
            images.push(EmbeddedImage {
                path: name,
                size_bytes: entry.size(),
            });
            continue;
        }
        let xml = read_xml(entry)?;
        let part = Document::parse(&xml)?;
        let value = text(part.root_element());
        if name.starts_with("word/header") {
            headers.push(value);
        } else {
            footers.push(value);
        }
    }
    let headers = headers.join("\n");
    let footers = footers.join("\n");
    let combined = [&headers, &body, &footers]
        .into_iter()
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join("\n");
    let mut findings = Vec::new();
    if combined.trim().is_empty() {
        findings.push(finding(
            "empty_text_layer",
            "The DOCX has no selectable text.",
            "Replace images of text with editable Word paragraphs.",
        ));
    }
    if has_table {
        findings.push(finding(
            "docx_layout_table",
            "A DOCX table places text in adjacent cells.",
            "Move resume content into single-column paragraphs.",
        ));
    }
    if has_box {
        findings.push(finding(
            "docx_text_box",
            "The DOCX contains text boxes that some parsers skip or reorder.",
            "Move text box contents into ordinary body paragraphs.",
        ));
    }
    if peripheral_contact(&body, &format!("{headers}\n{footers}")) {
        findings.push(finding(
            "header_footer_contact",
            "Contact details appear only in a Word header or footer.",
            "Move contact details into the main body near the top.",
        ));
    }
    Ok(Resume {
        text: combined,
        binary_layout: Some(findings),
        embedded_images: images,
        ..Resume::default()
    })
}
