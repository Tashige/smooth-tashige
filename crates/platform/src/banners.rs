//! Per-user banner preferences for common apps. Never disable delivery to Notification Center.
use crate::util::{reg_bytes, reg_delete, reg_keys, reg_set_u32, reg_u32};
use windows::Win32::System::Registry::HKEY_CURRENT_USER as HK;
use windows::UI::Notifications::Management::{UserNotificationListener, UserNotificationListenerAccessStatus};

const ROOT: &str = r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings";
const MARK: &str = "SmoothPreviousBannerV1";
fn supported(app: &str) -> bool {
    let id = app.to_ascii_lowercase();
    ["windows.", "microsoft.windows.", "microsoftwindows.", "windowssecurity", "microsoft.sechealth", "microsoft.549981", "windowsdefender", "{", "notifyicongenerated", "cyberpower.", "windowsalerts"]
        .iter()
        .all(|s| !id.starts_with(*s))
        && [
            "alarm",
            "clock",
            "security",
            "defender",
            "antivirus",
            "battery",
            "poweralert",
            "phonecall",
            "calling",
            "incomingcall",
            "vpn",
            "systemtoast",
            "reminder",
            "calendar",
            "emergency",
            "firewall",
        ]
        .iter()
        .all(|s| !id.contains(*s))
        && !id.contains('\\')
}
pub fn sync(on: bool) {
    if std::env::var_os("SMOOTH_HOME").is_some() {
        return;
    }
    let active = on && UserNotificationListener::Current().and_then(|l| l.GetAccessStatus()).is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
    apply(ROOT, active);
}
fn apply(root: &str, active: bool) {
    for id in reg_keys(HK, root) {
        let k = format!(r"{root}\{id}");
        let mark = reg_u32(HK, &k, MARK);
        let current = reg_u32(HK, &k, "ShowBanner");
        if active && supported(&id) && reg_u32(HK, &k, "Enabled") != Some(0) && reg_u32(HK, &k, "ShowInActionCenter") != Some(0) {
            if mark.is_some() || current == Some(0) || reg_bytes(HK, &k, "LastNotificationAddedTime").is_none() {
                continue;
            }
            if current.is_none() && reg_bytes(HK, &k, "ShowBanner").is_some() {
                continue;
            }
            if reg_set_u32(HK, &k, MARK, current.unwrap_or(2)).is_ok() && reg_set_u32(HK, &k, "ShowBanner", 0).is_err() {
                reg_delete(HK, &k, MARK)
            }
        } else if let Some(prev @ (1 | 2)) = mark {
            if current == Some(0) {
                if prev == 2 {
                    reg_delete(HK, &k, "ShowBanner")
                } else if reg_set_u32(HK, &k, "ShowBanner", 1).is_err() {
                    continue;
                }
            }
            if reg_u32(HK, &k, "ShowBanner") != Some(0) {
                reg_delete(HK, &k, MARK)
            }
        }
    }
}
#[test]
fn protect_system_senders() {
    for id in ["Windows.SystemToast.Update", "Windows.Defender.SecurityCenter", "Microsoft.WindowsAlarms_x!App", "clock", "Windows.Security"] {
        assert!(!supported(id))
    }
    for id in ["Brave", "WhatsApp", "com.squirrel.Discord.Discord"] {
        assert!(supported(id))
    }
}

#[test]
#[ignore = "Uses an isolated temporary registry key"]
fn reversible_banners() {
    let root=format!(r"Software\SmoothBannerTest-{}",std::process::id());
    let k=format!(r"{root}\Brave");
    reg_set_u32(HK,&k,"LastNotificationAddedTime",1).unwrap();
    for before in [None,Some(1),Some(0)] {
        if let Some(v)=before {reg_set_u32(HK,&k,"ShowBanner",v).unwrap();}
        apply(&root,true);
        assert_eq!(reg_u32(HK,&k,"ShowBanner"),Some(0));
        apply(&root,false);
        assert_eq!(reg_u32(HK,&k,"ShowBanner"),before);
    }
    crate::util::reg_delete_tree(HK,&root);
}
