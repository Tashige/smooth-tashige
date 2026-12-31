//! Optional transition, packaged only in the distributions put together by hand (0.7.15 to 0.7.17).
use crate::{guard, install, win};
use smooth_platform::{apps, util};
use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    time::Duration,
};
use windows::{
    core::{w, HSTRING},
    Win32::UI::WindowsAndMessaging::*,
};

const PAYLOAD: &[u8] = include_bytes!("../../../pilune.exe");
fn message(text: &str, ask: bool) -> bool {
    let style = if ask { MB_YESNO | MB_DEFBUTTON2 | MB_ICONQUESTION } else { MB_OK | MB_ICONINFORMATION };
    unsafe { MessageBoxW(None, &HSTRING::from(text), w!("Smooth 0.7.17 · Pilune"), style) == IDYES }
}
fn marker() -> PathBuf {
    // The same name as in 0.7.15: who has answered is not asked again.
    util::data_dir().join("pilune-offered-715")
}
pub fn offer() {
    if marker().exists() || std::env::var_os("SMOOTH_HOME").is_some() {
        return;
    }
    util::thread("pilune-offer", || {
        std::thread::sleep(Duration::from_secs(23));
        if win::there() && !marker().exists() {
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).arg("--pilune").spawn();
            }
        }
    });
}
fn extract(to: &Path) -> io::Result<()> {
    if !to.exists() {
        let mut f = fs::OpenOptions::new().write(true).create_new(true).open(to)?;
        f.write_all(PAYLOAD)?;
        f.sync_all()?;
    }
    if fs::metadata(to)?.len() != PAYLOAD.len() as u64 || fs::read(to)? != PAYLOAD {
        return Err(io::Error::other("Existing Pilune file differs. Nothing replaced."));
    }
    Ok(())
}
fn install_pilune() -> io::Result<()> {
    let root = PathBuf::from(std::env::var_os("LOCALAPPDATA").ok_or(io::ErrorKind::NotFound)?);
    // Stays the same in every version: the updater of Pilune Tashige looks here.
    let dir = root.join("Programs").join("Pilune-Tashige-715");
    let exe = dir.join("pilune.exe");
    if root.join("Programs/Pilune/pilune.exe").exists() || PathBuf::from(std::env::var_os("APPDATA").ok_or(io::ErrorKind::NotFound)?).join("Pilune/config.toml").exists() {
        return Err(io::Error::other("Ya hay una instalación o configuración de Pilune. Se conserva intacta."));
    }
    fs::create_dir_all(&dir)?;
    extract(&exe)?;
    let startup = apps::startup_dir().ok_or(io::ErrorKind::NotFound)?;
    let link = startup.join("Pilune-Tashige.lnk");
    let old = startup.join("Smooth.lnk");
    let saved = dir.join("Smooth.lnk");
    let auto = install::autostart();
    if auto && (link.exists() || saved.exists() || !install::standard_startup_only(&startup)) {
        return Err(io::Error::other("Inicio personalizado detectado. No se modificaron los accesos."));
    }
    if win::there() {
        let pid = win::call(win::Call::Quit).ok_or(io::ErrorKind::WouldBlock)?;
        if !guard::ended(pid, Duration::from_secs(15)) {
            return Err(io::ErrorKind::TimedOut.into());
        }
        std::thread::sleep(Duration::from_secs(4));
    }
    if win::there() {
        return Err(io::ErrorKind::WouldBlock.into());
    }
    let mut archived = false;
    let mut created = false;
    let result = (|| -> io::Result<()> {
        if auto {
            fs::copy(&old, &saved)?;
            if fs::read(&old)? != fs::read(&saved)? {
                return Err(io::Error::other("Backup failed"));
            }
            fs::remove_file(&old)?;
            archived = true;
            apps::write_link(&link, &exe.to_string_lossy(), "", "Pilune Tashige").map_err(io::Error::other)?;
            created = true;
        }
        let mut child = Command::new(&exe).current_dir(&dir).spawn()?;
        std::thread::sleep(Duration::from_secs(8));
        if child.try_wait()?.is_some() {
            return Err(io::Error::other("Pilune did not stay open"));
        }
        Ok(())
    })();
    if result.is_err() {
        if created {
            let _ = fs::remove_file(&link);
        }
        if archived && !old.exists() {
            let _ = fs::copy(&saved, &old);
        }
        let _ = Command::new(std::env::current_exe()?).spawn();
    }
    result
}
pub fn prompt() {
    if std::env::var_os("SMOOTH_HOME").is_some() || std::env::var_os("SMOOTH_TEST").is_some() {
        return;
    }
    unsafe {
        use windows::Win32::System::Com::*;
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let yes=message("¿Cambiar de Smooth a Pilune Tashige?\n\nSí cierra Smooth, instala Pilune en tu perfil y transfiere el inicio automático si estaba activo. Conserva Smooth y sus ajustes. Las letras consultan Better Lyrics y LRCLIB con datos de la canción. No se importan cuentas.\n\nElige No para seguir usando Smooth. Para decidir más tarde ejecuta SmoothOffline.exe --pilune.",true);
    let _ = fs::create_dir_all(util::data_dir());
    let _ = fs::write(marker(), b"715");
    if yes {
        if let Err(e) = install_pilune() {
            message(&format!("No se completó el cambio. {e}\nPuedes abrir SmoothOffline.exe."), false);
        }
    }
}
#[cfg(test)]
mod tests {
    #[test]
    fn payload_roundtrip() {
        let f = std::env::temp_dir().join(format!("pilune-test-{}.bin", std::process::id()));
        assert!(!f.exists());
        super::extract(&f).unwrap();
        std::fs::write(&f, b"other").unwrap();
        assert!(super::extract(&f).is_err());
        assert_eq!(std::fs::read(&f).unwrap(), b"other");
        std::fs::remove_file(f).unwrap();
    }
}
