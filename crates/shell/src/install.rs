//! What is written outside the data folder: a shortcut that starts this with Windows. It belongs to the current user, who
//! can see it and take it away.
use smooth_platform::{apps, util};
use std::path::{Path, PathBuf};
use windows::core::{w, Error, HSTRING};
use windows::Win32::Foundation::E_FAIL;
use windows::Win32::System::Registry::HKEY_CURRENT_USER;
use windows::Win32::UI::WindowsAndMessaging::*;

/// The switch in Task Manager and in the settings of Windows.
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\StartupFolder";
const LINK: &str = "Smooth.lnk";

fn exe() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// One spelling for each place: Windows also knows folders by a short name.
fn real(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.into())
}
/// A copy with a data folder of its own keeps this to itself, too.
fn own_folder() -> Option<PathBuf> {
    std::env::var_os("SMOOTH_HOME").map(|p| PathBuf::from(p).join("Startup"))
}
fn folder() -> Option<PathBuf> {
    own_folder().or_else(apps::startup_dir)
}
/// The shortcuts in there that lead to this program, whatever they are called: somebody may have made one by hand.
fn links(dir: &Path, exe: &Path) -> Vec<PathBuf> {
    let exe = real(exe);
    std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|f| f.path())
        .filter(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk")))
        .filter(|p| apps::link_target(&p.to_string_lossy()).is_some_and(|t| real(Path::new(&t)) == exe))
        .collect()
}
fn name(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}
fn switched_off(p: &Path) -> bool {
    own_folder().is_none() && util::reg_bytes(HKEY_CURRENT_USER, APPROVED, &name(p)).is_some_and(|b| b.first().is_some_and(|b| b & 1 != 0))
}
/// Does this start with Windows?
pub fn autostart() -> bool {
    folder().is_some_and(|d| links(&d, &exe()).iter().any(|l| !switched_off(l)))
}
pub fn set_autostart(on: bool) -> windows::core::Result<()> {
    if on == autostart() {
        return Ok(());
    }
    let dir = folder().ok_or_else(|| Error::from_hresult(E_FAIL))?;
    set_in(&dir, &exe(), on)?;
    if on && own_folder().is_none() {
        for l in links(&dir, &exe()) {
            util::reg_delete(HKEY_CURRENT_USER, APPROVED, &name(&l));
        }
    }
    Ok(())
}
fn set_in(dir: &Path, exe: &Path, on: bool) -> windows::core::Result<()> {
    let there = links(dir, exe);
    if !on {
        for l in there {
            std::fs::remove_file(l)?;
        }
    } else if there.is_empty() {
        std::fs::create_dir_all(dir)?;
        // One of ours that leads nowhere any more, because the program was moved, is replaced.
        apps::write_link(&dir.join(LINK), &exe.to_string_lossy(), "", "Smooth")?;
    }
    Ok(())
}
/// Opened out of an archive, or not kept anywhere yet: nothing that will still be there tomorrow.
pub fn passing_by() -> bool {
    real(&exe()).starts_with(real(&std::env::temp_dir()))
}

pub fn failed(e: &Error) {
    if std::env::var_os("SMOOTH_TEST").is_some() {
        return eprintln!("{e}");
    }
    unsafe {
        MessageBoxW(None, &HSTRING::from(e.message()), w!("Smooth"), MB_OK | MB_ICONERROR);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_starts_once_and_leaves_others_alone() {
        unsafe {
            let _ = windows::Win32::System::Com::CoInitializeEx(None, windows::Win32::System::Com::COINIT_APARTMENTTHREADED);
        }
        let dir = std::env::temp_dir().join(format!("smooth-start-{}", std::process::id()));
        let start = dir.join("Startup");
        std::fs::create_dir_all(&start).unwrap();
        let (ours, other) = (dir.join("Ours.exe"), dir.join("Other.exe"));
        for f in [&ours, &other] {
            std::fs::write(f, "").unwrap();
        }
        apps::write_link(&start.join("Other.lnk"), &other.to_string_lossy(), "", "").unwrap();
        assert!(links(&start, &ours).is_empty());
        set_in(&start, &ours, true).unwrap();
        assert_eq!(links(&start, &ours), [start.join(LINK)]);
        set_in(&start, &ours, false).unwrap();
        assert!(links(&start, &ours).is_empty() && start.join("Other.lnk").exists());
        // Made by hand, with another name: no second one, and it goes when it is switched off.
        apps::write_link(&start.join("By hand.lnk"), &ours.to_string_lossy(), "", "").unwrap();
        set_in(&start, &ours, true).unwrap();
        assert_eq!(links(&start, &ours), [start.join("By hand.lnk")]);
        set_in(&start, &ours, false).unwrap();
        assert!(!start.join("By hand.lnk").exists() && start.join("Other.lnk").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[cfg(feature = "pilune")]
pub fn standard_startup_only(dir: &Path) -> bool {
    links(dir, &exe()) == [dir.join(LINK)]
}
