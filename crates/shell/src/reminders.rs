use crate::app::App;
use crate::state::*;
use crate::views::topic;
use smooth_core::store::{Alarm, OwnEvent};
use smooth_platform::util;
use std::path::Path;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(sound: *const u16, module: isize, flags: u32) -> i32;
}

pub fn valid(file: &str) -> bool {
    let p = Path::new(file);
    file.as_bytes().get(1) == Some(&b':') && p.is_absolute() && !file.contains('\0') && p.extension().is_some_and(|x| x.eq_ignore_ascii_case("wav")) && p.is_file()
}
pub fn play(stage: usize, custom: &str) {
    let base = std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into());
    let file = Path::new(&base).join("Media").join(if stage == 0 { "Windows Notify Calendar.wav" } else { "Alarm01.wav" });
    let play_file = |s: &str| {
        let wide: Vec<u16> = s.encode_utf16().chain([0]).collect();
        // SND_FILENAME | SND_NODEFAULT | SND_ASYNC, one pass, user's current volume.
        unsafe { PlaySoundW(wide.as_ptr(), 0, 0x20003) != 0 }
    };
    if valid(custom) && play_file(custom) {
        return;
    }
    if !play_file(&file.to_string_lossy()) {
        unsafe {
            windows::Win32::System::Diagnostics::Debug::MessageBeep(windows::Win32::UI::WindowsAndMessaging::MB_OK).ok();
        }
    }
}
fn timing(time: &str, lead: &str, h24: bool, pm: bool) -> Result<(i64, u16), &'static str> {
    let (h, m) = time.trim().split_once(':').ok_or("Escribe la hora y los minutos, por ejemplo 6:30.")?;
    let num = |s: &str| s.parse::<u16>().ok();
    let (h, m) = match (num(h), num(m)) {
        (Some(h @ 1..=12), Some(m)) if !h24 && m < 60 => (h % 12 + if pm { 12 } else { 0 }, m),
        (Some(h), Some(m)) if h24 && h < 24 && m < 60 => (h, m),
        _ if !h24 => return Err("Usa de 1:00 a 12:59 y selecciona AM o PM."),
        _ => return Err("Hora inválida. Usa de 00:00 a 23:59."),
    };
    let lead = match lead.trim() {
        "" => 0,
        s => num(s).filter(|n| *n <= 10080).ok_or("Elige entre 0 y 10080 minutos de anticipación.")?,
    };
    Ok((i64::from(h * 60 + m), lead))
}
pub fn convert(time: &str, from24: bool, pm: bool) -> Result<(String, bool), &'static str> {
    let (mins, _) = timing(time, "", from24, pm)?;
    let h = mins / 60;
    let m = mins % 60;
    let out = if from24 { format!("{}:{m:02}", (h + 11) % 12 + 1) } else { format!("{h:02}:{m:02}") };
    Ok((out, mins >= 720))
}
impl App {
    pub fn create_alarm(&mut self) -> Result<(), &'static str> {
        let st = &mut self.st;
        let Some(day) = st.alarm_day else { return Ok(()) };
        let title = st.draft(Field::AlarmName).trim().to_owned();
        if title.is_empty() {
            return Err("Escribe qué quieres recordar.");
        }
        let (minute, lead) = timing(st.draft(Field::AlarmTime), st.draft(Field::AlarmLead), st.cfg.home.alarm_24h, st.alarm_pm)?;
        let start = day.at(minute);
        let now = util::local_now();
        if start <= now {
            return Err("Elige una fecha y hora futuras.");
        }
        if start - i64::from(lead) * 60 <= now {
            return Err("El aviso previo ya pasó. Elige menos minutos o Sin aviso.");
        }
        let alarm = Alarm { lead, sounds: st.alarm_sounds.clone(), ..Default::default() };
        st.own.push(OwnEvent { title, start, alarm: Some(alarm) });
        st.day = day;
        st.alarm_day = None;
        st.month = false;
        st.alarm_sounds = Default::default();
        for f in [Field::AlarmLead, Field::AlarmName, Field::AlarmTime] {
            st.drafts.remove(&f);
        }
        self.set_field(None);
        self.events_changed();
        self.save();
        self.dirty |= topic::VIEW;
        Ok(())
    }
    pub fn check_alarms(&mut self) {
        let now = self.st.now;
        let mut changed = false;
        let mut due = Vec::new();
        for e in &mut self.st.own {
            let Some(a) = &mut e.alarm else { continue };
            if a.rang {
                continue;
            }
            if let Some(stage) = a.due(e.start, now) {
                due.push((stage, e.title.clone(), a.sounds[stage].clone(), e.start));
                changed = true;
            }
            changed |= a.rang;
        }
        if changed {
            self.events_changed();
            self.save();
        }
        if let Some((stage, _, sound, start)) = due.iter().max_by_key(|d| d.0) {
            let title = if *stage == 0 { format!("En {} min", (*start - now + 59) / 60) } else { "Recordatorio".to_string() };
            let text = due.iter().map(|d| d.1.as_str()).collect::<Vec<_>>().join(" · ");
            self.say(&title, &text);
            play(*stage, sound);
            self.aside();
        }
    }
}

#[test]
fn twelve_hour_round_trip() {
    for minute in 0..1440 {
        let original = format!("{:02}:{:02}", minute / 60, minute % 60);
        let (short, pm) = convert(&original, true, false).unwrap();
        assert_eq!(convert(&short, false, pm).unwrap().0, original);
    }
    assert_eq!(timing("12:00", "", false, false), Ok((0, 0)));
    assert_eq!(timing("12:00", "", false, true), Ok((720, 0)));
    assert!(timing("00:00", "", false, false).is_err());
    assert!(timing("13:00", "", false, true).is_err());
}
#[test]
fn reminder_times() {
    assert_eq!(timing("00:00", "", true, false), Ok((0, 0)));
    assert_eq!(timing("18:30", "30", true, false), Ok((1110, 30)));
    assert_eq!(timing("9:05", "17", true, false), Ok((545, 17)));
    for (t, l) in [("24:00", "10"), ("12:60", "0"), ("12:15", "-1"), ("13", "30")] {
        assert!(timing(t, l, true, false).is_err());
    }
}
