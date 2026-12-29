//! Notifications that other apps show.
use crate::sqlite::Db;
use crate::Post;
use smooth_core::looks::Looks;
use smooth_core::toast::{face, lines, link, Face};
use std::collections::HashSet;
use std::ffi::CStr;
use std::fs::File;
use std::path::PathBuf;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, SystemTime};
use windows::core::*;
use windows::UI::Notifications::Management::*;
use windows::UI::Notifications::*;

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub id: u32,
    pub app: String,
    pub aumid: String,
    pub title: String,
    pub body: String,
    /// Seconds since 1970, UTC.
    pub at: i64,
    pub face: Option<Face>,
    /// Where a click leads, when the notification says so itself.
    pub link: Option<String>,
    pub discord_args: Option<String>,
}
pub const WHATSAPP:&str="5319275A.WhatsAppDesktop_cv1g1gvanyjgm!App";
pub const DISCORD: &str = "com.squirrel.Discord.Discord";

fn discord_args(sender: &str, xml: &str) -> Option<String> {
    (sender.eq_ignore_ascii_case(DISCORD)||sender.eq_ignore_ascii_case(WHATSAPP)).then(|| smooth_core::toast::foreground_args(xml)).flatten()
}

#[test]
fn only_registered_apps_can_supply_native_clicks() {
    let xml = "<toast launch='chat'/>";
    assert_eq!(discord_args(DISCORD, xml).as_deref(), Some("chat"));
    assert_eq!(discord_args(WHATSAPP,xml).as_deref(),Some("chat"));
    assert_eq!(discord_args("browser", xml), None);
}

/// Use the same local handler as the Windows toast. No shell or URL parsing.
pub fn open_chat(whatsapp:bool,args: String) {
    crate::util::thread("chat-click", move || {
        use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_LOCAL_SERVER};
        use windows::Win32::UI::Notifications::INotificationActivationCallback;
        let (app,clsid)=if whatsapp {
            (WHATSAPP,GUID::from_u128(0xbebd6a5e_1b14_4a57_a195_c772d28b6d15))
        } else {(DISCORD,GUID::from_u128(0x80756aee_2695_4667_b1e0_151aff3559b1))};
        let result = unsafe {
            CoCreateInstance::<_, INotificationActivationCallback>(&clsid, None, CLSCTX_LOCAL_SERVER)
                .and_then(|handler| handler.Activate(&HSTRING::from(app), &HSTRING::from(args), &[]))
        };
        if result.is_err() {
            crate::apps::launch(app, false);
        }
    });
}

impl Note {
    pub fn whatsapp(&self) -> bool {
        [&self.app, &self.aumid].iter().any(|s| s.as_bytes().windows(8).any(|w| w.eq_ignore_ascii_case(b"whatsapp")))
            || self.link.as_deref().is_some_and(|s| s.starts_with("https://web.whatsapp.com/"))
            || self.body.lines().any(|s| s.trim().eq_ignore_ascii_case("web.whatsapp.com"))
    }

    pub fn hide_message(&mut self) {
        if self.whatsapp() {
            self.title = self.title.split(['\n', '\r', ':', '：']).next().unwrap_or("").trim().to_owned();
            if self.title.is_empty() { self.title = "WhatsApp".into(); }
            self.body.clear();
            self.app = "WhatsApp".into();
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum Event {
    /// Windows does not let us read them.
    Denied,
    /// Everything there is, and which of it is new.
    All(Vec<Note>, Vec<u32>),
    DiscordSignal,
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Look,
    Remove(u32),
    Clear,
}

/// The list that Windows itself keeps.
fn database() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join(r"Microsoft\Windows\Notifications\wpndatabase.db"))
}
type Stamp = (u64, SystemTime);
/// Changes whenever a notification comes or goes, and costs next to nothing to ask for. The time in the
/// folder lags behind, only an open file tells the real one.
fn stamp() -> Option<(Stamp, Option<Stamp>)> {
    let of = |p: PathBuf| {
        let m = File::open(p).ok()?.metadata().ok()?;
        Some((m.len(), m.modified().ok()?))
    };
    let db = database()?;
    // New entries go to a second file first, which is not always there.
    Some((of(db.clone())?, of(db.with_extension("db-wal"))))
}

/// Read them from the list that Windows itself keeps. The official way to the words of a notification brings
/// some builds of Windows 11 down, along with whoever asked, as soon as there are three of them. It also leaves
/// out the pictures. `None` when the list cannot be read or looks different than expected. `known` are those
/// from the last time.
fn read(ids: &[u32], known: &[Note]) -> Option<Vec<Note>> {
    const ONE: &CStr = c"SELECT n.Payload, h.PrimaryId, n.ArrivalTime FROM Notification n JOIN NotificationHandler h ON h.RecordId = n.HandlerId WHERE n.Id = ?1 ORDER BY n.ArrivalTime DESC LIMIT 1";
    if ids.is_empty() { return Some(Vec::new()); }
    let db = Db::open(&database()?)?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let Some([xml, sender, at]) = db.rows(ONE, *id as i64)?.pop().and_then(|r| <[String; 3]>::try_from(r).ok()) else { continue };
        let mut lines = lines(&xml);
        let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
        out.push(Note {
            id: *id,
            app: known.iter().find(|n| n.aumid == sender).map_or_else(|| crate::apps::sender_name(&sender), |n| n.app.clone()),
            discord_args: discord_args(&sender, &xml),
            aumid: sender,
            title,
            body: lines.join("\n"),
            at: at.parse::<i64>().unwrap_or(0) / 10_000_000 - 11_644_473_600,
            face: face(&xml),
            link: link(&xml),
        });
    }
    Some(out)
}
/// The official way, in case the other one stops working.
fn ask(n: &UserNotification) -> Result<Note> {
    // Windows does not say who sent it when the program was not installed as a package.
    let info = n.AppInfo().ok();
    let mut lines = vec![];
    for b in n.Notification()?.Visual()?.Bindings()? {
        for t in b.GetTextElements()? {
            let t = t.Text()?.to_string();
            if !t.trim().is_empty() {
                lines.push(t.trim().to_string());
            }
        }
    }
    let title = if lines.is_empty() { String::new() } else { lines.remove(0) };
    Ok(Note {
        id: n.Id()?,
        app: info.as_ref().and_then(|i| i.DisplayInfo().ok()?.DisplayName().ok()).map(|s| s.to_string()).unwrap_or_default(),
        aumid: info.and_then(|i| i.AppUserModelId().ok()).map(|s| s.to_string()).unwrap_or_default(),
        title,
        body: lines.join("\n"),
        at: n.CreationTime()?.UniversalTime / 10_000_000 - 11_644_473_600,
        face: None,
        link: None,
        discord_args: None,
    })
}

/// Removing or clearing a notification through the listener does not always take: Windows keeps handing
/// the same ones back, so they would reappear. We remember the ids the user got rid of and leave them out
/// until Windows drops them for good. `present` are the ids it lists now; `cleared` means the user just
/// cleared everything.
fn discord_stamp()->Option<u64>{
    use windows::Win32::System::Registry::HKEY_CURRENT_USER;
    let bytes=crate::util::reg_bytes(HKEY_CURRENT_USER,
        r"Software\Microsoft\Windows\CurrentVersion\Notifications\Settings\com.squirrel.Discord.Discord",
        "LastNotificationAddedTime")?;
    Some(u64::from_le_bytes(bytes.try_into().ok()?))
}

#[derive(Default)]
struct DiscordPulse {
    stamp:Option<u64>,
    pending:Option<std::time::Instant>,
    delivered:Option<std::time::Instant>,
}
impl DiscordPulse {
    fn poll(&mut self,stamp:Option<u64>,now:std::time::Instant){
        if let Some(v)=stamp {
            if self.stamp!=Some(v) && self.delivered.is_none_or(|t|now.duration_since(t)>Duration::from_millis(600)){
                self.pending=Some(now);
            }
            self.stamp=Some(v);
        }
    }
    fn fallback(&mut self,delivered:bool,now:std::time::Instant)->bool {
        if delivered {self.pending=None;self.delivered=Some(now);}
        if self.pending.is_some_and(|t|now.duration_since(t)>=Duration::from_millis(900)) {
            let t=self.pending.take().unwrap();
            return now.duration_since(t)<Duration::from_secs(5)
        }
        false
    }
}
#[test]
fn discord_fallback_is_once_and_only_when_the_toast_was_missed(){
    let t=std::time::Instant::now();
    let mut p=DiscordPulse{stamp:Some(1),..Default::default()};
    p.poll(Some(1),t);
    assert!(!p.fallback(false,t));
    p.poll(Some(2),t);
    assert!(!p.fallback(true,t));
    let later=t+Duration::from_secs(1);
    assert!(!p.fallback(false,later));
    p.poll(Some(3),later);
    assert!(!p.fallback(false,later));
    assert!(p.fallback(false,later+Duration::from_secs(1)));
    assert!(!p.fallback(false,later+Duration::from_secs(2)));
}

fn is_new(n:&Note, last:&[Note])->bool {
    let Some(old)=last.iter().find(|v|v.id==n.id) else{return true};
    // Discord can update a toast in place. Metadata enrichment is not another message.
    n.at>old.at || (n.at==old.at && n.aumid==old.aumid &&
        (n.aumid.eq_ignore_ascii_case(DISCORD)||n.aumid.eq_ignore_ascii_case(WHATSAPP)) &&
        (n.title!=old.title || n.body!=old.body))
}

#[test]
fn same_id_new_chat_and_metadata_refresh(){
    let note=Note{id:9,app:String::new(),aumid:DISCORD.into(),title:"Test".into(),body:"First".into(),at:12,face:None,link:None,discord_args:None};
    let mut next=note.clone();
    let before=std::slice::from_ref(&note);
    next.discord_args=Some("chat".into());
    assert!(!is_new(&next,before));
    next.body="Second".into();
    assert!(is_new(&next,before));
    next.body=note.body.clone();
    next.at+=1;
    assert!(is_new(&next,before));
}

fn still_gone(gone: &mut HashSet<u32>, present: &[u32], cleared: bool) {
    if cleared {
        gone.extend(present.iter().copied());
    }
    // Once Windows forgets one, so do we, so a later notification may reuse its id.
    gone.retain(|id| present.contains(id));
}

pub fn start(post: Post<Event>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    crate::util::thread("notifications", move || {
        let Ok(l) = UserNotificationListener::Current() else { return post(Event::Denied) };
        let allowed = |s: Result<UserNotificationListenerAccessStatus>| s.is_ok_and(|s| s == UserNotificationListenerAccessStatus::Allowed);
        if !allowed(l.GetAccessStatus()) && !allowed(l.RequestAccessAsync().and_then(|a| a.join())) {
            post(Event::Denied);
        }
        let mut last: Vec<Note> = vec![];
        // What there was at the last look, words or not.
        let mut late=0u32;
        let mut seen: Option<HashSet<u32>> = None;
        // The ones the user removed or cleared, kept out until Windows stops listing them.
        let mut gone: HashSet<u32> = HashSet::new();
        // Still to be done, if the look right after it fails.
        let mut cleared = false;
        let mut looks = Looks::default();
        let mut pulse=DiscordPulse{stamp:discord_stamp(),..Default::default()};
        let mut first=true;
        loop {
            // The change event only works for packaged apps, so look every now and then. Every notification
            // there is costs several calls into another process, so ask first whether anything was written.
            match rx.recv_timeout(if std::mem::take(&mut first) { Duration::ZERO } else {Duration::from_millis(500)}) {
                Ok(Cmd::Remove(id)) => {
                    let _ = l.RemoveNotification(id);
                    gone.insert(id);
                    looks.again();
                }
                Ok(Cmd::Clear) => {
                    let _ = l.ClearNotifications();
                    cleared = true;
                    looks.again();
                }
                Ok(Cmd::Look) => looks.again(),
                Err(RecvTimeoutError::Timeout) => {}
                Err(_) => break,
            }
            // Before the look: what is written during it counts for the next one.
            pulse.poll(discord_stamp(),std::time::Instant::now());
            if pulse.pending.is_some(){looks.again();}
            if !looks.due(stamp()) {
                continue;
            }
            if !allowed(l.GetAccessStatus()) {
                pulse.pending=None;
                looks.again();
                continue;
            }
            let Ok(list) = l.GetNotificationsAsync(NotificationKinds::Toast).and_then(|a| a.join()) else {
                looks.again();
                continue;
            };
            let ids: Vec<u32> = (&list).into_iter().filter_map(|n| n.Id().ok()).collect();
            still_gone(&mut gone, &ids, cleared);
            cleared = false;
            let mut now = match read(&ids, &last) {
                Some(v) => v,
                None if late < 5 => {
                    late += 1;
                    looks.again();
                    continue;
                }
                None => list.into_iter().filter_map(|n| ask(&n).ok()).collect(),
            };
            // One that is not written down yet is there the next time. If it never is, that is that.
            late = if now.len() < ids.len() && late < 5 { late + 1 } else { 0 };
            if late!=0 {looks.again();}
            now.retain(|n| !n.title.is_empty() || !n.body.is_empty());
            // Leave out the ones the user got rid of, so a closed panel stays cleared.
            now.retain(|n| !gone.contains(&n.id));
            now.sort_by_key(|n| std::cmp::Reverse(n.at));
            let ids: HashSet<u32> = now.iter().map(|n| n.id).collect();
            // What was there before we started is not news.
            let new = if seen.is_some() {
                now.iter().filter(|n|is_new(n,&last)).map(|n|n.id).collect()
            } else {vec![]};
            let delivered=now.iter().any(|n|new.contains(&n.id) && n.aumid.eq_ignore_ascii_case(DISCORD));
            if pulse.fallback(delivered,std::time::Instant::now()) {post(Event::DiscordSignal);}
            seen = Some(ids);
            if now != last {
                last = now.clone();
                post(Event::All(now, new));
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "checks only permission and counts on the local desktop"]
    fn discord_delivery_status() {
        let l=UserNotificationListener::Current().unwrap();
        let allowed=l.GetAccessStatus().unwrap()==UserNotificationListenerAccessStatus::Allowed;
        println!("Notification access allowed={allowed}");
        if !allowed {return}
        let list=l.GetNotificationsAsync(NotificationKinds::Toast).unwrap().join().unwrap();
        let db=Db::open(&database().unwrap()).unwrap();
        let mut discord=0;
        for n in &list {
            let rows=db.rows(c"SELECT 1 FROM Notification n JOIN NotificationHandler h ON h.RecordId=n.HandlerId WHERE n.Id=?1 AND lower(h.PrimaryId)='com.squirrel.discord.discord'",n.Id().unwrap() as i64).unwrap();
            discord+=usize::from(!rows.is_empty());
        }
        println!("Visible to listener: {} total, {discord} Discord",list.Size().unwrap());
    }

    #[test]
    fn cleared_notifications_stay_gone_until_windows_drops_them() {
        let mut gone = HashSet::new();
        // The user clears while 1, 2 and 3 are listed: all are remembered.
        still_gone(&mut gone, &[1, 2, 3], true);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows keeps handing the same ones back: still left out, so the reopened panel is empty.
        still_gone(&mut gone, &[3, 2, 1], false);
        assert_eq!(gone, HashSet::from([1, 2, 3]));
        // Windows finally drops 2: forgotten, the other two stay out.
        still_gone(&mut gone, &[1, 3], false);
        assert_eq!(gone, HashSet::from([1, 3]));
        // A genuinely new notification is not held back.
        still_gone(&mut gone, &[1, 3, 4], false);
        assert!(!gone.contains(&4));
        // Once they all leave, nothing is remembered and an id may be reused.
        still_gone(&mut gone, &[], false);
        assert!(gone.is_empty());
    }

    #[test]
    fn one_removed_notification_does_not_come_back() {
        // The user dismissed 7 while 7 and 8 were listed.
        let mut gone = HashSet::from([7]);
        still_gone(&mut gone, &[7, 8], false);
        assert!(gone.contains(&7), "held back while Windows still lists it");
        still_gone(&mut gone, &[8], false);
        assert!(gone.is_empty(), "forgotten once Windows drops it");
    }
}
