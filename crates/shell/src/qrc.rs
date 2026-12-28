use crate::lyrics::Lines;

fn pair(s: &str) -> Option<(i64, i64)> {
    let (a, b) = s.split_once(',')?;
    let a = a.parse().ok()?;
    let b = b.parse().ok()?;
    ((0..86400000).contains(&a) && (1..86400000).contains(&b)).then_some((a, b))
}
pub fn decode(data: &[u8], seconds: f64) -> Option<Lines> {
    let json: serde_json::Value = serde_json::from_slice(data).ok()?;
    // QRC may contain unescaped quotes inside the lyric attribute.
    let raw = json["lyrics"].as_str()?;
    let (_, payload) = raw.split_once("LyricContent=\"")?;
    let (body, _) = payload.rsplit_once("\"/>")?;
    let body = body.replace("&quot;", "\"").replace("&apos;", "'").replace("&lt;", "<").replace("&gt;", ">").replace("&amp;", "&");
    let mut lines = Vec::new();
    let mut timed = 0;
    for row in body.split('[').skip(1) {
        let Some((header, line)) = row.split_once(']') else { continue };
        let Some((base, _)) = pair(header) else { continue };
        let mut text = String::new();
        let mut pts = Vec::new();
        let mut end = 0;
        let mut offset = 0;
        for (i, _) in line.match_indices(')') {
            if i - offset > 4096 {
                return None;
            }
            let Some((part, tag)) = line[offset..i].rsplit_once('(') else { continue };
            let Some((at, len)) = pair(tag) else { continue };
            offset = i + 1;
            if at < base || at + len > (seconds * 1000.) as i64 + 2000 || pts.last().is_some_and(|&(_, prev)| at - base < prev) {
                return None;
            }
            if !part.trim().is_empty() {
                pts.push((text.len(), at - base));
                end = at + len;
            }
            text.push_str(part);
            if text.len() > 4096 || pts.len() > 512 {
                return None;
            }
        }
        if pts.is_empty() || (base == 0 && text.contains(" - ")) {
            continue;
        }
        if pts.len() > 1 {
            timed += 1;
        }
        text.truncate(text.trim_end().len());
        pts.push((text.len(), end - base));
        lines.push((base, text, pts));
        if lines.len() > 12000 {
            return None;
        }
    }
    lines.sort_by_key(|v| v.0);
    (timed > 0).then_some(lines)
}
#[test]
fn qrc_marks() {
    let data = serde_json::json!({"lyrics":r#"<a LyricContent="[100,800]sí (100,400)yo(500,400)"/>"#}).to_string();
    assert_eq!(decode(data.as_bytes(), 2.).unwrap()[0].2, vec![(0, 0), (4, 400), (6, 800)]);
    assert!(decode(b"{}", 2.).is_none());
}
