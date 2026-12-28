use crate::lyrics::Lines;
use pinyin::ToPinyin;
include!("mandarin_phrases.rs");

fn kana(c: char) -> bool {
    matches!(c, 'ぁ'..='ゖ' | 'ァ'..='ヺ' | 'ｦ'..='ﾝ' | 'ゝ' | 'ゞ' | 'ヽ' | 'ヾ')
}
fn hangul(c: char) -> bool {
    matches!(c, '가'..='힣')
}
fn han(c: char) -> bool {
    matches!(c, '㐀'..='鿿' | '々' | '〇' | '豈'..='﫿' | '\u{20000}'..='\u{323af}')
}

// Keep source byte boundaries even when a character has a different sound
// inside a word (乐 in 音乐). Do the lookup once, not for each animation frame.
fn mandarin(text: &str, points: &[(usize, i64)]) -> Guide {
    let mut out = String::from("(");
    let mut offsets = vec![0; text.len() + 1];
    let mut phrase = "".split_whitespace();
    let mut last_han = false;
    for (at, ch) in text.char_indices() {
        let chinese = han(ch);
        if (chinese && out.len() > 1 && (last_han || out.ends_with(char::is_alphanumeric))) || (last_han && !chinese && ch.is_alphanumeric()) {
            out.push(' ');
        }
        offsets[at] = out.len();
        if chinese {
            let tone = phrase.next().or_else(|| {
                // Phrases in the table contain only three-byte Han characters.
                for len in (2..=5).rev() {
                    let Some(prefix) = text[at..].get(..len * 3) else { continue };
                    if let Ok(i) = PHRASES.binary_search_by_key(&prefix, |v| v.0) {
                        phrase = PHRASES[i].1.split_whitespace();
                        return phrase.next();
                    }
                }
                ch.to_pinyin().map(|p| p.with_tone())
            });
            if let Some(py) = tone {
                out.push_str(py);
            } else {
                out.push(ch);
            }
        } else {
            out.push(ch);
        }
        last_han = chinese;
    }
    offsets[text.len()] = out.len();
    let spans = points
        .windows(2)
        .filter_map(|p| {
            let (a, b) = (p[0].0, p[1].0);
            if !text.is_char_boundary(a) || !text.is_char_boundary(b) || a >= b {
                return None;
            }
            Some((a, offsets[a], offsets[b]))
        })
        .collect();
    out.push(')');
    Guide { text: out, spans }
}

fn reading(text: &str, japanese: bool) -> String {
    if text.len() > 2048 || !text.chars().any(|c| hangul(c) || kana(c) || (japanese && han(c))) {
        return String::new();
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let kind = |c| {
            if hangul(c) {
                1
            } else if kana(c) || (japanese && han(c)) {
                2
            } else {
                0
            }
        };
        let k = kind(first);
        let n = rest.find(|c| kind(c) != k).unwrap_or(rest.len());
        let (part, next) = rest.split_at(n);
        match k {
            1 => out.push_str(&korean_romanize::convert(part)),
            2 => out.push_str(&kakasi::convert(part).romaji),
            _ => out.push_str(part),
        }
        rest = next;
    }
    if out == text {
        String::new()
    } else {
        format!("({})", out.trim())
    }
}

#[derive(Default)]
pub struct Guide {
    text: String,
    spans: Vec<(usize, usize, usize)>,
}
impl std::ops::Deref for Guide {
    type Target = str;
    fn deref(&self) -> &str {
        &self.text
    }
}
impl Guide {
    pub fn span(&self, offset: usize) -> Option<(usize, usize)> {
        let i = self.spans.binary_search_by_key(&offset, |v| v.0).ok()?;
        let (_, a, b) = self.spans[i];
        Some((a, b))
    }
}

// Keep the full contextual reading. Match independently readable fragments
// as anchors, sharing a highlight where several cues form one compound.
fn align(source: &str, text: String, points: &[(usize, i64)], jp: bool) -> Guide {
    let mut spans = Vec::new();
    if text.is_empty() || points.len() < 2 {
        return Guide { text, spans };
    }
    let inner = &text[1..text.len() - 1];
    let normalize = |s: &str| s.chars().filter(|c| !c.is_whitespace()).map(|c| c.to_ascii_lowercase()).collect::<String>();
    let flat = normalize(inner);
    let mut coords: Vec<_> = inner.char_indices().filter(|(_, c)| !c.is_whitespace()).map(|(i, _)| i + 1).collect();
    coords.push(text.len() - 1);
    let mut anchors = vec![(0, 0)];
    let mut cursor = 0;
    for (i, w) in points.windows(2).enumerate() {
        let Some(part) = source.get(w[0].0..w[1].0) else { continue };
        let roman = reading(part, jp);
        let key = normalize(if roman.is_empty() { part } else { &roman[1..roman.len() - 1] });
        if key.is_empty() {
            continue;
        }
        let Some(skip) = flat[cursor..].find(&key) else { continue };
        if skip > 24 || (skip > 0 && key.len() < 2) {
            continue;
        }
        let start = cursor + skip;
        let pos = flat[..start].chars().count();
        let (prev, at) = *anchors.last().unwrap();
        if i > prev && pos > at {
            anchors.push((i, pos));
        }
        cursor = start + key.len();
    }
    anchors.push((points.len() - 1, coords.len() - 1));
    for pair in anchors.windows(2) {
        let (first, a) = pair[0];
        let (last, b) = pair[1];
        for point in &points[first..last] {
            spans.push((point.0, coords[a], coords[b]));
        }
    }
    Guide { text, spans }
}

pub fn guides(lines: &Lines, enabled: bool) -> Vec<Guide> {
    if !enabled {
        return vec![];
    }
    // Kana distinguishes Japanese lyrics from Chinese written in Han alone.
    let jp = lines.iter().any(|v| v.1.chars().any(kana));
    if !jp && !lines.iter().any(|v| v.1.chars().any(|c| han(c) || hangul(c))) {
        return vec![];
    }
    let mut memo = std::collections::HashMap::new();
    let mut budget = 64000usize;
    let result: Vec<Guide> = lines
        .iter()
        .map(|v| {
            if v.1.len() > budget {
                return Guide::default();
            }
            budget -= v.1.len();
            if !jp && v.1.len() <= 2048 && v.1.chars().any(han) && !v.1.chars().any(hangul) {
                return mandarin(&v.1, &v.2);
            }
            align(&v.1, memo.entry(v.1.as_str()).or_insert_with(|| reading(&v.1, jp)).clone(), &v.2, jp)
        })
        .collect();
    if result.iter().all(|v| v.is_empty()) {
        vec![]
    } else {
        result
    }
}

#[test]
fn pinyin_timing_and_language() {
    assert!(PHRASES.windows(2).all(|p| p[0].0 < p[1].0));
    assert!(PHRASES.iter().all(|p| p.0.chars().count() == p.1.split_whitespace().count()));
    let lines = crate::lyrics::parse("[00:01.00]<00:01.00>你<00:01.50>好<00:02.00>音<00:02.40>乐\n[00:03.00]你好，世界！\n[00:05.00]Music音樂\n[00:06.00]Hello");
    let g = guides(&lines, true);
    assert_eq!(&*g[0], "(nǐ hǎo yīn yuè)");
    for (off, syl) in [(0, "nǐ"), (3, "hǎo"), (6, "yīn"), (9, "yuè")] {
        let (a, b) = g[0].span(off).unwrap();
        assert_eq!(g[0][a..b].trim(), syl);
    }
    assert_eq!(&*g[1], "(nǐ hǎo，shì jiè！)");
    assert_eq!(&*g[2], "(Music yīn yuè)");
    assert!(g[3].is_empty());
    assert!(guides(&lines, false).is_empty());
    let jp = crate::lyrics::parse("[00:01.00]世界\n[00:02.00]ありがとう");
    assert_eq!(&*guides(&jp, true)[0], "(sekai)");
}

#[test]
fn synced_readings() {
    for (s, words) in [("안녕 우리", ["annyeong", "uri"]), ("不思議な目", ["fushigi na", "me"])] {
        let cut = if s.starts_with('안') { "안녕 ".len() } else { "不思議な".len() };
        let g = align(s, reading(s, true), &[(0, 0), (cut, 500), (s.len(), 900)], true);
        for (pos, word) in [0, cut].into_iter().zip(words) {
            let (a, b) = g.span(pos).unwrap();
            assert_eq!(g[a..b].trim(), word);
        }
    }
}
#[test]
fn pronunciation() {
    assert_eq!(reading("안녕 baby", false), "(annyeong baby)");
    assert_eq!(reading("ありがとう", true), "(arigatou)");
    assert_eq!(reading("世界", true), "(sekai)");
    assert_eq!(reading("世界", false), "");
    assert_eq!(reading("Only English", true), "");
    assert!(guides(&crate::lyrics::parse("[00:00]안녕"), false).is_empty());
}
