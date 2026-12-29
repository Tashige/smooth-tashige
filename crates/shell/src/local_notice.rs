//! Optional per-user notification companion. Only a pinned local binary may
//! use these anonymous pipes. No socket, stored message or provider credential.
use crate::jobs::{Link, Msg};
use smooth_platform::util;
use std::{
    fs::OpenOptions,
    io::{BufRead, BufReader, Read, Write},
    os::windows::{fs::OpenOptionsExt, process::CommandExt},
    process::{Command, Stdio},
    sync::mpsc::{channel, Sender},
};
const PIN: &str = "0da9ca0e8a5e15119391191aaa78e38e0424a6671fe3bec7788db69e2b5897bf";
pub enum Event {
    Status(String, bool),
    Code(String),
}
fn parse(line: &str) -> Option<Event> {
    let value: serde_json::Value = serde_json::from_str(line).ok()?;
    let text = value.get(1)?.as_str()?;
    match value.get(0)?.as_str()? {
        "status" if text.len() <= 256 && !text.chars().any(char::is_control) => Some(Event::Status(text.into(), value.get(2)?.as_bool()?)),
        "code" if (4..=12).contains(&text.len()) && text.bytes().all(|v| v.is_ascii_alphanumeric()) => Some(Event::Code(text.into())),
        _ => None,
    }
}
pub fn start(link: Link, enabled: bool) -> Option<Sender<&'static str>> {
    if util::data_dir() != std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("SmoothOffline") {
        return None;
    }
    let path = util::data_dir().join("local-notifier.exe");
    let mut file = OpenOptions::new().read(true).share_mode(1).open(&path).ok()?;
    if file.metadata().ok()?.len() > 8 * 1024 * 1024 {
        return None;
    }
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes).ok()?;
    if util::sha256(&bytes) != PIN {
        return None;
    }
    let mut child = Command::new(path).env_remove("SMOOTH_HOME").creation_flags(0x08000000).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().ok()?;
    let mut input = child.stdin.take()?;
    let output = child.stdout.take()?;
    let (tx, rx) = channel::<&'static str>();
    tx.send(if enabled { "on" } else { "off" }).ok()?;
    util::thread("notification-control", move || {
        for command in rx {
            if writeln!(input, "{command}").is_err() {
                break;
            }
        }
    });
    util::thread("notification-listener", move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if let Some(event) = parse(&line) {
                link.send(Msg::LocalNotice(event))
            }
        }
        let _ = child.wait();
        link.send(Msg::LocalNotice(Event::Status("Servicio detenido · Reinicia Smooth".into(), false)));
    });
    Some(tx)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_valid_messages() {
        assert!(matches!(parse(r#"["status","OK",true]"#), Some(Event::Status(_, true))));
        assert!(matches!(parse(r#"["code","012345"]"#), Some(Event::Code(_))));
        for line in ["", r#"["code",""]"#, r#"["code","a b c"]"#, r#"["action","open"]"#] {
            assert!(parse(line).is_none())
        }
    }
}
