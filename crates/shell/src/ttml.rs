use crate::lyrics::Lines;

fn ms(s: &str) -> Option<i64> {
    let mut t = 0.;
    for field in s.trim_end_matches('s').split(':') {
        t = t * 60. + field.parse::<f64>().ok()?;
    }
    (0.0..86400.).contains(&t).then(|| (t * 1000.).round() as i64)
}

pub fn decode(data: &[u8], seconds: f64) -> Option<Lines> {
    let json: serde_json::Value = serde_json::from_slice(data).ok()?;
    let doc = roxmltree::Document::parse_with_options(json["ttml"].as_str()?, roxmltree::ParsingOptions { nodes_limit: 50000, ..Default::default() }).ok()?;
    let mut lines = Vec::new();
    let mut timed = false;
    for p in doc.descendants().filter(|n| n.has_tag_name("p") && n.ancestors().any(|a| a.has_tag_name("body"))) {
        let mut text = String::new();
        let mut points = Vec::new();
        let mut start = 0;
        let mut end = 0;
        for n in p.children() {
            if n.is_text() {
                if !text.is_empty() && n.text()?.chars().all(char::is_whitespace) {
                    text.push(' ');
                }
                continue;
            }
            if !n.has_tag_name("span") || n.attributes().any(|a| a.name() == "role") {
                continue;
            }
            let Some(value) = n.text() else { continue };
            if value.trim().is_empty() {
                text.push(' ');
                continue;
            }
            let at = ms(n.attribute("begin")?)?;
            end = ms(n.attribute("end")?)?;
            if points.is_empty() {
                start = at;
            }
            if end <= at || end > (seconds * 1000.) as i64 + 2000 || points.last().is_some_and(|&(_, prev)| at - start < prev) {
                return None;
            }
            points.push((text.len(), at - start));
            text.push_str(value);
            if text.len() > 4096 || points.len() > 512 {
                return None;
            }
        }
        if points.is_empty() {
            if p.text().is_some_and(|s| !s.trim().is_empty()) {
                return None;
            }
            continue;
        }
        timed |= points.len() > 1;
        text.truncate(text.trim_end().len());
        points.push((text.len(), end - start));
        lines.push((start, text, points));
    }
    lines.sort_by_key(|l| l.0);
    (timed && !lines.is_empty()).then_some(lines)
}

#[test]
fn syllables() {
    let input = serde_json::json!({"ttml":r#"<tt><body><p><span begin="0:01.100" end="1.5">A</span> <span begin="1.5s" end="2">猫</span></p></body></tt>"#}).to_string();
    assert_eq!(decode(input.as_bytes(), 3.).unwrap()[0], (1100, "A 猫".into(), vec![(0, 0), (2, 400), (5, 900)]));
    assert!(decode(b"{}", 3.).is_none());
}
