//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(CenterMode { Greeting, Clock, AutoHide, Notices });
impl CenterMode {
    pub fn label(self) -> &'static str {
        match self {
            Self::Greeting => if crate::i18n::language_code()=="es" {"Saludo"}else{"Greeting"},
            Self::Clock => if crate::i18n::language_code()=="es" {"Reloj"}else{"Clock"},
            Self::AutoHide => if crate::i18n::language_code()=="es" {"Ocultar en reposo"}else{"Hide when idle"},
            Self::Notices => if crate::i18n::language_code()=="es" {"Solo avisos"}else{"Notifications only"},
        }
    }
}
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(Glass { Live, Wallpaper, Solid });
choice!(Theme { Dark, Light, Auto });
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::Memory,
        Island::Cpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    pub clock: Clock,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Whether it should start with Windows has been asked.
    pub start_asked: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub marquee: bool,
    pub album_colour: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    pub above_fullscreen: bool,
    /// Keep the music pill alone visible when the rest of the bar is hidden.
    pub pin_music: bool,
    pub center_mode: CenterMode,
    pub open_here: bool,
    pub handle_dark: bool,
    pub handle_primary: bool,
    pub dodge_music: bool,
    pub bare_bar: bool,
    pub glass_widgets: bool,
    /// Windows display name, or the primary display when not explicitly selected.
    pub music_display: Option<String>,
    /// The pill can be dragged anywhere while something is full screen.
    pub move_pill: bool,
    /// Where the middle of the pill is while something is full screen, as parts of the screen's
    /// width and height. `None`: at its place on the edge.
    pub pill_at: Option<[f32; 2]>,
    /// In full screen, clicks go to what is under the pill unless Ctrl is held.
    pub click_through: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub fn toggle_music_pin(&mut self) {
        self.pin_music = !self.pin_music;
        if self.pin_music { self.above_fullscreen = false; }
    }
    /// Only pin music on the chosen display, leaving regular bars alone.
    pub fn music_on(&self, display: &str, primary: bool) -> bool {
        self.pin_music && self.music_display.as_deref().map_or(primary, |name| name.eq_ignore_ascii_case(display))
    }
    /// Where the pill was taken to, if it may be anywhere but on the edge.
    pub fn pill_place(&self) -> Option<[f32; 2]> {
        self.pill_at.filter(|_| self.move_pill)
    }
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub auto_lyrics: bool,
    pub music_bottom: bool,
    pub music_only_island: bool,
    pub alarm_24h: bool,
    pub reading_enabled: bool,
    pub large_lyrics: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    pub whatsapp_preview: bool,
    pub island_only: bool,
    pub codes: bool,
    pub cursor_alerts: bool,
    pub private_mail: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
    /// Settings from before notifications were on from the start do not have this.
    pub from_the_start: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
    pub screen_time: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell.
    pub claude: bool,
    pub codex: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            clock: Clock::Auto,
            week_starts_monday: true,
            welcomed: false,
            start_asked: false,
            updates: true,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            glass: Glass::Live,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            marquee: true,
            album_colour: true,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            order: vec![Disk, Memory, Cpu, Status, Pill, Apps, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            above_fullscreen: false,
            pin_music: false,
            center_mode: CenterMode::Greeting,
            open_here: false,
            handle_dark: false,
            handle_primary: true,
            dodge_music: false,
            bare_bar: false,
            glass_widgets: false,
            music_display: None,
            move_pill: true,
            pill_at: None,
            click_through: true,
            icon_size: 26.0,
            magnify: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, auto_lyrics: true, music_bottom: true, music_only_island: true, alarm_24h: false, reading_enabled: true, large_lyrics: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: false, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self { do_not_disturb: false, in_pill: true, whatsapp_preview: false, island_only: false, codes: false, private_mail: false, cursor_alerts: true, seconds: 6, agents: Agents::Off, shots: false, muted: vec![], from_the_start: true }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: false, screen_time: false }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: false, claude: false, codex: false, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        // They used to be off, and nobody was told. Whoever has chosen any of them since keeps that choice.
        let old = t.get("alerts").and_then(|a| a.as_table()).is_some_and(|a| !a.contains_key("from_the_start"));
        if old && !c.reads_notifications() {
            (c.alerts.in_pill, c.home.notifications) = (true, true);
        }
        c.alerts.from_the_start = true;
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.bar.pill_at = self.bar.pill_at.filter(|p| p.iter().all(|v| v.is_finite())).map(|p| p.map(|v| v.clamp(0.0, 1.0)));
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        if t.parse::<toml::Table>().is_err() {
            // A slip made by hand would otherwise be lost for good with the next change.
            let _ = std::fs::copy(path, path.with_extension("broken.toml"));
        }
        Config::parse(&t)
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notifications_are_on_unless_somebody_chose() {
        let of = |t: &str| {
            let c = Config::parse(t);
            (c.alerts.in_pill, c.home.notifications)
        };
        assert_eq!(of(""), (true, true));
        // As it was written before, with nothing chosen.
        assert_eq!(of("[home]\nnotifications = false\n[alerts]\nin_pill = false\ncodes = false\n"), (true, true));
        // One of them was wanted, so the other was left off on purpose.
        assert_eq!(of("[home]\nnotifications = false\n[alerts]\nin_pill = true\n"), (true, false));
        assert_eq!(of("[home]\nnotifications = false\n[alerts]\nin_pill = false\ncodes = true\n"), (false, false));
        // Switched off since: that stays, also after it was saved and read again.
        let mut c = Config::default();
        (c.alerts.in_pill, c.home.notifications) = (false, false);
        assert_eq!(of(&toml::to_string_pretty(&c).unwrap()), (false, false));
    }
    #[test]
    fn whatsapp_preview_round_trip() {
        let mut cfg = Config::parse("[alerts]\nin_pill = true");
        assert!(!cfg.alerts.whatsapp_preview);
        cfg.alerts.whatsapp_preview = true;
        let saved = Config::parse(&toml::to_string_pretty(&cfg).unwrap());
        assert!(saved.alerts.whatsapp_preview && saved.alerts.in_pill);
    }
    #[test]
    fn lyrics_pin_keeps_the_display_and_does_not_pin_the_bar() {
        let mut c = Config::parse("[bar]\nabove_fullscreen=true");
        c.bar.music_display = Some("chosen".into());
        c.bar.toggle_music_pin();
        assert!(!c.bar.above_fullscreen && c.bar.music_on("chosen",false));
        assert!(!c.bar.music_on("other",true));
        c.bar.toggle_music_pin();
        assert!(!c.bar.pin_music && !c.bar.above_fullscreen);
        assert_eq!(c.bar.music_display.as_deref(),Some("chosen"));
    }
    #[test]
    fn pinned_music_only_on_selected_display() {
        let mut c = Config::parse("[bar]\npin_music = true");
        let names = [r"\\.\DISPLAY1", r"\\.\DISPLAY2", r"\\.\DISPLAY3"];
        assert!(c.bar.music_on(names[0],true));
        assert!(!c.bar.music_on(names[1],false));
        c.bar.music_display = Some(names[1].into());
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        for (i, name) in names.iter().enumerate() {
            assert_eq!(saved.bar.music_on(name,i==0),i==1);
        }
        assert!(!saved.bar.music_on(names[2], true));
        c.bar.pin_music=false;
        assert!(!c.bar.music_on(names[1],false));
    }
    #[test]
    fn music_pin_is_opt_in_and_independent_of_bar_position() {
        let mut cfg=Config::parse("[bar]\nreserve_space=true");
        assert!(!cfg.bar.above_fullscreen && !cfg.bar.pin_music);
        cfg.bar.pin_music=true;
        let saved=Config::parse(&toml::to_string(&cfg).unwrap());
        assert!(saved.bar.pin_music && saved.bar.reserve_space && !saved.bar.above_fullscreen);
    }
    #[test]
    fn the_place_of_the_pill_round_trips() {
        let mut cfg = Config::parse("[bar]\npin_music = true");
        assert!(cfg.bar.pill_at.is_none() && cfg.bar.click_through);
        cfg.bar.pill_at = Some([0.25, 0.5]);
        cfg.bar.click_through = false;
        let saved = Config::parse(&toml::to_string_pretty(&cfg).unwrap());
        assert_eq!((saved.bar.pill_at, saved.bar.click_through), (Some([0.25, 0.5]), false));
        assert_eq!(saved.bar.pill_place(), Some([0.25, 0.5]));
        cfg.bar.move_pill = false;
        assert_eq!(cfg.bar.pill_place(), None, "turned off, it stays on the edge");
        cfg.bar.pill_at = Some([-3.0, 7.0]);
        cfg.repair();
        assert_eq!(cfg.bar.pill_at, Some([0.0, 1.0]));
        cfg.bar.pill_at = Some([f32::NAN, 0.5]);
        cfg.repair();
        assert_eq!(cfg.bar.pill_at, None);
    }
    #[test]
    fn lyric_preferences_round_trip() {
        let mut cfg=Config::parse("[home]\nmusic_bottom = false");
        assert!(cfg.home.reading_enabled && cfg.home.large_lyrics);
        let path=std::env::temp_dir().join(format!("smooth-lyrics-test-{}.toml",std::process::id()));
        for abc in [false,true] {
            for large in [false,true] {
                cfg.home.reading_enabled=abc;
                cfg.home.large_lyrics=large;
                cfg.save(&path).unwrap();
                let saved=Config::load(&path);
                assert_eq!(saved.home,cfg.home);
            }
        }
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
}

#[test]
fn offline_preferences() {
    for c in [Config::default(), Config::parse("[feeds]\ngithub = 'demo'")] {
        assert!(!c.feeds.clipboard && !c.feeds.screen_time);
        assert!(c.alerts.in_pill && c.home.notifications && !c.alerts.whatsapp_preview);
        assert!(!c.alerts.shots && !c.search.recent && c.general.updates);
        assert!(!c.ai.t3 && !c.ai.claude && !c.ai.codex);
    }
    assert!(Config::parse("[feeds]\nscreen_time = true").feeds.screen_time);
}
