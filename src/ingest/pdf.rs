use super::{finding, peripheral_contact, Resume};
use lopdf::{content::Content, Document, Object, ObjectId};
use std::collections::BTreeMap;

const CONTENT_LIMIT: usize = 32 * 1024 * 1024;
type Matrix = [f32; 6];
const IDENTITY: Matrix = [1., 0., 0., 1., 0., 0.];

fn multiply([a, b, c, d, x, y]: Matrix, [e, f, g, h, u, v]: Matrix) -> Matrix {
    [
        a * e + c * f,
        b * e + d * f,
        a * g + c * h,
        b * g + d * h,
        a * u + c * v + x,
        b * u + d * v + y,
    ]
}

fn number(object: &Object) -> f32 {
    object.as_float().unwrap_or_default()
}

fn matrix(args: &[Object]) -> Option<Matrix> {
    let args: &[Object; 6] = args.try_into().ok()?;
    Some(args.each_ref().map(number))
}

fn translate(matrix: &mut Matrix, x: f32, y: f32) {
    *matrix = multiply(*matrix, [1., 0., 0., 1., x, y]);
}

struct Span {
    text: String,
    x: f32,
    y: f32,
    end: f32,
}

fn spans(doc: &Document, page: ObjectId) -> lopdf::Result<Vec<Span>> {
    let fonts = doc.get_page_fonts(page)?;
    let mut encodings = BTreeMap::new();
    let content = doc.get_page_content_with_limit(page, CONTENT_LIMIT)?;
    let mut spans = Vec::new();
    let mut graphics = IDENTITY;
    let mut stack = Vec::new();
    let mut line = IDENTITY;
    let mut text = IDENTITY;
    let mut leading = 0.;
    let mut font = &[][..];
    let mut size = 12.;
    let mut scale = 1.;
    let mut spacing = 0.;
    let mut word_spacing = 0.;
    for op in &Content::decode(&content)?.operations {
        let args = op.operands.as_slice();
        match (op.operator.as_str(), args) {
            ("q", _) => stack.push((graphics, leading, font, size, scale, spacing, word_spacing)),
            ("Q", _) => {
                if let Some(saved) = stack.pop() {
                    (graphics, leading, font, size, scale, spacing, word_spacing) = saved;
                }
            }
            ("cm", _) => {
                if let Some(transform) = matrix(args) {
                    graphics = multiply(graphics, transform);
                }
            }
            ("BT", _) => {
                line = IDENTITY;
                text = line;
            }
            ("Tf", [name, points]) => {
                font = name.as_name().unwrap_or_default();
                size = number(points);
            }
            ("TL", [value]) => leading = number(value),
            ("Tz", [value]) => scale = number(value) / 100.,
            ("Tc", [value]) => spacing = number(value),
            ("Tw", [value]) => word_spacing = number(value),
            ("Tm", _) => {
                if let Some(transform) = matrix(args) {
                    line = transform;
                    text = line;
                }
            }
            ("Td" | "TD", [x, y]) => {
                if op.operator == "TD" {
                    leading = -number(y);
                }
                translate(&mut line, number(x), number(y));
                text = line;
            }
            _ => {}
        }
        if matches!(op.operator.as_str(), "T*" | "'" | "\"") {
            translate(&mut line, 0., -leading);
            text = line;
        }
        let pieces = match (op.operator.as_str(), args) {
            ("Tj" | "'", [value]) => std::slice::from_ref(value),
            ("\"", [word, character, value]) => {
                word_spacing = number(word);
                spacing = number(character);
                std::slice::from_ref(value)
            }
            ("TJ", [Object::Array(values)]) => values.as_slice(),
            _ => continue,
        };
        if !encodings.contains_key(font) {
            let encoding = fonts
                .get(font)
                .map(|dict| dict.get_font_encoding_with_limit(doc, CONTENT_LIMIT))
                .transpose()?;
            encodings.insert(font, encoding);
        }
        let origin = multiply(graphics, text);
        let mut decoded = String::new();
        for piece in pieces {
            if let Ok(bytes) = piece.as_str() {
                let value = match &encodings[font] {
                    Some(encoding) => Document::decode_text(encoding, bytes)
                        .unwrap_or_else(|_| "�".repeat(bytes.len())),
                    None => String::from_utf8_lossy(bytes).into_owned(),
                };
                // ponytail: approximate advances for fonts without a width table.
                let widths = fonts.get(font).and_then(|dict| {
                    let first = dict.get(b"FirstChar").ok()?.as_i64().ok()?;
                    let widths = dict.get_deref(b"Widths", doc).ok()?.as_array().ok()?;
                    Some((first, widths))
                });
                let width = match widths {
                    Some((first, widths)) => bytes
                        .iter()
                        .map(|byte| {
                            usize::try_from(i64::from(*byte) - first)
                                .ok()
                                .and_then(|index| widths.get(index))
                                .map_or(0.5, |width| number(width) / 1000.)
                        })
                        .sum::<f32>(),
                    None => value.chars().count() as f32 * 0.5,
                };
                let advance = width * size
                    + spacing * value.chars().count() as f32
                    + word_spacing * value.matches(' ').count() as f32;
                translate(&mut text, advance * scale, 0.);
                decoded.push_str(&value);
            } else if let Ok(adjustment) = piece.as_float() {
                let gap = -adjustment * size * scale / 1000.;
                translate(&mut text, gap, 0.);
                if gap > size * 0.25
                    && !decoded.ends_with(char::is_whitespace)
                    && !decoded.is_empty()
                {
                    decoded.push(' ');
                }
            }
        }
        if !decoded.is_empty() {
            spans.push(Span {
                text: decoded,
                x: origin[4],
                y: origin[5],
                end: multiply(graphics, text)[4],
            });
        }
    }
    Ok(spans)
}

fn page_box(doc: &Document, mut page: ObjectId) -> [f32; 4] {
    for _ in 0..64 {
        let Ok(dictionary) = doc.get_dictionary(page) else {
            break;
        };
        let bounds = dictionary
            .get_deref(b"CropBox", doc)
            .or_else(|_| dictionary.get_deref(b"MediaBox", doc));
        if let Ok(bounds) = bounds.and_then(Object::as_array) {
            if let Ok(bounds) = <&[Object; 4]>::try_from(bounds.as_slice()) {
                return bounds.each_ref().map(number);
            }
        }
        let Ok(parent) = dictionary.get(b"Parent").and_then(Object::as_reference) else {
            break;
        };
        page = parent;
    }
    [0., 0., 612., 792.]
}

fn linear_text<'a>(spans: impl IntoIterator<Item = &'a Span>) -> String {
    let mut text = String::new();
    let mut previous: Option<&Span> = None;
    for span in spans {
        if let Some(prev) = previous {
            if (prev.y - span.y).abs() > 2. || span.x < prev.x - 2. || span.x - prev.end > 24. {
                text.push('\n');
            } else if span.x - prev.end > 2. && !text.ends_with(char::is_whitespace) {
                text.push(' ');
            }
        }
        text.push_str(&span.text);
        previous = Some(span);
    }
    text
}

fn layout(spans: &[&Span], width: f32) -> (bool, bool) {
    // ponytail: cluster horizontal starts of text runs, with no visual reconstruction.
    let mut starts: Vec<_> = spans
        .iter()
        .filter(|span| !span.text.trim().is_empty())
        .copied()
        .collect();
    starts.sort_by(|a, b| a.x.total_cmp(&b.x));
    let mut clusters: Vec<Vec<&Span>> = Vec::new();
    for span in starts {
        match clusters.last_mut() {
            Some(group) if span.x - group[0].x <= 12. => group.push(span),
            _ => clusters.push(vec![span]),
        }
    }
    let range = |group: &[&Span]| {
        group
            .iter()
            .map(|span| span.y)
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), y| {
                (lo.min(y), hi.max(y))
            })
    };
    let mut columns = false;
    let mut fragments = false;
    for (index, left) in clusters
        .iter()
        .enumerate()
        .filter(|(_, group)| group.len() >= 2)
    {
        let (lo, hi) = range(left);
        for right in clusters
            .iter()
            .skip(index + 1)
            .filter(|group| group.len() >= 2)
        {
            let separation = right[0].x - left[0].x;
            let (right_lo, right_hi) = range(right);
            if hi.min(right_hi) - lo.max(right_lo) < 8. {
                continue;
            }
            let separated_runs = left
                .iter()
                .filter(|span| span.end + 8. < right[0].x)
                .count();
            if separated_runs >= 2 && separation >= width * 0.18 {
                columns = true;
            }
            if separated_runs >= 2
                && separation >= 24.
                && (separation < width * 0.18 || clusters.len() >= 3)
            {
                fragments = true;
            }
        }
    }
    (columns, fragments)
}

pub fn read(path: &str) -> lopdf::Result<Resume> {
    let doc = Document::load(path)?;
    let pages = doc.get_pages();
    let mut text = Vec::new();
    let mut body = Vec::new();
    let mut periphery = Vec::new();
    let mut columns = false;
    let mut fragments = false;
    for page in pages.values() {
        let spans = spans(&doc, *page)?;
        let [left, bottom, right, top] = page_box(&doc, *page);
        let margin = (top - bottom) * 0.08;
        let (outer, inner): (Vec<_>, Vec<_>) = spans
            .iter()
            .partition(|span| span.y <= bottom + margin || span.y >= top - margin);
        let (page_columns, page_fragments) = layout(&inner, right - left);
        columns |= page_columns;
        fragments |= page_fragments;
        text.push(linear_text(&spans));
        body.push(linear_text(inner));
        periphery.push(linear_text(outer));
    }
    let text = text.join("\n");
    let mut findings = Vec::new();
    if text.trim().is_empty() {
        findings.push(finding(
            "empty_text_layer",
            "The PDF has no selectable text.",
            "Export a text-based PDF or run OCR before submission.",
        ));
    }
    if columns {
        findings.push(finding(
            "pdf_multi_column",
            "Text runs form parallel columns on the same page.",
            "Move the content into a single column.",
        ));
    }
    if fragments {
        findings.push(finding(
            "pdf_fragmented_layout",
            "Separated text runs suggest fragmented table cells or text boxes.",
            "Place related fields together in ordinary paragraphs.",
        ));
    }
    if text.chars().any(|ch| matches!(ch, '\u{fffd}' | '\u{e000}'..='\u{f8ff}' | '\u{f0000}'..='\u{ffffd}' | '\u{100000}'..='\u{10fffd}') || (ch.is_control() && !ch.is_whitespace())) {
        findings.push(finding("pdf_broken_unicode", "The PDF text contains replacement, control, or private-use characters.", "Replace icon fonts with plain text and export with Unicode font mappings."));
    }
    if peripheral_contact(&body.join("\n"), &periphery.join("\n")) {
        findings.push(finding(
            "header_footer_contact",
            "Contact details appear only at the page margins.",
            "Move contact details into the main body near the top.",
        ));
    }
    if pages.len() > 2 {
        findings.push(finding(
            "pdf_excessive_pages",
            format!("The PDF is {} pages long.", pages.len()),
            "Condense the Resume to two pages if practical.",
        ));
    }
    Ok(Resume {
        text,
        binary_layout: Some(findings),
        page_count: Some(pages.len()),
        ..Resume::default()
    })
}
