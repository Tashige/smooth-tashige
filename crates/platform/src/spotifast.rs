//! The volume Spotifast keeps for itself, through its own command line. That only talks to the running copy.
use crate::Post;
use std::io::Read;
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

/// How the media controls and the task list call it.
pub const FILE: &str = "spotifast.exe";

#[derive(Clone, Debug, PartialEq)]
pub enum Cmd {
    /// Keep an eye on the copy that runs from this path, or stop.
    Watch(Option<String>),
    /// 0–1.
    Volume(f32),
}

/// Run one command and hand back what it prints. One that hangs is ended.
fn ask(exe: &str, args: &[&str]) -> Option<String> {
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let mut child = Command::new(exe).args(args).creation_flags(CREATE_NO_WINDOW).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let until = Instant::now() + Duration::from_secs(3);
    loop {
        match child.try_wait() {
            Ok(Some(s)) if s.success() => break,
            Ok(None) if Instant::now() < until => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    let mut out = String::new();
    child.stdout.take()?.read_to_string(&mut out).ok()?;
    Some(out)
}
/// From a line of state, title, artists, album, position, duration, volume, shuffle, repeat, picture, saved, device.
fn volume(line: &str) -> Option<f32> {
    let parts: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();
    if parts.len() < 12 {
        return None;
    }
    let v: u8 = parts[6].trim().parse().ok()?;
    (v <= 100).then(|| v as f32 / 100.0)
}
/// The next thing to do. Of a dragged slider only the latest value matters.
fn latest(first: Cmd, rx: &Receiver<Cmd>, kept: &mut Option<Cmd>) -> Cmd {
    let mut next = first;
    while let Ok(c) = rx.try_recv() {
        if std::mem::discriminant(&next) != std::mem::discriminant(&c) {
            *kept = Some(c);
            break;
        }
        next = c;
    }
    next
}

// Only inspect the local Spotify window. Never fall back to its playback timeline.
fn spotify_slider(handle:&str,set:Option<f32>)->Option<f32>{
    use windows::Win32::{System::{Com::{CoCreateInstance,CLSCTX_INPROC_SERVER},Variant::VARIANT},UI::Accessibility::*};
    let h=crate::util::hwnd(handle.parse().ok()?);
    let pid=crate::wins::pid(h);
    if !crate::audio::is_spotify(&crate::util::process_path(pid)?) {return None}
    unsafe {
        let ui:IUIAutomation=CoCreateInstance(&CUIAutomation,None,CLSCTX_INPROC_SERVER).ok()?;
        let root=ui.ElementFromHandle(h).ok()?;
        let condition=ui.CreatePropertyCondition(UIA_ControlTypePropertyId,&VARIANT::from(UIA_SliderControlTypeId.0)).ok()?;
        let sliders=root.FindAll(TreeScope_Subtree,&condition).ok()?;
        for i in 0..sliders.Length().ok()? {
            let item=sliders.GetElement(i).ok()?;
            let name=format!("{} {}",item.CurrentName().unwrap_or_default(),item.CurrentAutomationId().unwrap_or_default()).to_lowercase();
            if !["volume","volumen","lautstärke","音量","볼륨","громкость"].iter().any(|v|name.contains(v)){continue}
            let range=item.GetCurrentPatternAs::<IUIAutomationRangeValuePattern>(UIA_RangeValuePatternId).ok()?;
            let low=range.CurrentMinimum().ok()?;
            let span=range.CurrentMaximum().ok()?-low;
            if !span.is_finite() || span<=0. || range.CurrentIsReadOnly().ok()?.as_bool(){return None}
            if let Some(v)=set {range.SetValue(low+span*v.clamp(0.,1.) as f64).ok()?;}
            return Some(((range.CurrentValue().ok()?-low)/span).clamp(0.,1.) as f32)
        }
    }
    None
}

/// Reports the volume while it is watched, and `None` when Spotifast does not say.
pub fn start(post: Post<Option<f32>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("spotifast", move || {
        let mut exe: Option<String> = None;
        let mut kept: Option<Cmd> = None;
        loop {
            let next = match kept.take() {
                Some(c) => Ok(c),
                None if exe.is_some() => rx.recv_timeout(Duration::from_millis(1000)),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match next {
                Ok(c) => match latest(c, &rx, &mut kept) {
                    Cmd::Watch(p) => exe = p,
                    Cmd::Volume(v) => {
                        if let Some(p) = &exe {
                            if let Some(h)=p.strip_prefix("spotify-window:"){spotify_slider(h,Some(v));continue}
                            let _ = ask(p, &["volume", &((v.clamp(0.0, 1.0) * 100.0).round() as u8).to_string()]);
                        }
                        // It needs a moment before it tells the new one.
                        continue;
                    }
                },
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            if let (Some(p), None) = (&exe, &kept) {
                let now = if let Some(h)=p.strip_prefix("spotify-window:"){spotify_slider(h,None)}else{ask(p, &["now-playing", "--raw"]).as_deref().and_then(volume)};
                // Something was asked for in the meantime, so this may be out of date.
                kept = rx.try_recv().ok();
                if kept.is_none() {
                    post(now);
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_its_volume() {
        let line = |v: &str| format!("playing\tA song\tSomeone\tAn album\t149473\t195840\t{v}\toff\toff\thttps://x\tyes\tSpotifast\r\n");
        assert_eq!(volume(&line("22")), Some(0.22));
        assert_eq!(volume(&line("0")), Some(0.0));
        assert_eq!(volume(&line("100")), Some(1.0));
        assert_eq!(volume(&line("")), None);
        assert_eq!(volume(&line("101")), None);
        assert_eq!(volume("Nothing playing\n"), None);
        assert_eq!(volume(""), None);
    }

    #[test]
    fn a_dragged_slider_only_sends_its_last_value() {
        let (tx, rx) = channel();
        for v in [0.2, 0.3, 0.4] {
            tx.send(Cmd::Volume(v)).unwrap();
        }
        tx.send(Cmd::Watch(None)).unwrap();
        let mut kept = None;
        assert_eq!(latest(Cmd::Volume(0.1), &rx, &mut kept), Cmd::Volume(0.4));
        assert_eq!(kept, Some(Cmd::Watch(None)));
    }
}
