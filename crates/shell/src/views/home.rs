//! The pill's main panel: music, timer, things kept, the day.
use super::bar::{glyph_of, greeting, music_color};
use crate::state::*;
use crate::ui::*;
use smooth_compose::Align;
use smooth_core::date::{clock, countdown, minutes};
use smooth_core::i18n::{capital, long_date, tr, weekday_short};
use smooth_core::stash::StashKind;
use smooth_core::{rect, Rect};

const W: f32 = 456.0;
const PAD: f32 = 18.0;
const LIST: f32 = 186.0;
/// The player, with the volume in its last row.
const MEDIA: f32 = 142.0;

fn tabs(st: &State) -> Vec<Tab> {
    let h = &st.cfg.home;
    [(h.stash, Tab::Stash), (h.todo, Tab::Todo), (h.notifications, Tab::Notes)].into_iter().filter(|t| t.0).map(|t| t.1).collect()
}
/// The tab on show; the chosen one may have been switched off.
fn tab(st: &State) -> Option<Tab> {
    let t = tabs(st);
    t.iter().copied().find(|x| *x == st.tab).or(t.first().copied())
}
fn weeks(st: &State) -> usize {
    if !st.month {
        return 1;
    }
    let first = smooth_core::date::Date::new(st.day.y, st.day.m, 1);
    let start = first.week_start(st.cfg.general.week_starts_monday);
    ((first.days() - start.days()) as usize + first.month_len() as usize).div_ceil(7)
}
fn agenda_height(st: &State) -> f32 {
    let n = st.agenda(st.day).len();
    if n == 0 {
        40.0
    } else {
        n.min(4) as f32 * 40.0
    }
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    let h = &st.cfg.home;
    if st.alarm_day.is_some(){return (W,542.0_f32.min(ctx.h-24.));}
    let mut y = PAD + 50.0 + 12.0;
    if h.media && st.track.is_some() {
        if st.lyrics.expanded {return (W, (y+MEDIA+306.+PAD).min(ctx.h-24.));}
        y += MEDIA + 10.0 + 42.;
    }
    if h.timer {
        y += 52.0 + 10.0;
    }
    if tab(st).is_some() {
        y += 36.0 + 10.0 + LIST + 10.0;
    }
    if h.calendar {
        y += 34.0 + 22.0 + weeks(st) as f32 * 40.0 + 8.0 + agenda_height(st) + 8.0 + 40.0 + PAD - 4.0;
    }
    (W, y.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let h = &st.cfg.home;
    let mut a = ui.p.area().inset(PAD, PAD);
    if let Some(day)=st.alarm_day {alarm_form(ui,a,day);return;}
    let mut head = a.cut_top(50.0);
    a.cut_top(12.0);
    let set = head.cut_right(36.0);
    ui.icon_button(set.center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    if let Some(r) = st.update.newer() {
        let b = head.cut_right(36.0).center(30.0, 30.0);
        ui.p.fill(b, 15.0, c.accent.alpha(0.18));
        ui.p.icon(g::DOWNLOAD, b, 14.0, c.accent);
        ui.spot(b, &tr("Update to {}").replace("{}", &r.version.to_string()), 15.0, Act::Open(What::Update));
        head.cut_right(8.0);
    }
    let time = st.clock(minutes(st.now));
    let w = ui.p.measure(&time, 30.0, 600) + 6.0;
    ui.right(&time, head.cut_right(w), 30.0, 600, c.text);
    head.cut_right(10.0);
    ui.text(&greeting(st), rect(head.x, head.y + 2.0, head.w, 26.0), 19.0, 600, c.text);
    ui.text(&capital(&long_date(st.today())), rect(head.x, head.y + 28.0, head.w, 18.0), 12.5, 400, c.dim);

    if h.media && st.track.is_some() {
        let bottom=h.music_bottom;
        let player=if bottom {a.cut_bottom(MEDIA)} else {a.cut_top(MEDIA)};
        media(ui,player);
        if st.lyrics.expanded {
            if bottom {a.cut_bottom(8.);}
            lyric_panel(ui,a); return;
        }
        let row=if bottom {
            a.cut_bottom(4.);
            a.cut_bottom(38.)
        } else {
            a.cut_top(4.);
            a.cut_top(38.)
        };
        let t=st.track.as_ref().unwrap();
        let caption=st.lyrics.active(t.now()).unwrap_or(if st.lyrics.loading {"Loading lyrics…"}else if st.lyrics.lines.is_empty() {st.lyrics.status}else{"Synced lyrics"});
        ui.p.fill(row,13.,music_color(st).alpha(0.10));
        spectrum(ui,rect(row.x+13.,row.y+7.,48.,24.));
        let area=rect(row.x+74.,row.y+6.,row.w-110.,row.h-12.);
        let now=t.now();
        if let Some(i)=st.lyrics.current(now).filter(|i|!st.lyrics.lines[*i].1.is_empty()) {super::bar::sing(ui,area,i,now,13.,600,false,music_color(st));} else {ui.text(caption,area,13.,600,c.text);}
        ui.center("›",rect(row.right()-34.,row.y,30.,row.h),21.,500,music_color(st));
        ui.spot(row,"Show synced lyrics",13.,Act::Lyrics(true)).detail=caption.to_string();
        if bottom {a.cut_bottom(10.);} else {a.cut_top(10.);}
    }
    if h.timer {
        timer(ui, a.cut_top(52.0));
        a.cut_top(10.0);
    }
    if let Some(on) = tab(st) {
        let items: Vec<_> = tabs(st)
            .into_iter()
            .map(|t| {
                let (name, n) = match t {
                    Tab::Stash => (tr("Stash"), 0),
                    Tab::Todo => (tr("To do"), st.todos.iter().filter(|t| !t.done).count()),
                    Tab::Notes => (tr("Notifications"), st.unread()),
                };
                (if n > 0 { format!("{name}  {n}") } else { name.to_string() }, t == on, Act::Tab(t))
            })
            .collect();
        ui.segments(a.cut_top(36.0), &items);
        a.cut_top(10.0);
        let mut list = a.cut_top(LIST);
        a.cut_top(10.0);
        if on == Tab::Todo {
            ui.field(list.cut_bottom(36.0), Field::Todo, tr("Add a to-do"), Some(g::ADD), 13.0);
            list.cut_bottom(6.0);
        }
        let rows = rows(st, on);
        if rows == 0 {
            match on {
                Tab::Stash => ui.empty(list, g::STASH, tr("Nothing here yet"), tr("What you copy waits here for you")),
                Tab::Todo => ui.empty(list, g::TODO, tr("All done"), tr("Write down what you must not forget")),
                Tab::Notes if st.notes_denied => {
                    ui.empty(rect(list.x, list.y, list.w, list.h - 40.0), g::BELL, tr("Windows is not sharing notifications"), tr("Allow access in Windows settings"));
                    let b = rect(list.cx() - 80.0, list.bottom() - 44.0, 160.0, 32.0);
                    ui.button(b, None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-notifications".into()));
                }
                Tab::Notes => ui.empty(list, g::BELL, tr("No notifications"), tr("Enjoy the quiet")),
            }
        } else {
            let extra = if on == Tab::Todo { 0.0 } else { 34.0 };
            ui.out.body = Some((list, rows as f32 * row_height(on) + extra));
        }
    }
    if h.calendar {
        if h.music_bottom && h.media && st.track.is_some() {
            if a.h>=96. { calendar(ui,a); }
        } else {calendar(ui,a);}
    }
}

fn player_target(st: &State, source: &str) -> Option<Act> {
    if source.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    if let Some(id) = smooth_core::tasks::media_owner(source, windows) {
        return Some(Act::App(id.to_owned()));
    }
    let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
    let idx = smooth_core::tasks::match_app(source, source, &apps)?;
    Some(Act::Launch(st.apps[idx].id.clone()))
}

fn media(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = &st.track else { return };
    let tint = music_color(st);
    let open = player_target(st, &t.app);
    ui.p.fill_gradient(r, 18.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.07))], true);
    let mut a = r.inset(12.0, 12.0);
    volume(ui, a.cut_bottom(20.0), tint);
    a.cut_bottom(6.0);
    let cover = a.cut_left(92.0);
    match &st.cover {
        Some(k) => ui.p.image(&k.1, cover, 13.0, 1.0),
        None => {
            ui.p.fill(cover, 13.0, c.track);
            ui.picture(&IconRef::App(t.app.clone()), cover.center(44.0, 44.0));
        }
    }
    if let Some(act) = &open {
        let s = ui.spot(cover, tr("Open"), 13.0, act.clone());
        s.detail = t.title.clone();
    }
    a.cut_left(14.0);
    let mut top = a.cut_top(40.0);
    if t.sources > 1 {
        let b = top.cut_right(30.0);
        ui.icon_button(rect(b.x, b.y, 28.0, 28.0), g::CAST, tr("Another player"), Act::Media(smooth_platform::media::Cmd::Other));
    }
    let artist = if t.artist.is_empty() { tr("Unknown artist") } else { &t.artist };
    ui.text(&t.title, rect(top.x, top.y, top.w, 21.0), 14.5, 600, c.text);
    ui.text(artist, rect(top.x, top.y + 20.0, top.w, 18.0), 12.5, 400, c.dim);
    if let Some(act) = open {
        let tw = ui.p.measure(&t.title, 14.5, 600).max(ui.p.measure(artist, 12.5, 400));
        let hit = rect(top.x - 4.0, top.y, (tw + 8.0).min(top.w + 4.0), top.h);
        let s = ui.spot(hit, tr("Open"), 8.0, act);
        s.detail = t.title.clone();
    }
    let mut keys = a.cut_bottom(32.0);
    let now = t.now();
    if t.duration > 0.0 {
        let line = rect(a.x, a.y + 3.0, a.w, 14.0);
        let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
        let v = (now / t.duration) as f32;
        ui.p.fill(bar, 2.0, c.track);
        ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
        if t.can_seek {
            ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
            let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
            s.role = Role::Slider;
            s.glow = None;
            s.value = v;
        }
        let w = 56.0;
        ui.text(&countdown(now as i64), keys.cut_left(w), 11.5, 400, c.dim);
        ui.right(&countdown(t.duration as i64), keys.cut_right(w), 11.5, 400, c.dim);
    }
    use smooth_platform::media::Cmd;
    transport_keys(ui, keys, t.playing, t.can_prev.then_some(Cmd::Prev), Some(Cmd::Toggle), t.can_next.then_some(Cmd::Next));
}

/// How loud the player is: by its own volume if it has a way to that, else in the mixer. If it cannot be told apart, how loud everything is.
fn volume(ui: &mut Ui, mut r: Rect, tint: smooth_core::color::Color) {
    let (st, c) = (ui.st, ui.c);
    let (level, muted, name, mute, slide) = match (st.spotifast_volume(), st.player_session()) {
        (Some(v), _) => (v, v <= 0.0, if st.spotify_player() {"Spotify"}else{"Spotifast"}.to_string(), Act::MuteSpotifast, Slide::Spotifast),
        (_, None) if st.spotify_player() => {
            ui.text("Spotify · Esperando audio",r,12.0,500,c.dim);
            return;
        }
        (_, Some(s)) => (s.volume, s.muted, if st.spotify_player() {"Spotify".to_owned()} else {st.app_name(&s.exe)}, Act::MuteApp(s.exe.clone(), !s.muted), Slide::App(s.exe.clone())),
        _ => (st.sound.volume, st.sound.muted, String::new(), Act::Mute, Slide::Volume),
    };
    let v = if muted { 0.0 } else { level.clamp(0.0, 1.0) };
    if st.spotify_player() {let direct=st.spotifast_volume().is_some();ui.text(if direct {"Spotify"}else{"Spotify · Windows"},r.cut_left(if direct {49.}else{106.}),11.5,600,c.dim);}
    let icon = r.cut_left(24.0);
    ui.p.icon(glyph_of(level, muted), icon, 14.0, c.dim);
    let s = ui.spot(icon, if muted { tr("Unmute") } else { tr("Mute") }, 8.0, mute);
    s.role = Role::Toggle(muted);
    s.detail = name.clone();
    ui.right(&smooth_core::i18n::percent((v * 100.0).round() as u8), r.cut_right(40.0), 11.5, 400, c.dim);
    r.cut_left(10.0);
    r.cut_right(4.0);
    let line = r.center(r.w, 16.0);
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), 4.0), 2.0, tint);
    ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, tint.mix(c.text, 0.3));
    let s = ui.spot(line, tr("Volume"), 0.0, Act::Slide(slide));
    s.role = Role::Slider;
    s.glow = None;
    s.value = v;
    s.detail = name;
}

pub(super) fn transport_keys(
    ui: &mut Ui,
    keys: Rect,
    playing: bool,
    prev: Option<smooth_platform::media::Cmd>,
    toggle: Option<smooth_platform::media::Cmd>,
    next: Option<smooth_platform::media::Cmd>,
) {
    let c = ui.c;
    let m = keys.center(128.0, 32.0);
    let [p, k, n] = [0.0, 48.0, 96.0].map(|x| rect(m.x + x, m.y, 32.0, 32.0));
    if let Some(cmd) = prev {
        ui.icon_button(p, g::PREV, tr("Previous"), Act::Media(cmd));
    }
    if let Some(cmd) = toggle {
        ui.p.circle(k.cx(), k.cy(), 16.0, c.text);
        let ink = if c.dark { smooth_core::color::rgb(0x111114) } else { smooth_core::color::Color::WHITE };
        ui.p.icon(if playing { g::PAUSE } else { g::PLAY }, k, 14.0, ink);
        ui.spot(k, if playing { tr("Pause") } else { tr("Play") }, 16.0, Act::Media(cmd));
    }
    if let Some(cmd) = next {
        ui.icon_button(n, g::NEXT, tr("Next"), Act::Media(cmd));
    }
}

fn timer(ui: &mut Ui, r: Rect) {
    let (st, c) = (ui.st, ui.c);
    ui.card(r);
    let mut a = r.inset(10.0, 9.0);
    if let Some(t) = &st.timer {
        let left = t.left().as_secs_f32();
        let ring = a.cut_left(34.0);
        ui.p.ring(ring.cx(), ring.cy(), 13.0, 3.2, left / t.total.max(1) as f32, c.accent, c.track);
        a.cut_left(10.0);
        ui.text(&countdown(left.ceil() as i64), a.cut_left(86.0), 20.0, 600, c.text);
        ui.icon_button(a.cut_right(34.0), g::CLOSE, tr("End"), Act::TimerStop);
        a.cut_right(4.0);
        let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
        ui.icon_button(a.cut_right(34.0), gl, l, Act::TimerPause);
        ui.text(if t.focus { tr("Focus: alerts are quiet") } else { tr("Timer") }, a, 12.5, 400, c.dim);
        return;
    }
    let focus = a.cut_right(118.0);
    let m = st.cfg.home.focus_minutes;
    ui.button(focus, Some(g::FOCUS), &format!("{} {m}", tr("Focus")), Kind::Primary, Act::Focus);
    a.cut_right(8.0);
    for n in [15, 5] {
        ui.button(a.cut_right(if n > 9 { 62.0 } else { 55.0 }), None, &format!("{n} {}", tr("min")), Kind::Normal, Act::Timer(n * 60)).label = format!("{} {n} {}", tr("Timer"), tr("min"));
        a.cut_right(6.0);
    }
    ui.spot(a, tr("Set a timer"), 10.0, Act::Field(Field::Timer)).role = Role::Field;
    ui.p.icon(g::TIMER, a.cut_left(20.0), 15.0, c.dim);
    a.cut_left(6.0);
    ui.edit(a, Field::Timer, tr("Timer: 1h 30…"), 13.0);
}

fn rows(st: &State, t: Tab) -> usize {
    match t {
        Tab::Stash => st.stash.items.len(),
        Tab::Todo => st.todos.len(),
        Tab::Notes => st.notes.len(),
    }
}
fn row_height(t: Tab) -> f32 {
    match t {
        Tab::Stash => 46.0,
        Tab::Todo => 36.0,
        Tab::Notes => 62.0,
    }
}
pub fn ago(st: &State, utc: i64) -> String {
    let s = (super::bar::utc(st) - utc).max(0);
    match s {
        0..=59 => tr("now").into(),
        60..=3599 => format!("{} {}", s / 60, tr("min")),
        3600..=86399 => format!("{} {}", s / 3600, tr("h")),
        _ => smooth_core::i18n::plural((s / 86400) as u64, "day", "days"),
    }
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let Some(t) = tab(st) else { return };
    let mut a = ui.p.area();
    let h = row_height(t);
    match t {
        Tab::Stash => {
            for i in &st.stash.items {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let title = super::clips::title(i);
                let sub = if matches!(i.kind, StashKind::Code { .. }) { super::clips::about(i) } else { String::new() };
                let s = ui.spot(hit, &format!("{}: {title}", tr("Copy")), 12.0, Act::StashCopy(i.id));
                s.alt = Act::Open(What::Menu(Menu::Stash(i.id)));
                s.take = Some(i.id);
                r.cut_left(6.0);
                super::clips::tile(ui, i, r.cut_left(34.0).center(34.0, 34.0), 9.0);
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Delete"), Act::StashDelete(i.id));
                if i.pinned {
                    ui.p.icon(g::PIN, r.cut_right(20.0), 12.0, c.accent);
                }
                ui.right(&ago(st, i.at), r.cut_right(58.0), 11.5, 400, c.faint);
                r.cut_right(8.0);
                if sub.is_empty() {
                    ui.text(&title, r, 13.0, 400, c.text);
                } else {
                    ui.text(&title, rect(r.x, r.y + 5.0, r.w, 20.0), 14.0, 600, c.text);
                    ui.text(&sub, rect(r.x, r.y + 24.0, r.w, 16.0), 11.5, 400, c.dim);
                }
            }
            let [more, clear] = a.center(a.w.min(340.0), 28.0).columns(2, 8.0)[..] else { return };
            ui.button(more, None, tr("Show everything"), Kind::Quiet, Act::Open(What::Clips));
            ui.button(clear, None, tr("Clear everything"), Kind::Quiet, Act::StashClear);
        }
        Tab::Todo => {
            for (i, t) in st.todos.iter().enumerate() {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                let s = ui.spot(hit, &t.text, 10.0, Act::TodoDone(i));
                s.role = Role::Toggle(t.done);
                r.cut_left(8.0);
                let b = r.cut_left(20.0).center(18.0, 18.0);
                if t.done {
                    ui.p.fill(b, 6.0, c.accent);
                    ui.p.icon(g::CHECK, b, 11.0, c.on_accent);
                } else {
                    ui.p.stroke(b, 6.0, 1.6, c.faint);
                }
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::TodoDelete(i));
                ui.text(&t.text, r, 13.0, 400, if t.done { c.faint } else { c.text });
            }
        }
        Tab::Notes => {
            for n in &st.notes {
                let mut r = a.cut_top(h);
                let hit = rect(r.x, r.y + 1.0, r.w, h - 2.0);
                ui.spot(hit, &format!("{}: {}. {}", n.app, n.title, n.body), 12.0, Act::notification(n));
                r.cut_left(8.0);
                ui.sender(n, r.cut_left(34.0).center(32.0, 32.0));
                r.cut_left(10.0);
                ui.icon_button(r.cut_right(30.0).center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
                ui.right(&ago(st, n.at), rect(r.right() - 60.0, r.y + 8.0, 56.0, 16.0), 11.5, 400, c.faint);
                ui.text(&n.title, rect(r.x, r.y + 6.0, r.w - 64.0, 20.0), 13.0, 600, c.text);
                let body = if n.body.is_empty() { n.app.clone() } else { n.body.replace('\n', " ") };
                ui.p.text(&body, rect(r.x, r.y + 25.0, r.w, 32.0), smooth_compose::TextStyle { size: 12.0, weight: 400, align: Align::Left, color: c.dim, wrap: true });
            }
            ui.button(a.center(170.0, 28.0), None, tr("Clear everything"), Kind::Quiet, Act::NotesClear);
        }
    }
}

fn calendar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let monday = st.cfg.general.week_starts_monday;
    let today = st.today();
    let mut head = a.cut_top(34.0);
    let step = |n: i64| Act::Day(if st.month { st.day.add_months(n as i32) } else { st.day.add(n * 7) });
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Later"), step(1));
    ui.icon_button(head.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Earlier"), step(-1));
    if st.day != today {
        ui.button(head.cut_right(68.0).inset(2.0, 3.0), None, tr("Today"), Kind::Normal, Act::Day(today));
    }
    let title = smooth_core::i18n::month_year(st.day);
    let w = ui.p.measure(&title, 14.0, 600) + 34.0;
    let mut t = head.cut_left(w);
    ui.spot(t.inset(-4.0, 3.0), tr("Whole month"), 9.0, Act::Month).role = Role::Toggle(st.month);
    ui.p.icon(g::DOWN, t.cut_right(20.0), 10.0, c.dim);
    ui.text(&title, t, 14.0, 600, c.text);

    let first = if st.month { smooth_core::date::Date::new(st.day.y, st.day.m, 1) } else { st.day }.week_start(monday);
    let names = a.cut_top(22.0).columns(7, 4.0);
    for (i, r) in names.into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'), r, 11.5, 400, c.faint);
    }
    let compact=st.cfg.home.music_bottom && st.cfg.home.media && st.track.is_some() && a.h<82.+agenda_height(st);
    let row_h=if compact { (a.h/weeks(st) as f32).min(40.) } else if st.cfg.home.music_bottom && st.cfg.home.media && st.track.is_some() {
        ((a.h-8.-agenda_height(st)-8.-40.)/weeks(st) as f32).clamp(1.,40.)
    } else {40.};
    for week in 0..weeks(st) {
        for (i, r) in a.cut_top(row_h).inset(0.0, 1.0).columns(7, 4.0).into_iter().enumerate() {
            let d = first.add((week * 7 + i) as i64);
            let on = d == st.day;
            let q = r.center(36.0, row_h.min(36.));
            if on {
                ui.p.fill(q, 12.0, c.accent);
            } else if d == today {
                ui.p.stroke(q, 12.0, 1.5, c.accent);
            }
            let col = if on {
                c.on_accent
            } else if st.month && d.m != st.day.m {
                c.faint
            } else {
                c.text
            };
            ui.center(&d.d.to_string(), rect(q.x, q.y - 1.0, q.w, q.h - 4.0), 13.5, 600, col);
            for k in 0..st.agenda(d).len().min(3) {
                let n = st.agenda(d).len().min(3) as f32;
                ui.p.circle(q.cx() + (k as f32 - (n - 1.0) / 2.0) * 5.0, q.bottom() - 6.5, 1.7, if on { c.on_accent } else { c.accent });
            }
            ui.spot(q, &long_date(d), 12.0, Act::Day(d)).role = Role::Radio(on);
        }
    }
    if compact {return;}
    a.cut_top(8.0);
    let list = st.agenda(st.day);
    if list.is_empty() {
        ui.text(tr("Nothing planned"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.dim);
    }
    for (i, (start, end, title, place, own)) in list.iter().take(4).enumerate() {
        let mut r = a.cut_top(40.0).inset(0.0, 2.0);
        ui.p.fill(r, 11.0, c.card);
        let alarm=own.and_then(|i|st.own.get(i)).and_then(|e|e.alarm.as_ref());
        let all_day = alarm.is_none() && (end - start >= 86400 || minutes(*start) == 0 && (own.is_some() || end > start && minutes(*end) == 0));
        let past = if all_day { st.day < today } else { *end.max(start) < st.now };
        ui.p.fill(rect(r.x + 7.0, r.y + 8.0, 3.0, r.h - 16.0), 1.5, if past { c.faint } else { c.accent });
        r.cut_left(18.0);
        let when = if all_day { tr("All day").to_string() } else { clock(minutes(*start), if alarm.is_some() {st.cfg.home.alarm_24h} else {st.h24()}) };
        ui.text(&when, r.cut_left(62.0), 12.5, 600, c.dim);
        if let Some(k) = own {
            ui.icon_button(r.cut_right(32.0).center(26.0, 26.0), g::CLOSE, tr("Delete"), Act::EventDelete(*k));
        }
        if let Some(alarm)=alarm.filter(|a|!a.rang) {
            ui.p.icon(g::BELL,r.cut_right(24.),13.,c.accent);
            if alarm.lead>0 {ui.right(&format!("−{} min",alarm.lead),r.cut_right(74.),12.,400,c.dim);}
        }
        if i == 3 && list.len() > 4 {
            ui.right(&format!("+{}", list.len() - 4), r.cut_right(34.0).inset(6.0, 0.0), 12.0, 600, c.dim);
        }
        let w = ui.p.measure(title, 13.0, 400).min(r.w);
        ui.text(title, r, 13.0, 400, if past { c.dim } else { c.text });
        if !place.is_empty() && r.w - w > 60.0 {
            ui.text(place, rect(r.x + w + 10.0, r.y, r.w - w - 18.0, r.h), 12.0, 400, c.faint);
        }
    }
    a.cut_top(8.0);
    let hint = if st.day == today { tr("Add to today: lunch 13:00") } else { tr("Add to this day: lunch 13:00") };
    let mut row=a.cut_top(40.);
    ui.button(row.cut_right(106.),Some(g::BELL),"Recordar",Kind::Normal,Act::AlarmForm(true));
    row.cut_right(6.);
    ui.field(row, Field::Agenda, hint, Some(g::ADD), 13.0);
}
fn alarm_calendar(ui: &mut Ui, mut a: Rect, selected: smooth_core::date::Date, month: smooth_core::date::Date) {
    let (st,c)=(ui.st,ui.c);
    let today=st.today();
    let mut top=a.cut_top(38.);
    ui.icon_button(top.cut_left(38.).center(32.,32.),g::BACK,"Volver",Act::AlarmMonth(None));
    top.cut_left(8.);
    ui.text("Elegir fecha",top,19.,600,c.text);
    a.cut_top(16.);
    let mut nav=a.cut_top(42.);
    ui.icon_button(nav.cut_right(40.).center(34.,34.),g::RIGHT,"Mes siguiente",Act::AlarmMonth(Some(month.add_months(1))));
    ui.icon_button(nav.cut_right(40.).center(34.,34.),g::LEFT,"Mes anterior",Act::AlarmMonth(Some(month.add_months(-1))));
    ui.text(&capital(&smooth_core::i18n::month_year(month)),nav.inset(8.,0.),17.,600,c.text);
    let first=smooth_core::date::Date::new(month.y,month.m,1).week_start(st.cfg.general.week_starts_monday);
    for (i,r) in a.cut_top(34.).columns(7,4.).into_iter().enumerate() {
        ui.center(weekday_short(first.add(i as i64).weekday()).trim_end_matches('.'),r,12.,600,c.dim);
    }
    let mut footer=a.cut_bottom(40.);
    ui.button(footer.cut_right(116.),None,"Hoy",Kind::Normal,Act::AlarmDate(today));
    ui.text(&capital(&long_date(selected)),footer.inset(6.,0.),13.,500,c.dim);
    let height=(a.h-12.)/6.;
    for week in 0..6 {
        for (i,r) in a.cut_top(height).columns(7,4.).into_iter().enumerate() {
            let d=first.add(week*7+i as i64);
            let q=r.center(40.,height.min(40.));
            let on=d==selected;
            if on {ui.p.fill(q,13.,c.accent);}
            else if d==today {ui.p.stroke(q,13.,1.6,c.accent);}
            ui.center(&d.d.to_string(),q,14.,600,if on {c.on_accent} else if d<today || d.m!=month.m {c.faint} else {c.text});
            if d>=today {ui.spot(q,&long_date(d),13.,Act::AlarmDate(d)).role=Role::Radio(on);}
        }
    }
}
fn alarm_form(ui:&mut Ui,mut a:Rect,day:smooth_core::date::Date) {
    let (st,c)=(ui.st,ui.c);
    if let Some(month)=st.alarm_month { alarm_calendar(ui,a,day,month); return; }
    let mut header=a.cut_top(34.);
    ui.icon_button(header.cut_right(36.).center(32.,32.),g::CLOSE,"Cancelar",Act::AlarmForm(false));
    ui.text("Nuevo recordatorio",header,19.,600,c.text);
    a.cut_top(12.);
    ui.field(a.cut_top(40.),Field::AlarmName,"¿Qué quieres recordar?",Some(g::BELL),13.);
    a.cut_top(10.);
    ui.button(a.cut_top(40.),Some(g::CALENDAR),&capital(&long_date(day)),Kind::Normal,Act::AlarmMonth(Some(day)));
    a.cut_top(10.);
    let h24=st.cfg.home.alarm_24h;
    let mut row=a.cut_top(40.);
    ui.segments(row.cut_right(138.),&[("12 h".into(),!h24,Act::AlarmFormat(false)),("24 h".into(),h24,Act::AlarmFormat(true))]);
    row.cut_right(10.);
    if !h24 {
        ui.segments(row.cut_right(122.),&[("AM".into(),!st.alarm_pm,Act::AlarmPm(false)),("PM".into(),st.alarm_pm,Act::AlarmPm(true))]);
        row.cut_right(8.);
    }
    ui.field(row,Field::AlarmTime,if h24 {"18:30"}else{"6:30"},Some(g::CLOCK),14.);
    a.cut_top(14.);
    ui.text("Aviso previo  ·  minutos antes",a.cut_top(24.),13.,600,c.dim);
    let mut row=a.cut_top(36.);
    ui.field(row.cut_right(110.),Field::AlarmLead,"Otro (min)",None,13.);
    row.cut_right(8.);
    let lead=st.draft(Field::AlarmLead).trim();
    let options=[("Sin aviso",0),("10 min",10),("30 min",30)].map(|(s,m)|(s.to_string(),lead.parse::<u16>().unwrap_or(0)==m,Act::AlarmLead(m)));
    ui.segments(row,&options);
    a.cut_top(14.);
    for (i,label) in ["Sonido del aviso previo","Alarma a la hora indicada"].iter().enumerate() {
        ui.text(label,a.cut_top(22.),13.,600,c.dim);
        let mut row=a.cut_top(38.);
        let path=&st.alarm_sounds[i];
        let name=std::path::Path::new(path).file_name().and_then(|x|x.to_str()).unwrap_or(if i==0{"Calendario de Windows"}else{"Alarma 01"});
        ui.icon_button(row.cut_right(36.).center(32.,32.),g::PLAY,"Escuchar",Act::AlarmPreview(i));
        if !path.is_empty(){ui.icon_button(row.cut_right(34.).center(30.,30.),g::CLOSE,"Restablecer",Act::AlarmDefault(i));}
        ui.button(row.cut_right(108.),None,"Elegir WAV",Kind::Normal,Act::AlarmPick(i));
        ui.text(name,row.inset(5.,0.),13.,400,c.text);
        a.cut_top(8.);
    }
    let mut bottom=a.cut_bottom(40.);
    ui.button(bottom.cut_right(238.),Some(g::BELL),"Guardar recordatorio",Kind::Primary,Act::Submit(Field::AlarmName));
    bottom.cut_right(8.);
    ui.button(bottom,None,"Cancelar",Kind::Normal,Act::AlarmForm(false));
    if st.alarm_error.is_empty(){ui.text("Hora local · Mantén Smooth abierto",a,12.,400,c.dim);}
    else {ui.text(&st.alarm_error,a,12.,600,c.bad);}
}
fn spectrum(ui:&mut Ui,r:Rect){
    let tint=music_color(ui.st);
    for (i,v) in ui.st.levels.iter().enumerate(){
        let step=r.w/5.;
        let h=3.+(r.h-3.)*v.clamp(0.,1.);
        let w=(step*0.60).min(6.);
        ui.p.fill(rect(r.x+(i as f32+0.5)*step-w/2.,r.cy()-h/2.,w,h),w.min(h)/2.,tint);
    }
}

// Painter clipping does not constrain pointer targets or hover highlights.
fn visible_lyric_row(view:Rect,row:Rect)->Option<Rect>{
    let top=row.y.max(view.y);
    let bottom=row.bottom().min(view.bottom());
    let left=row.x.max(view.x);
    let right=row.right().min(view.right());
    (bottom>top && right>left).then(||rect(left,top,right-left,bottom-top))
}

#[test]
fn lyric_hits_stay_between_controls(){
    let view=rect(0.,60.,420.,200.);
    for offset in -120..=320 {
        let row=rect(6.,60.+offset as f32,408.,30.);
        let hit=visible_lyric_row(view,row);
        assert_eq!(hit.is_some(),offset > -30 && offset < 200);
        if let Some(h)=hit {
            assert!(h.y>=60. && h.bottom()<=260.);
            assert!(h.y>=row.y && h.bottom()<=row.bottom());
        }
    }
}

fn lyric_panel(ui:&mut Ui,mut a:Rect){
    let st=ui.st;
    let Some(t)=&st.track else{return};
    let l=&st.lyrics;
    let c=ui.c;
    let tint=music_color(st);
    a.cut_top(10.);
    let mut top=a.cut_top(32.);
    ui.button(top.cut_left(58.),None,if st.cfg.home.reading_enabled {"ABC ✓"}else{"ABC"},Kind::Normal,Act::ToggleReading).detail="Pronunciación · Mandarín, coreano y japonés".into();
    top.cut_left(5.);
    ui.button(top.cut_left(52.),None,if st.cfg.home.large_lyrics {"A+ ✓"}else{"A+"},Kind::Normal,Act::ToggleLargeLyrics).detail="Letras grandes · Pasa el cursor por la barra para ver el título y artista".into();
    top.cut_left(5.);
    let pinned = st.cfg.bar.pin_music;
    let label = if pinned { "Unpin music" } else { "Pin music above apps" };
    let pin = ui.button(top.cut_left(32.), Some(g::PIN), "", if pinned { Kind::Primary } else { Kind::Normal },
        Act::Set(std::rc::Rc::new(|cfg| cfg.bar.toggle_music_pin())));
    pin.label = label.into();
    pin.tip = Some(label.into());
    pin.role = Role::Toggle(pinned);
    top.cut_left(6.);
    ui.button(top.cut_right(56.),None,"Home",Kind::Normal,Act::Lyrics(false));
    top.cut_right(4.);
    ui.button(top.cut_right(60.),None,"Reload",Kind::Normal,Act::ReloadLyrics);
    top.cut_right(4.);
    ui.button(top.cut_right(58.),None,"Folder",Kind::Normal,Act::Url(crate::lyrics::folder().to_string_lossy().into_owned()));
    top.cut_right(4.);
    if !l.others.is_empty(){
        let label=format!("V. {} / {}",l.version+1,l.others.len()+1);
        ui.button(top,None,&label,Kind::Normal,Act::NextLyricVersion).detail="Cambiar sincronización".into();
    } else {ui.text(if t.app.to_lowercase().contains("spotifast"){"SPOTIFAST"}else if t.app.to_lowercase().contains("spotify"){"SPOTIFY"}else{"LYRICS"},top,11.5,700,tint);}
    a.cut_top(10.);
    let mut foot=a.cut_bottom(32.);
    ui.button(foot.cut_left(76.),None,"−0.25 s",Kind::Normal,Act::Sync(-250));
    ui.button(foot.cut_right(76.),None,"+0.25 s",Kind::Normal,Act::Sync(250));
    let info=format!("Sync  {:+.2} s   ·   Reset",l.shift as f64/1000.);
    ui.center(&info,foot,12.,500,c.dim);
    ui.spot(foot,"Reset timing",10.,Act::Sync(0));
    a.cut_bottom(10.);
    ui.p.fill_gradient(a,18.,&[(0.,tint.alpha(0.035)),(0.5,tint.alpha(0.13)),(1.,tint.alpha(0.035))],false);
    if l.lines.is_empty() {
        let mid=a.cy();
        ui.center(if l.loading{"Looking for lyrics…"}else{l.status},rect(a.x,mid-55.,a.w,28.),17.,600,c.text);
        ui.center("Save a UTF-8 file in Folder, then choose Reload",rect(a.x,mid-20.,a.w,22.),12.5,400,c.dim);
        let file=crate::lyrics::filename(&t.artist,&t.title);
        let label=rect(a.x+12.,mid+10.,a.w-24.,26.);
        ui.center(&file,label,13.,600,tint);
        ui.spot(label,"Open lyrics folder",8.,Act::Url(crate::lyrics::folder().to_string_lossy().into_owned())).detail=file;
        return;
    }
    let now=t.now();
    let idx=l.current(now);
    let center=idx.unwrap_or(0);
    let n=if !l.guides.is_empty(){if a.h>=205.{2}else{1}}else if a.h>=185. {3i32}else{2};
    let step=a.h/(2*n+1) as f32;
    let slide=if st.look.animations {center as f32-l.scroll_position(now)}else{0.};
    ui.p.clip(a);
    for k in -n-2..=n+2 {
        let Some(i)=center.checked_add_signed(k as isize) else{continue};
        let Some((ms,line,_))=l.lines.get(i) else{continue};
        let r=rect(a.x+6.,a.cy()+step*(k as f32-0.5+slide),a.w-12.,step);
        let Some(hit)=visible_lyric_row(a,r) else {continue};
        let active=idx==Some(i);
        if active{ui.p.fill_gradient(rect(r.x,a.cy()-step*0.5,r.w,step),10.,&[(0.,tint.alpha(0.)),(0.5,tint.alpha(0.10)),(1.,tint.alpha(0.))],true);}
        let words=if line.is_empty(){"♫"}else{line.as_str()};
        let emphasis=if idx.is_none(){0.}else{(1.-(k as f32+slide).abs()).max(0.)};
        let mut r=r;
        if let Some(guide)=l.guides.get(i).filter(|s|!s.is_empty()){
            let sub=r.cut_bottom((step*0.43).min(21.));
            let fs=(13.*(sub.w-10.)/ui.p.measure(guide,13.,500).max(1.)).clamp(10.,13.);
            if active {super::bar::sing_guide(ui,sub,i,now,fs,true,tint);} else {ui.center(guide,sub,fs,500,c.dim.mix(tint,emphasis));}
        }
        let weight=600;
        let size=14.+3.*emphasis;
        let width=ui.p.measure(words,size,weight);
        let fitted=(size*((r.w-18.)/width.max(1.)).min(1.)).max(11.);
        if active && !line.is_empty() && (!l.lines[i].2.is_empty() || width*fitted/size>r.w-10.) {super::bar::sing(ui,r.inset(5.,1.),i,now,fitted,weight,true,tint);} else {ui.center(words,r,fitted,weight,c.dim.mix(tint.mix(c.text,0.25),emphasis).alpha((1.-(k as f32+slide).abs()*0.12).max(0.4)));}
        if t.can_seek {
            let sec=((*ms-l.shift) as f64/1000.).clamp(0.,t.duration.max(0.));
            ui.spot(hit,"Jump to line",10_f32.min(hit.h*0.5),Act::Media(smooth_platform::media::Cmd::Seek(sec))).detail=words.to_string();
        }
    }
    ui.p.unclip();
}
