//! Local LRC first. Optional Spotify-only lyrics lookup, kept in memory.
use crate::jobs::{Link, Msg};
use std::io::Read;
use std::os::windows::fs::{MetadataExt, OpenOptionsExt};
use std::path::PathBuf;

// Each cue is a byte boundary in the UTF-8 line and a time relative to its start.
pub type Lines = Vec<(i64, String, Vec<(usize, i64)>)>;
#[derive(Debug, PartialEq)]
pub struct Word {
    pub left: usize,
    pub right: usize,
    pub phase: f32,
}
fn beats(word: &str) -> i64 {
    let mut vowel = false;
    let mut groups = 0;
    let mut letters = 0;
    for c in word.chars() {
        let v = "aeiouáéíóúüAEIOUÁÉÍÓÚÜ".contains(c);
        if v && !vowel {
            groups += 1;
        }
        vowel = v;
        if c.is_alphanumeric() {
            letters += 1;
        }
    }
    5 + groups.max(1) * 5 + letters.min(14) + if word.ends_with([',', ';', '!', '?', ':', '.']) { 4 } else { 0 }
}
fn cues(text: &str, raw: &[(usize, i64)], first: i64, duration: i64) -> Vec<(usize, i64)> {
    let mut out = Vec::new();
    let mut weight = 0;
    // Honor inline time tags even without a space. Split unsegmented East Asian
    // text at character boundaries, leaving combining marks and small kana attached.
    let east = |c: char| matches!(c as u32,0x3041..=0x3096 | 0x30a1..=0x30fa | 0x3400..=0x9fff | 0xac00..=0xd7a3);
    let mut starts = Vec::new();
    let mut previous = ' ';
    for (at, c) in text.char_indices() {
        let attached = "ゃゅょぁぃぅぇぉャュョァィゥェォー".contains(c);
        if !c.is_whitespace() && (previous.is_whitespace() || raw.iter().any(|x| x.0 == at) || (!attached && (east(c) || east(previous) && c.is_ascii_alphanumeric()))) {
            starts.push(at);
        }
        previous = c;
    }
    for (j, &pos) in starts.iter().enumerate() {
        let end = starts.get(j + 1).copied().unwrap_or(text.len());
        let part = text[pos..end].trim_end();
        out.push((pos, weight));
        weight += if part.chars().next().is_some_and(east) { 8 } else { beats(part) };
    }
    if out.is_empty() {
        return out;
    }
    let mut anchors = vec![(0, 0)];
    for &(at, ms) in raw {
        if at > text.len() || !text.is_char_boundary(at) {
            continue;
        }
        let i = out.partition_point(|x| x.0 < at);
        let t = ms - first;
        if t < 0 || t > duration || (i == out.len() && at != text.len()) {
            continue;
        }
        let &(last, prev) = anchors.last().unwrap();
        if t < prev || i < last {
            continue;
        }
        if i == last {
            anchors.last_mut().unwrap().1 = t;
        } else if t > prev {
            anchors.push((i, t))
        }
    }
    let &(last, prev) = anchors.last().unwrap();
    if last < out.len() {
        let cap = if duration <= 6500 { duration } else { prev + ((weight - out[last].1) * 58).clamp(2200, 15000) };
        anchors.push((out.len(), duration.min(cap).max(prev + 1)));
    }
    for pair in anchors.windows(2) {
        let ((a, ta), (b, tb)) = (pair[0], pair[1]);
        let start = out[a].1;
        let total = out.get(b).map_or(weight, |v| v.1) - start;
        for entry in &mut out[a..b] {
            entry.1 = ta + (tb - ta) * (entry.1 - start) / total;
        }
    }
    out.push((text.len(), anchors.last().unwrap().1));
    out
}
#[derive(Default)]
pub struct Lyrics {
    pub lines: Lines,
    pub guides: Vec<crate::reading::Guide>,
    pub others: Vec<Lines>,
    pub version: usize,
    pub expanded: bool,
    pub shift: i64,
    pub loading: bool,
    pub status: &'static str,
    pub key: String,
}
impl Lyrics {
    // Blend overlapping transitions without delaying the clock used by word().
    pub fn scroll_position(&self, now:f64)->f32 {
        let t=now*1000.+self.shift as f64;
        let transitions=self.lines.get(1..).unwrap_or_default();
        let done=transitions.partition_point(|v| v.0 as f64 <= t-720.);
        let mut pos=done as f64;
        for (at,_,_) in &transitions[done..] {
            let x=(t-*at as f64+480.)/1200.;
            if x<=0. {break}
            pos+=x*x*(3.-2.*x);
        }
        pos as f32
    }
    pub fn current(&self, seconds: f64) -> Option<usize> {
        self.lines.partition_point(|(ms, _, _)| *ms <= (seconds * 1000.).round() as i64 + self.shift).checked_sub(1)
    }
    pub fn word(&self, i: usize, now: f64) -> Option<Word> {
        let (ms, _, points) = self.lines.get(i)?;
        let time = (now * 1000.).round() as i64 + self.shift - ms;
        let j = points.partition_point(|v| v.1 <= time).checked_sub(1)?.min(points.len().saturating_sub(2));
        let (left, start) = points[j];
        let (right, end) = *points.get(j + 1)?;
        Some(Word { left, right, phase: ((time - start) as f32 / (end - start).max(1) as f32).clamp(0., 1.) })
    }
    pub fn active(&self, seconds: f64) -> Option<&str> {
        self.current(seconds).map(|i| self.lines[i].1.as_str()).filter(|s| !s.is_empty())
    }
}
pub fn folder() -> PathBuf {
    smooth_platform::util::data_dir().join("Lyrics")
}
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
pub fn filename(artist: &str, title: &str) -> String {
    let clean = |s: &str| s.chars().filter(|c| !c.is_control() && !r#"<>:"/\|?*"#.contains(*c)).collect::<String>().trim_matches([' ', '.']).to_string();
    let (a, t) = (clean(artist), clean(title));
    if a.is_empty() {
        format!("{t}.lrc")
    } else {
        format!("{a} - {t}.lrc")
    }
}
fn stamp(s: &str) -> Option<i64> {
    let (min, sec) = s.split_once(':')?;
    let (sec, frac) = sec.split_once(['.', ',']).unwrap_or((sec, ""));
    if min.len() > 5 || sec.len() > 2 || ![min, sec, frac].iter().all(|v| v.bytes().all(|c| c.is_ascii_digit())) {
        return None;
    }
    let sec = sec.parse::<i64>().ok()?;
    if sec >= 60 {
        return None;
    }
    let ms = frac.bytes().take(3).zip([100, 10, 1]).map(|(c, f)| (c - b'0') as i64 * f).sum::<i64>();
    Some(min.parse::<i64>().ok()? * 60000 + sec * 1000 + ms)
}
pub fn parse(text: &str) -> Lines {
    let mut out = Vec::new();
    let mut offset = 0i64;
    for line in text.trim_start_matches('\u{feff}').lines().take(12000) {
        let mut tail = line.trim();
        let mut tags = Vec::new();
        while let Some((tag, next)) = tail.strip_prefix('[').and_then(|s| s.split_once(']')) {
            if let Some(t) = stamp(tag) {
                tags.push(t)
            } else if let Some(v) = tag.strip_prefix("offset:") {
                offset = v.trim().parse::<i64>().unwrap_or(0).clamp(-60000, 60000)
            } else {
                break;
            }
            tail = next.trim_start();
            if tags.len() >= 64 {
                break;
            }
        }
        if tags.is_empty() {
            continue;
        }
        let mut words = String::new();
        let mut raw = Vec::new();
        while let Some((a, b)) = tail.split_once('<') {
            words.push_str(a);
            if let Some((time, rest)) = b.split_once('>').filter(|(t, _)| stamp(t).is_some()) {
                if raw.len() < 400 {
                    raw.push((words.len(), stamp(time).unwrap()));
                }
                tail = rest
            } else {
                words.push('<');
                tail = b
            }
        }
        words.push_str(tail);
        let trim = words.len() - words.trim_start().len();
        let words = words.trim().chars().take(400).collect::<String>();
        for p in &mut raw {
            p.0 = p.0.saturating_sub(trim);
            p.1 -= tags[0];
        }
        for ms in tags {
            if out.len() < 12000 {
                out.push((ms, words.clone(), raw.clone()))
            }
        }
    }
    for (ms, _, _) in &mut out {
        *ms -= offset
    }
    out.sort_by_key(|x| x.0);
    for i in 0..out.len() {
        let duration = out.get(i + 1).map_or(5200, |l| l.0 - out[i].0).max(1);
        let (_, text, raw) = &mut out[i];
        if !raw.is_empty() { *raw = cues(text, raw, 0, duration); }
    }
    out
}
fn read(dir: &std::path::Path, artist: &str, title: &str) -> Result<Lines, &'static str> {
    let problem = "Cannot read local lyrics";
    let safe = |m: &std::fs::Metadata| m.file_attributes() & 0x1400 == 0;
    if !dir.symlink_metadata().is_ok_and(|m| m.is_dir() && safe(&m)) {
        return Err(problem);
    }
    let (a, t) = (norm(artist), norm(title));
    if t.is_empty() {
        return Err("Missing track title");
    }
    let forward = format!("{a}{t}");
    let reverse = format!("{t}{a}");
    let mut best = None;
    let mut score = 0;
    let mut tie = false;
    for entry in dir.read_dir().map_err(|_| problem)?.take(20000).flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.to_ascii_lowercase().ends_with(".lrc") {
            continue;
        }
        let stem = norm(&name[..name.len() - 4]);
        let rank = if stem == forward {
            3
        } else if stem == reverse {
            2
        } else if stem == t {
            1
        } else {
            continue;
        };
        if rank > score {
            best = Some(entry.path());
            score = rank;
            tie = false
        } else if rank == score {
            tie = true
        }
    }
    if tie {
        return Err("Multiple matching LRC files");
    }
    let path = best.ok_or("Add a local .lrc file")?;
    let file = std::fs::OpenOptions::new().read(true).custom_flags(0x00200000).open(path).map_err(|_| problem)?;
    let info = file.metadata().map_err(|_| problem)?;
    if !info.is_file() || !safe(&info) || info.len() > 1048576 {
        return Err(problem);
    }
    let mut text = String::new();
    file.take(1048577).read_to_string(&mut text).map_err(|_| "Save LRC as UTF-8")?;
    if text.len() > 1048576 {
        return Err(problem);
    }
    let lines = parse(&text);
    if lines.is_empty() {
        Err("No timed lines in file")
    } else {
        Ok(lines)
    }
}
static REQUEST: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
pub fn cancel() {
    REQUEST.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
}
pub fn request(link: &Link, key: String, song: &smooth_platform::media::Track, enabled: bool) {
    use std::sync::atomic::Ordering::SeqCst;
    let id = REQUEST.fetch_add(1, SeqCst) + 1;
    let online = enabled && smooth_platform::media::music_player(&song.app) && !song.artist.trim().is_empty();
    let (artist, title, duration, album) = (song.artist.clone(), song.title.clone(), song.duration, song.album.clone());
    let link = link.clone();
    smooth_platform::util::thread("local lyrics", move || {
        let dir = folder();
        let _ = std::fs::create_dir_all(&dir);
        let mut result = read(&dir, &artist, &title).map(|lines| vec![lines]);
        if online && matches!(&result,Err(e) if *e=="Add a local .lrc file") {
            std::thread::sleep(std::time::Duration::from_millis(750));
            if REQUEST.load(SeqCst) != id {
                return;
            }
            result = crate::lrclib::lookup(&artist, &title, duration, &album);
        }
        if REQUEST.load(SeqCst) == id {
            link.send(Msg::Lyrics(key, result));
        }
    });
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn word_sync() {
        let l = Lyrics { lines: parse("[offset:+100]\n[00:01.00]<00:01.20>Qué <00:01.60>tal <00:02.80>hoy<00:03.00>\n[00:04.00]Otra frase"), ..Default::default() };
        let word = |s| {
            let w = l.word(0, s).unwrap();
            l.lines[0].1[w.left..w.right].trim().to_owned()
        };
        assert!(l.word(0, 1.05).is_none());
        assert_eq!(word(1.11), "Qué");
        assert_eq!(word(1.50), "tal");
        assert_eq!(word(2.70), "hoy");
        assert_eq!(word(1.35), "Qué");
    }
    #[test]
    fn adjacent_timestamps_and_kana() {
        let l = Lyrics { lines: parse("[00:00.00]<00:00.00>かな<00:01.20>歌詞\n[00:03.00]次"), ..Default::default() };
        assert_eq!(l.word(0, 1.2).unwrap().left, "かな".len());
        assert_eq!(l.word(0, 2.9).unwrap().left, "かな歌".len());
        assert_eq!(l.word(0, 0.).unwrap().right, "か".len());
    }
    #[test]
    fn scrolling() {
        let l=Lyrics{lines:parse("[00:00.00]a\n[00:02.00]b\n[00:02.25]c"),..Default::default()};
        assert_eq!(l.scroll_position(1.),0.);
        assert_eq!(l.scroll_position(3.),2.);
        let mut prev=0.;
        for frame in 0..=180 {
            let pos=l.scroll_position(frame as f64/60.);
            assert!((0.0..0.043).contains(&(pos-prev)));
            prev=pos;
        }
        assert_eq!(l.current(2.),Some(1));
        assert_eq!(l.scroll_position(1.),0.);
    }
    #[test]
    fn line_only() {
        let l = Lyrics { lines: parse("[00:00.00]uno dos\n[00:02.00]tres"), ..Default::default() };
        assert!(l.word(0, 1.8).is_none());
        assert_eq!(l.active(1.8),Some("uno dos"));
    }
    #[test]
    fn timing() {
        let lines = parse("\u{feff}[offset:+100]\n[00:02.50][00:05.5]again\n[00:01.123]<00:01.123>first\n[00:03.00]\n[ar:artist]");
        let l = Lyrics { lines, ..Default::default() };
        assert_eq!(l.active(1.022), None);
        assert_eq!(l.active(1.023), Some("first"));
        assert_eq!(l.active(2.40), Some("again"));
        assert_eq!(l.active(3.00), None);
        assert_eq!(l.active(5.40), Some("again"));
        assert_eq!(l.active(1.5), Some("first"));
    }
    #[test]
    fn malformed() {
        assert!(parse("[12:60]x\n[00:9.é]bad\n[999999999:45]x").is_empty());
        assert_eq!(parse("[offset:-250]\n[01:02,7]a")[0].0, 62950);
    }
    #[test]
    fn local() {
        let dir = std::env::temp_dir().join(format!("smooth-lrc-{}-{:?}", std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir(&dir).unwrap();
        let f = dir.join("Écho - Late Night.LRC");
        std::fs::write(&f, "[00:01]test").unwrap();
        assert_eq!(read(&dir, "ÉCHO", "late night!").unwrap()[0].1, "test");
        assert!(read(&dir, "../", "../song").is_err());
        std::fs::remove_file(f).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
