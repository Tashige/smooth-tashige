//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Shared;
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Count, Detail, DiskShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st,ctx.monitor) } else { H };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
pub fn pill_height(st: &State, monitor:isize) -> f32 {
    match st.pill_on(monitor) {
        Pill::Handle if st.collapsed.contains(&monitor) => 38.0,
        Pill::Handle => 32.0,
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i, ctx.monitor) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill_on(ctx.monitor) == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::Pill if st.pill_on(ctx.monitor)==Pill::Media && (st.cfg.home.large_lyrics || !st.lyrics.guides.is_empty()) =>
                st.track.as_ref().map(|t| if t.artist.is_empty(){t.title.clone()}else{format!("{} · {}",t.title,t.artist)}),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => format!("{}: {}", d.letter, tr("{} free").replace("{}", &bytes(d.free))),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| {
                let show = |v| percent(st.cfg.ai.shown(v / 100.0));
                if p.id != "claude" {
                    return format!("{} {}", p.name, show(w.used));
                }
                let now = utc(st);
                let mut parts = vec![p.name.clone()];
                for (length, label) in [(18000, "5h"), (604800, "7d")] {
                    if let Some(win) = p.windows.iter().find(|v| v.length == length && v.label.is_empty()) {
                        parts.push(format!("{label} {}", show(win.current(now).used)));
                    }
                }
                if parts.len() == 1 {
                    parts.push(show(w.used));
                }
                if now - p.seen >= 60 {
                    parts.push(tr("Last seen {} ago").replace("{}", &span(now - p.seen)));
                }
                parts.join(" · ")
            }).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island, monitor: isize) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill_on(monitor) {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    if t.note.whatsapp() && !st.cfg.alerts.whatsapp_preview { t.note.title.clone() } else { format!("{}: {}. {}", t.note.app, t.note.title, t.note.body) },
                    match &t.to {
                        To::Sender => Act::notification(&t.note),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| {
                let mut label=format!("{} – {}",t.title,t.artist);
                if let Some(line)=st.lyrics.active(t.now()){label = format!("{label} · ♫ {line}");}
                label
            })?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char) {
    let c = f.c;
    f.add(24.0, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), 11.0, 2.4, v, load_color(&c, v), c.track);
        ui.p.icon(glyph, r, 10.0, c.dim);
    });
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    glyph_of(st.sound.volume, st.sound.muted)
}
pub fn glyph_of(volume: f32, muted: bool) -> char {
    match (volume * 100.0) as u32 {
        _ if muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.monitor),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            f.gap(6.0);
            let chunk = |f: &mut Flow, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow)| {
                let from = f.x;
                // The clickable area goes under what is drawn, so reserve it first.
                f.gap(9.0);
                draw(f);
                f.gap(9.0);
                let r = rect(from, 4.0, f.x - from, f.h - 8.0);
                if let Some(ui) = &mut f.ui {
                    let s = ui.spot(r, label, 16.0, act);
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.detail = detail;
                }
            };
            // It stays until the new version is there: the word in the pill is easily missed.
            if let Some(r) = st.update.newer() {
                chunk(f, "New update", format!("Smooth {}", r.version), Act::Open(What::Update), &mut |f| {
                    f.icon(g::DOWNLOAD, 13.0, c.accent);
                    f.gap(6.0);
                    f.text("New update", 13.0, 600, c.accent);
                });
            }
            if let Some(w) = &st.weather {
                chunk(f, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0, 600, c.text);
                });
            }
            if st.weather.is_none() && st.cfg.weather.town.is_some() && !st.weather_status.is_empty() {
                chunk(f, tr("Weather"), st.weather_status.clone(), Act::Open(What::Settings(Page::Feeds)), &mut |f| {
                    f.text("Clima", 12.0, 600, c.text);
                });
            }
            if !st.net.levels.is_empty() || st.net.devices.iter().any(|d| d.connected && d.battery.is_some()) {
                let mut items = st.net.levels.clone();
                items.extend(st.net.devices.iter().filter(|d| d.connected).filter_map(|d| Some((d.name.clone(), format!("{}%", d.battery?)))));
                let detail = items.iter().map(|(n,v)| format!("{n} · {v}")).collect::<Vec<_>>().join("\n");
                chunk(f, "Baterías", detail, Act::Toggle(What::Quick(Quick::Accessories)), &mut |f| {
                    for (i,(name,value)) in items.iter().take(2).enumerate() {
                        if i > 0 { f.gap(10.0); }
                        let key = name.to_ascii_lowercase();
                        if key == "viper" || key.contains("mouse") {
                            f.add(15.0, |ui, r| {
                                ui.p.stroke(r.center(11.5, 17.0), 5.75, 1.5, c.text);
                                let wheel = r.center(1.8, 4.5);
                                ui.p.fill(rect(wheel.x, wheel.y - 3.3, wheel.w, wheel.h), 0.9, c.text);
                            });
                        } else if ["gamesir", "pad ", "xbox", "controller", "dualsense"].iter().any(|k| key.contains(*k)) {
                            f.add(22.0, |ui, r| {
                                let a = r.center(20.0, 13.0);
                                ui.p.stroke(a, 5.2, 1.55, c.text);
                                let (x,y) = (a.x, a.y);
                                ui.p.fill(rect(x+3.1,y+5.75,5.5,1.5),0.7,c.text);
                                ui.p.fill(rect(x+5.1,y+3.75,1.5,5.5),0.7,c.text);
                                ui.p.circle(x+12.8,y+7.8,1.15,c.text);
                                ui.p.circle(x+15.6,y+5.1,1.15,c.text);
                            });
                        } else {
                            f.text(&name.chars().take(8).collect::<String>(), 12.0, 500, c.dim);
                        }
                        let value = value.split(" · ").next().unwrap_or(value);
                        f.gap(4.0);
                        let low = value == "Baja" || value == "Vacía" || value.trim_end_matches('%').parse::<u8>().is_ok_and(|v| v <= 15);
                        f.text(value, 12.5, 600, if low { c.bad } else { c.text });
                    }
                    if items.len() > 2 { f.text(&format!(" +{}", items.len()-2), 12.0, 500, c.dim); }
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.microphone.is_empty() {
                    f.icon(g::MIC, 13.0, c.warn);
                    f.gap(7.0);
                }
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0, c.good);
                    f.gap(7.0);
                }
                f.icon(net_glyph(st), 15.0, if st.net.online { c.text } else { c.dim });
                f.gap(8.0);
                f.icon(volume_glyph(st), 15.0, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = &st.battery {
                    f.gap(8.0);
                    f.icon(battery_glyph(b), 17.0, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.clock(minutes(st.now));
            chunk(f, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), 13.0, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        _ => {}
    }
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY);
            f.gap(8.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), 12.5, 400, c.dim);
        }
        Island::Cpu => {
            let v = st.stats.cpu;
            f.icon(g::CPU, 15.0, c.dim);
            f.gap(7.0);
            f.sized(&percent(v), "88%", 13.0, 600, c.text);
            f.gap(8.0);
            f.add(52.0, |ui, r| {
                let mut h: Vec<f32> = st.cpu.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, 11.0, r.w, r.h - 22.0), &h[h.len() - 30..], 1.6, load_color(&c, v), true);
            });
        }
        Island::Disk => {
            let d = st.stats.disks.first().cloned().unwrap_or_default();
            match st.cfg.bar.disk {
                DiskShows::Free => {
                    let v = if d.total > 0 { 1.0 - d.free as f32 / d.total as f32 } else { 0.0 };
                    gauge(f, v, g::DISK);
                    f.gap(8.0);
                    f.text(&bytes(d.free), 13.0, 600, c.text);
                    f.gap(5.0);
                    f.text(tr("free"), 12.5, 400, c.dim);
                }
                DiskShows::Activity => {
                    gauge(f, d.busy, g::DISK);
                    f.gap(8.0);
                    f.sized(&percent(d.busy), "88%", 13.0, 600, c.text);
                }
            }
        }
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                f.x = (f.h - 24.0) / 2.0;
                f.add(24.0, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), 10.6 - 3.7 * i as f32, 2.3, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(20.0, |ui, r| ui.p.ring(r.cx(), r.cy(), 8.5, 3.0, shown, load_color(&c, v), load_track(&c, v)));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let icon = st.cfg.bar.icon_size;
    f.gap(5.0);
    f.add(SLOT, |ui, r| {
        let a = r.center(36.0, 32.0);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon, icon), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(SLOT, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(38.0, 34.0), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon / 2.0, r.cy() - icon / 2.0 - 1.0, icon, icon);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                let w = if on {
                    16.0
                } else if t.windows.len() > 1 {
                    9.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.4), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(SLOT, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(36.0, 32.0), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(5.0);
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one. Else the green of the music players.
pub fn music_color(st: &State) -> Color {
    if let Some(tint) = st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour) {
        return tint;
    }
    if st.track.as_ref().is_some_and(|t|smooth_platform::media::music_player(&t.app)) {
        return smooth_core::color::rgb(if st.pal.dark {0x49df91} else {0x087549});
    }
    st.pal.accent
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (PILL_H - SHOT_H) / 2.0, w, SHOT_H))
}

fn pill(f: &mut Flow, st: &State, monitor: isize) {
    let c = f.c;
    match st.pill_on(monitor) {
        Pill::Handle => {
            let big=st.collapsed.contains(&monitor);
            let (w,h)=if big {(168.,8.)}else{(88.,5.)};
            let (ink,edge)=if st.cfg.bar.handle_dark {(0x111318,0xffffff)}else{(0xffffff,0x101722)};
            f.add(w+24., |ui,r|{
                ui.p.fill(r.center(w+2.,h+2.),h/2.+1.,smooth_core::color::rgb(edge).alpha(0.38));
                ui.p.fill(r.center(w,h),h/2.,smooth_core::color::rgb(ink).alpha(0.90));
            });
        }
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            if st.cfg.bar.center_mode == smooth_core::config::CenterMode::Clock {
                f.sized(&st.clock(minutes(st.now)), &st.clock(20 * 60), 13.5, 600, c.text);
            } else {
                f.text(&greeting(st), 13.5, 600, c.text);
            }
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            let now = t.now();
            let ink = st.cover.as_ref().and_then(|k| k.2).filter(|_|st.cfg.look.album_colour).unwrap_or(c.accent);
            let tint = ink.mix(c.text, if c.dark {0.34} else {0.24});
            let timed = !st.lyrics.lines.is_empty();

            f.gap(5.);
            f.add(37., |ui,r| {
                let cover = r.center(30.,30.);
                ui.p.ring(r.cx(), r.cy(), 17.5, 1.8, if t.duration>0. {(now/t.duration).clamp(0.,1.) as f32} else {0.}, tint,c.track);
                match &st.cover {
                    Some(k)=>ui.p.image(&k.1,cover,15.,1.),
                    None=>ui.picture(&IconRef::App(t.app.clone()),cover),
                }
            });
            f.gap(10.);
            let width=if timed {300.} else {
                let w=f.sh.measure(&t.title,13.,600,None).0.max(f.sh.measure(&t.artist,11.5,400,None).0);
                (w+10.).clamp(84.,220.)
            };
            f.add(width, |ui,r| {

                let active=st.lyrics.current(now);
                let has_guide=|i| st.lyrics.guides.get(i).is_some_and(|s:&crate::reading::Guide|!s.is_empty());
                let guide_idx=active.filter(|&i|has_guide(i));
                let large=timed && st.cfg.home.large_lyrics;
                let first=st.lyrics.lines.first().map_or(0.,|v|(v.0-st.lyrics.shift) as f64/1000.);
                let animated=st.look.animations;
                let next=active.map_or(0,|i|i+1);
                let before_guide=if animated && has_guide(next) {
                    let remaining=(st.lyrics.lines[next].0-st.lyrics.shift) as f64/1000.-now;
                    let t=(remaining/0.65).clamp(0.,1.) as f32;
                    t*t*(3.-2.*t)
                } else {1.};
                let fade=if large {intro_fade(now,first,animated)}else{0.};
                let expand=if guide_idx.is_none(){fade*before_guide}else{0.};
                let title_alpha=if guide_idx.is_some(){0.}else{(1.-fade*1.45).max(0.)*before_guide};
                let head=if large {rect(r.x,0.,r.w,20.)} else {rect(r.x,4.,r.w,16.)};
                let size=if large {14.5}else if timed {11.5}else{13.};
                let style=Ui::style(size,600,if timed{tint.alpha(tint.a*title_alpha)}else{c.text},Align::Left);
                if guide_idx.is_some() || title_alpha>0. {
                if let Some(i)=guide_idx {sing_guide(ui,head,i,now,size,false,tint);} else {
                let header=if timed && !t.artist.is_empty(){ format!("{}  ·  {}",t.title,t.artist) }else{t.title.clone()};
                if st.cfg.look.marquee && st.look.animations && ui.p.measure(&header,size,600)>r.w {
                    ui.out.marquee=Some((head,header,style));
                } else {ui.p.text(&header,head,style);} }
                 }
                let row=if large {rect(r.x,19.-18.*expand,r.w,23.+17.*expand)}else{rect(r.x,19.,r.w,22.)};
                if let Some(i)=st.lyrics.current(now) {
                    // Only anticipate the vertical movement. The glow uses the actual song clock.
                    let pos=if st.look.animations && t.playing {st.lyrics.scroll_position(now+0.30)} else {i as f32};
                    ui.p.clip(row);
                    for j in [pos.floor() as usize,pos.floor() as usize+1] {
                        let Some((_,words,_))=st.lyrics.lines.get(j) else {continue};
                        let delta=j as f32-pos;
                        let opacity=(1.-delta.abs()).clamp(0.,1.);
                        if opacity<=0.001 {continue;}
                        let band=row.offset(0.,(if large {21.+8.*expand}else{18.})*delta);
                        if words.is_empty(){
                            ui.text("♫  · · ·",band,12.,450,c.dim.alpha(c.dim.a*opacity));
                            continue;
                        }
                        let (min_size,max_size)=if large {(15.+3.*expand,16.5+4.5*expand)}else{(12.5,14.)};
                        let size=(max_size*r.w/ui.p.measure(words,max_size,600).max(1.)).clamp(min_size,max_size);
                        sing_layer(ui,band,j,now,size,600,false,tint,opacity,false);
                    }
                    ui.p.unclip();
                } else {
                    let sub=if st.lyrics.loading {"Looking for lyrics…"} else if timed {"♫  · · ·"} else {&t.artist};
                    ui.text(sub,row,12.,450,c.dim);
                }
            });
            f.gap(10.);
            f.add(26.,|ui,r|ui.out.wave=Some((r.center(26.,20.),tint)));
            f.gap(14.);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, .. }) = &st.toast else { return };
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, 330.0).ceil() + 2.0;
            f.add(w, |ui, r| {
                if n.whatsapp() && (!st.cfg.alerts.whatsapp_preview || body.is_empty()) {
                    ui.text(&n.title, rect(r.x, 21.0, r.w, 20.0), 14.0, 600, c.text);
                    return;
                }
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, 11.0, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, 31.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Volume => {
            let v = if st.sound.muted { 0.0 } else { st.sound.volume };
            f.gap(16.0);
            f.icon(volume_glyph(st), 16.0, c.text);
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 3.0, r.w, 6.0);
                ui.p.fill(b, 3.0, c.track);
                ui.p.fill(rect(b.x, b.y, (b.w * v).max(if v > 0.0 { 6.0 } else { 0.0 }), b.h), 3.0, c.accent);
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn secondary_handle_toggles_home() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.music_displays = vec![("main".into(),true,1),("other".into(),false,2)];
        st.cfg.bar.center_mode = smooth_core::config::CenterMode::AutoHide;
        assert_eq!(st.pill_on(2), Pill::Handle);
        assert!(matches!(whole(&st, Island::Pill,2), Some((_,Act::Toggle(What::Home)))));
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop, st.main), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn the_cover_decides_the_colour_of_the_music() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let red = smooth_core::color::rgb(0xe06070);
        let green = smooth_core::color::rgb(0x49df91);
        st.track = Some(smooth_platform::media::Track {
            app: "spotifast.exe".into(), title: String::new(), artist: String::new(), album: String::new(), cover: None, playing: true, position: 0.0, duration: 0.0,
            at: std::time::Instant::now(), can_next: false, can_prev: false, can_seek: false, sources: 1,
        });
        let cover = std::sync::Arc::new(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] });
        let bitmap = smooth_compose::painter::Bitmap::new(1, 1, vec![255; 4]);
        assert_eq!(music_color(&st), green, "no cover yet");
        st.cover = Some((cover.clone(), bitmap, Some(red)));
        assert_eq!(music_color(&st), red);
        st.cfg.look.album_colour = false;
        assert_eq!(music_color(&st), green, "not wanted");
        st.cfg.look.album_colour = true;
        st.cover.as_mut().unwrap().2 = None;
        assert_eq!(music_color(&st), green, "a grey cover has no colour");
    }
    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
}

fn intro_fade(now:f64,first:f64,animated:bool)->f32 {
    let elapsed=now-first.max(4.);
    if !animated {return if elapsed>=0. {1.}else{0.};}
    let t=(elapsed/1.05).clamp(0.,1.) as f32;
    t*t*(3.-2.*t)
}

#[test]
fn intro_eases_after_music_starts(){
    for first in [0.0_f64,12.] {
        let start=first.max(4.);
        assert_eq!(intro_fade(start,first,true),0.);
        assert_eq!(intro_fade(start+1.1,first,true),1.);
        for frame in 0..70 {
            let now=start+frame as f64/60.;
            let step=intro_fade(now+1./60.,first,true)-intro_fade(now,first,true);
            assert!((0.0..0.025).contains(&step));
        }
    }
}

// Blend neighbouring cues across the word boundary without shifting the type.
pub(super) fn sing(ui:&mut Ui, row:Rect, i:usize, now:f64, size:f32, weight:u16, center:bool, accent:Color) {
    sing_layer(ui,row,i,now,size,weight,center,accent,1.,false);
}
pub(super) fn sing_guide(ui:&mut Ui,row:Rect,i:usize,now:f64,size:f32,center:bool,accent:Color){
    sing_layer(ui,row,i,now,size,600,center,accent,1.,true);
}

fn sing_layer(ui:&mut Ui,row:Rect,i:usize,now:f64,size:f32,weight:u16,center:bool,accent:Color,opacity:f32,roman:bool){
    let l=&ui.st.lyrics;
    let guide=if roman {l.guides.get(i)} else {None};
    let words:&str=guide.map_or(l.lines[i].1.as_str(),|s|&**s);
    let width=ui.p.measure(words,size,weight);
    let ink=if ui.c.dark {Color::WHITE} else {Color::BLACK};
    let current=l.word(i,now);
    let Some(w)=current else {
        let color=if l.lines[i].2.is_empty(){accent.mix(ink,0.48)}else{ui.c.dim};
        let color=color.alpha(color.a*opacity);
        if width>row.w && ui.st.look.animations {
            let start=l.lines[i].0;
            let duration=l.lines.get(i+1).map_or(5000,|v|v.0-start).max(1);
            let f=(((now*1000.+l.shift as f64-start as f64)/duration as f64-0.08)/0.84).clamp(0.,1.) as f32;
            ui.p.clip(row);
            ui.text(words,rect(row.x-(width-row.w)*f*f*(3.-2.*f),row.y,width+4.,row.h),size,weight,color);
            ui.p.unclip();
        } else if center {ui.center(words,row,size,weight,color);}else{ui.text(words,row,size,weight,color);}
        return
    };
    // Seven timing samples often land on the same word. Measure each span once.
    let mut measured=[((0usize,0usize),(0f32,0f32));7];
    let mut used=0;
    let mut edges=|lo,hi| {
        let (lo,hi)=match guide {
            Some(g)=>g.span(lo).unwrap_or((0,words.len())),
            None=>(lo,hi)
        };
        if let Some((_,pair))=measured[..used].iter().find(|(k,_)|*k==(lo,hi)){return *pair;}
        let pair=(ui.p.measure(&words[..lo],size,weight),ui.p.measure(words[..hi].trim_end(),size,weight));
        if used<measured.len(){measured[used]=((lo,hi),pair);used+=1;}
        pair
    };
    let (mut left,mut right)=edges(w.left,w.right);
    let mut focus=left+(right-left)*w.phase;
    if ui.st.look.animations {
        let mut count=1.;
        let mut weight_sum=1.;
        for (dt,amount) in [(-0.12,0.18),(-0.08,0.46),(-0.04,0.82),(0.04,0.82),(0.08,0.46),(0.12,0.18)] {
            if let Some(v)=l.word(i,now+dt){
                let (a,b)=edges(v.left,v.right);
                left+=a*amount;right+=b*amount;
                focus+=a+(b-a)*v.phase;
                weight_sum+=amount;count+=1.;
            }
        }
        left/=weight_sum;right/=weight_sum;focus/=count;
    } else {focus=(left+right)*0.5;}
    let overflow=(width+2.-row.w).max(0.);
    let shift=(focus-row.w*0.44).clamp(0.,overflow);
    let x=if center && overflow==0. {row.cx()-width/2.}else{row.x-shift};
    let bounds=rect(x,row.y,width+4.,row.h);
    let bright=accent.mix(ink,if ui.c.dark {0.7}else{0.48});
    let glow=accent.mix(ink,0.18).alpha(if ui.c.dark {0.16}else{0.085});
    ui.p.clip(row);
    ui.p.luminous(words,bounds,size,weight,(x+left,x+right),[ui.c.text.alpha(0.80),bright,ui.c.text.alpha(0.46),glow].map(|c|c.alpha(c.a*opacity)));
    ui.p.unclip();
}
