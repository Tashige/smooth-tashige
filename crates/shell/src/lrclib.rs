//! Two fixed HTTPS endpoints. No arbitrary URL, credentials, cookies or redirects.
use crate::lyrics::{parse, Lines};
use std::ffi::c_void;
use windows::core::{w, HSTRING};
use windows::Win32::Networking::WinHttp::*;
struct Handle(*mut c_void);
impl Handle {
    fn new(p: *mut c_void) -> Option<Self> {
        if p.is_null() {
            None
        } else {
            Some(Self(p))
        }
    }
}
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = WinHttpCloseHandle(self.0);
        }
    }
}
fn path(artist: &str, title: &str) -> Option<String> {
    use smooth_core::search::encode;
    for value in [artist, title] {
        if value.trim().is_empty() || value.len() > 300 || value.contains("://") || value.contains('\\') || value.chars().any(char::is_control) {
            return None;
        }
    }
    Some(format!("/api/search?artist_name={}&track_name={}", encode(artist.trim()), encode(title.trim())))
}
fn fetch(artist: &str, title: &str) -> Option<Vec<u8>> {
    https(&path(artist, title)?, false)
}
fn https(route: &str, better: bool) -> Option<Vec<u8>> {
    let target = HSTRING::from(route);
    let host = if better { w!("api.betterlyrics.org") } else { w!("lrclib.net") };
    unsafe {
        let s = Handle::new(WinHttpOpen(w!("SmoothLyrics/1.0"), WINHTTP_ACCESS_TYPE_NO_PROXY, None, None, 0))?;
        WinHttpSetTimeouts(s.0, 3500, 4000, 4000, 6500).ok()?;
        let c = Handle::new(WinHttpConnect(s.0, host, 443, 0))?;
        let r = Handle::new(WinHttpOpenRequest(c.0, w!("GET"), &target, None, None, std::ptr::null(), WINHTTP_FLAG_SECURE))?;
        let disable = WINHTTP_DISABLE_REDIRECTS | WINHTTP_DISABLE_AUTHENTICATION | WINHTTP_DISABLE_COOKIES;
        WinHttpSetOption(Some(r.0), WINHTTP_OPTION_DISABLE_FEATURE, Some(&disable.to_ne_bytes())).ok()?;
        WinHttpSendRequest(r.0, None, None, 0, 0, 0).ok()?;
        WinHttpReceiveResponse(r.0, std::ptr::null_mut()).ok()?;
        let (mut code, mut len) = (0u32, 4u32);
        WinHttpQueryHeaders(r.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, None, Some(&mut code as *mut _ as _), &mut len, std::ptr::null_mut()).ok()?;
        if code != 200 {
            return None;
        }
        let mut data = Vec::new();
        let mut buffer = [0u8; 16384];
        let start = std::time::Instant::now();
        loop {
            let mut n = 0;
            WinHttpReadData(r.0, buffer.as_mut_ptr() as _, buffer.len() as u32, &mut n).ok()?;
            if n == 0 {
                return Some(data);
            }
            if data.len() + n as usize > 2_097_152 || start.elapsed().as_secs() > 12 {
                return None;
            }
            data.extend_from_slice(&buffer[..n as usize]);
        }
    }
}
fn norm(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
fn lead(s: &str) -> &str {
    s.split([',', ';']).next().unwrap_or(s).split(" feat. ").next().unwrap_or(s).trim()
}
fn base_title(t: &str) -> &str {
    let lower = t.to_ascii_lowercase();
    [" (feat.", " [feat.", " (ft.", " [ft.", " feat. ", " ft. "].iter().filter_map(|m| lower.find(m)).min().map_or(t, |i| t[..i].trim())
}
fn choose(data: &[u8], artist: &str, title: &str, seconds: f64, album: &str) -> Vec<Lines> {
    let Ok(serde_json::Value::Array(json)) = serde_json::from_slice(data) else { return vec![] };
    let (a, t, record) = (norm(artist), norm(title), norm(album));
    if a.is_empty() || t.is_empty() {
        return vec![];
    }
    let mut ranked = Vec::new();
    for v in json.iter().take(50) {
        let Some(lrc) = v["syncedLyrics"].as_str() else { continue };
        if lrc.is_empty() || lrc.len() > 262144 {
            continue;
        }
        let name = v["trackName"].as_str().unwrap_or_default();
        let who = v["artistName"].as_str().unwrap_or_default();
        let exact = norm(who) == a;
        if !exact && (norm(lead(who)).is_empty() || norm(lead(who)) != norm(lead(artist))) {
            continue;
        }
        if norm(base_title(name)) != norm(base_title(title)) {
            continue;
        }
        let diff = if seconds > 0. { v["duration"].as_f64().map_or(99., |d| (d - seconds).abs()) } else { 0. };
        if diff > 6.0 {
            continue;
        }
        let release = norm(v["albumName"].as_str().unwrap_or_default());
        let album_cost = if record.is_empty() || record == release {
            0.
        } else if record.len() >= 4 && release.starts_with(&record) {
            1.25
        } else {
            2.5
        };
        let enhanced = lrc.contains('<') && lrc.split('<').skip(1).any(|s| s.get(2..3) == Some(":") && s.contains('>'));
        let cost = diff + album_cost + if exact { 0. } else { 1.75 } + if norm(name) == t { 0. } else { 1.0 } - if enhanced { 0.6 } else { 0. };
        ranked.push((cost, lrc));
    }
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mut variants: Vec<Lines> = vec![];
    for (_, raw) in ranked {
        let lines = parse(raw);
        if !lines.iter().any(|l| !l.1.is_empty()) || (seconds > 0. && lines[0].0 as f64 > seconds * 1000.) {
            continue;
        }
        if variants.iter().any(|old| old.len() == lines.len() && old.iter().zip(&lines).all(|(x, y)| (x.0 - y.0).abs() < 160 && x.1 == y.1)) {
            continue;
        }
        variants.push(lines);
        if variants.len() >= 6 {
            break;
        }
    }
    variants
}
pub fn lookup(artist: &str, title: &str, seconds: f64, album: &str) -> Result<Vec<Lines>, &'static str> {
    if let Some(words) = karaoke(artist, title, seconds, album) {
        return Ok(vec![words]);
    }
    let data = fetch(artist, title).ok_or("LRCLIB unavailable · Try Reload")?;
    let mut results = choose(&data, artist, title, seconds, album);
    if results.is_empty() && (lead(artist) != artist || base_title(title) != title) {
        if let Some(d) = fetch(lead(artist), base_title(title)) {
            results = choose(&d, artist, title, seconds, album);
        }
    }
    if results.is_empty() {
        Err("No matching synced lyrics")
    } else {
        Ok(results)
    }
}
fn karaoke(artist: &str, title: &str, seconds: f64, album: &str) -> Option<Lines> {
    use smooth_core::search::encode;
    path(artist, title)?;
    path(artist, album)?;
    if !(1.0..86400.0).contains(&seconds) {
        return None;
    }
    for qq in [false, true] {
        for who in std::iter::once(artist).chain((lead(artist) != artist).then_some(lead(artist))) {
            if who.trim().is_empty() {
                continue;
            }
            let prefix = if qq { "/qq" } else { "" };
            let route = format!("{prefix}/getLyrics?s={}&a={}&al={}&d={}", encode(title.trim()), encode(who.trim()), encode(album.trim()), seconds.round() as u32);
            if let Some(bytes) = https(&route, true) {
                let lines = if qq { crate::qrc::decode(&bytes, seconds) } else { crate::ttml::decode(&bytes, seconds) };
                if lines.is_some() {
                    return lines;
                }
            }
        }
    }
    None
}
#[test]
#[ignore]
fn live_karaoke() {
    if let Ok(a) = std::env::var("TEST_ARTIST") {
        let t = std::env::var("TEST_TITLE").unwrap();
        let b = std::env::var("TEST_ALBUM").unwrap();
        if let Ok(duration)=std::env::var("TEST_DURATION"){
            let lines=karaoke(&a,&t,duration.parse().unwrap(),&b).unwrap();
            let lyrics=crate::lyrics::Lyrics{lines,..Default::default()};
            let mut count=0;
            for (i,(ms,_,pts)) in lyrics.lines.iter().enumerate(){
                for &(offset,byte_time) in pts.iter().take(pts.len()-1){
                    let now=(ms+byte_time) as f64/1000.;
                    if lyrics.current(now)==Some(i) {
                        assert_eq!(lyrics.word(i,now).unwrap().left,offset);
                        count+=1;
                    }
                }
            }
            println!("verified {} active cues across {} rows",count,lyrics.lines.len());
            assert!(count>lyrics.lines.len());
            return;
        }
        let l = karaoke(&a, &t, 243.226, &b).unwrap();
        println!("automatic {} lines, {} cues", l.len(), l.iter().map(|v| v.2.len() - 1).sum::<usize>());
        for prefix in ["", "/qq"] {
            use smooth_core::search::encode;
            let path = format!("{prefix}/getLyrics?s={}&a={}&al={}&d=243", encode(&t), encode(lead(&a)), encode(&b));
            let d = https(&path, true).unwrap();
            let x = if prefix.is_empty() { crate::ttml::decode(&d, 243.226) } else { crate::qrc::decode(&d, 243.226) };
            println!("provider {prefix} {:?}", x.as_ref().map(|v| v.len()));
            assert!(x.is_some());
        }
        return;
    }
    {
        let (a, t, d, b) = ("The Weeknd", "Blinding Lights", 200., "After Hours");
        let result = karaoke(a, t, d, b);
        println!("{} {:?}", t, result.as_ref().map(|l| (l.len(), l.iter().map(|v| v.2.len() - 1).sum::<usize>())));
        assert!(result.is_some());
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn album_and_alternates() {
        let data=br#"[{"artistName":"A","trackName":"Y","albumName":"Single","duration":273,"syncedLyrics":"[00:44.72]a"},{"artistName":"A","trackName":"Y","albumName":"Studio","duration":271,"syncedLyrics":"[00:40.40]a"},{"artistName":"A","trackName":"Y","albumName":"Studio","duration":271,"syncedLyrics":"[00:40.41]a"}]"#;
        let r = choose(data, "A, B", "Y (feat. B)", 272.53, "Studio");
        assert_eq!(r.len(), 2);
        assert_eq!(r[0][0].0, 40400);
        assert_eq!(r[1][0].0, 44720);
        assert!(choose(data, "A", "Y (live)", 272.53, "Studio").is_empty());
    }
    #[test]
    #[ignore = "live album test"]
    fn dress_down() {
        let r = lookup("Kaoru Akimoto", "Dress Down", 272.533, "Cologne").unwrap();
        assert!((r[0][0].0 - 40400).abs() < 500);
        assert!(r.iter().any(|l| l[0].0 > 44000));
    }
    #[test]
    fn fixed_query() {
        assert_eq!(path("A & B", "Test ?#").unwrap(), "/api/search?artist_name=A%20%26%20B&track_name=Test%20%3F%23");
        assert!(path("a", "https://example.com").is_none());
        assert!(path("", "b").is_none());
        assert!(path("a", "\nb").is_none());
    }
    #[test]
    fn matches() {
        let d=br#"[{"artistName":"Other","trackName":"Y","syncedLyrics":"[00:01]bad","duration":50},{"artistName":"Band","trackName":"Y","syncedLyrics":"[00:01]later","duration":54},{"artistName":"Band","trackName":"Y","syncedLyrics":"[00:01]right","duration":50}]"#;
        assert_eq!(choose(d, "Band", "y", 50., "")[0][0].1, "right");
        assert!(choose(d, "Band", "Wrong", 50., "").is_empty());
        assert!(choose(d, "Band", "Y", 80., "").is_empty());
    }
    #[test]
    #[ignore = "Explicit live check with a public test song"]
    fn live() {
        assert!(lookup("ILLIT", "It's Me", 138.284, "MAMIHLAPINATAPAI").unwrap()[0].len() > 5)
    }
}
