use std::{
    ffi::{c_void, OsString},
    fs::OpenOptions,
    os::windows::{ffi::OsStringExt, fs::OpenOptionsExt, io::AsRawHandle},
};
type H = *mut c_void;
#[link(name = "cfgmgr32")]
unsafe extern "system" {
    fn CM_Get_Device_Interface_List_SizeW(n: *mut u32, g: *const u8, id: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_Interface_ListW(g: *const u8, id: *const u16, b: *mut u16, n: u32, flags: u32) -> u32;
}
#[link(name = "hid")]
unsafe extern "system" {
    fn HidD_GetHidGuid(g: *mut u8);
    fn HidD_GetPreparsedData(h: H, p: *mut H) -> u8;
    fn HidD_FreePreparsedData(p: H) -> u8;
    fn HidP_GetCaps(p: H, c: *mut u16) -> i32;
    fn HidD_SetFeature(h: H, b: *mut u8, len: u32) -> u8;
    fn HidD_GetFeature(h: H, b: *mut u8, len: u32) -> u8;
}
#[link(name = "xinput")]
unsafe extern "system" {
    fn XInputGetBatteryInformation(i: u32, t: u8, b: *mut u8) -> u32;
    fn XInputGetState(i: u32, state: *mut u32) -> u32;
}
/// Which of the four controller places are taken. A receiver without its controller does not take one.
pub fn pads() -> [bool; 4] {
    std::array::from_fn(|i| {
        let mut state = [0u32; 4];
        unsafe { XInputGetState(i as u32, state.as_mut_ptr()) == 0 }
    })
}
/// What to show for the GameSir: nothing unless a controller is on, since both the receiver and the last
/// Nexus sample outlive it.
fn gamesir(on: bool, sample: Option<String>, receiver: bool) -> Option<String> {
    if !on {
        return None;
    }
    sample.or_else(|| receiver.then(|| "—".into()))
}
#[test]
fn gamesir_leaves_with_its_controller() {
    let sample = || Some("99% · 22:56".to_string());
    assert_eq!(gamesir(true, sample(), true), sample());
    assert_eq!(gamesir(true, None, true).as_deref(), Some("—"));
    assert_eq!(gamesir(true, None, false), None);
    assert_eq!(gamesir(false, sample(), true), None);
    assert_eq!(gamesir(false, None, true), None);
}
fn mouse(receiver: &mut bool) -> Option<u8> {
    unsafe {
        let mut g = [0u32; 4];
        HidD_GetHidGuid(g.as_mut_ptr().cast());
        let g = g.as_ptr().cast();
        let mut n = 0;
        if CM_Get_Device_Interface_List_SizeW(&mut n, g, std::ptr::null(), 0) != 0 || n == 0 {
            return None;
        }
        let mut buf = vec![0u16; n as usize];
        if CM_Get_Device_Interface_ListW(g, std::ptr::null(), buf.as_mut_ptr(), n, 0) != 0 {
            return None;
        }
        *receiver = buf.split(|v| *v == 0).any(|p| String::from_utf16_lossy(p).to_ascii_lowercase().contains("vid_3537&pid_6701"));
        for path in buf.split(|v| *v == 0) {
            let id = String::from_utf16_lossy(path).to_ascii_lowercase();
            if !id.contains("vid_1532&pid_00c0") && !id.contains("vid_1532&pid_00c1") {
                continue;
            }
            let Ok(file) = OpenOptions::new().read(true).access_mode(0).share_mode(3).open(OsString::from_wide(path)) else { continue };
            let h = file.as_raw_handle();
            let mut p = std::ptr::null_mut();
            if HidD_GetPreparsedData(h, &mut p) == 0 {
                continue;
            }
            let mut caps = [0u16; 32];
            let ok = HidP_GetCaps(p, caps.as_mut_ptr()) >= 0;
            HidD_FreePreparsedData(p);
            if !ok || caps[0] != 2 || caps[1] != 1 || caps[4] != 91 {
                continue;
            }
            // Only the battery level query. Byte zero is the HID report ID.
            let mut q = [0u8; 91];
            q[2] = 0x1f;
            q[6] = 2;
            q[7] = 7;
            q[8] = 0x80;
            q[89] = 2 ^ 7 ^ 0x80;
            if HidD_SetFeature(h, q.as_mut_ptr(), 91) == 0 {
                continue;
            }
            for delay in [15, 40] {
                std::thread::sleep(std::time::Duration::from_millis(delay));
                let mut r = [0u8; 91];
                if HidD_GetFeature(h, r.as_mut_ptr(), 91) != 0 && r[1] == 2 && r[7] == 7 && r[8] == 0x80 {
                    return Some(((r[10] as u16 * 100 + 127) / 255) as u8);
                }
            }
        }
        None
    }
}

// Nexus snapshots the battery on profile load. Never treat a log write as a fresh sample.
fn parse_nexus(line: &str, day: &str, now: u32) -> Option<String> {
    if line.get(1..11)? != day || !line.contains("Profile Loaded:") {
        return None;
    }
    let time = line.get(12..17)?;
    let hour: u32 = time.get(..2)?.parse().ok()?;
    let min: u32 = time.get(3..)?.parse().ok()?;
    if hour >= 24 || min >= 60 || time.as_bytes()[2] != b':' || now.checked_sub(hour * 60 + min)? >= 30 {
        return None;
    }
    let raw = line.rsplit_once("\"batteryLevel\":")?.1.split_once(',')?.0.trim();
    let level: u8 = raw.parse().ok()?;
    (level <= 100).then(|| format!("{level}% · {time}"))
}
fn nexus() -> Option<String> {
    use std::io::{Read, Seek, SeekFrom};
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GetLocalTime(t: *mut u16);
    }
    let mut t = [0u16; 8];
    unsafe { GetLocalTime(t.as_mut_ptr()) }
    let day = format!("{:04}-{:02}-{:02}", t[0], t[1], t[3]);
    let path = std::path::PathBuf::from(std::env::var_os("LOCALAPPDATA")?)
        .join(r"Packages\GuangzhouChickenRunNetwor.16460D2A87234_0zmrycy25r4k8\LocalState\Logs")
        .join(format!("Log - {}.log", day.replace('-', "")));
    let mut file = std::fs::File::open(path).ok()?;
    let start = file.metadata().ok()?.len().saturating_sub(262144);
    file.seek(SeekFrom::Start(start)).ok()?;
    let mut bytes = Vec::new();
    file.take(262144).read_to_end(&mut bytes).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    let line = text.lines().rev().find(|l| l.contains("Profile Loaded:"))?;
    parse_nexus(line, &day, t[4] as u32 * 60 + t[5] as u32)
}
#[test]
fn nexus_sample_age() {
    let l = r#"[2026-12-27 22:56:33.755] Profile Loaded: {"batteryLevel":99,"chargeState":0}"#;
    assert_eq!(parse_nexus(l, "2026-12-27", 1380).as_deref(), Some("99% · 22:56"));
    assert!(parse_nexus(l, "2026-12-27", 1406).is_none());
    assert!(parse_nexus(l, "2026-12-28", 1380).is_none());
    assert!(parse_nexus(&l.replace("99", "255"), "2026-12-27", 1380).is_none());
}
pub fn levels(pads: [bool; 4]) -> Vec<(String, String)> {
    let mut out = vec![];
    let mut receiver = false;
    if let Some(v) = mouse(&mut receiver) {
        out.push(("Viper".into(), format!("{v}%")));
    }
    let on = pads.contains(&true);
    if let Some(v) = gamesir(on, on.then(nexus).flatten(), receiver) {
        out.push(("GameSir".into(), v));
    }
    for i in 0..4 {
        let mut b = [0u8; 2];
        if unsafe { XInputGetBatteryInformation(i, 0, b.as_mut_ptr()) } == 0 && matches!(b[0], 2 | 3 | 255) && b[1] < 4 {
            out.push((format!("Pad {}", i + 1), ["Vacía", "Baja", "Media", "Alta"][b[1] as usize].into()));
        }
    }
    out
}
