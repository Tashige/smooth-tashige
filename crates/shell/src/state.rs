//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Accessories,
    Sound,
    Power,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    CenterMode,
    MusicPosition,
    MusicDisplay,
    Resource(String, Vec<(isize, u32)>, Vec<(u32,u64)>),
    ConfirmEnd(String, Vec<(u32,u64)>),
    App(String),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    SettingsSearch,
    Search,
    Todo,
    Agenda,
    AlarmName,
    AlarmTime,
    AlarmLead,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    /// The one inside Spotifast.
    Spotifast,
    Seek,
    Tint,
    IconSize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

impl Act {
    /// Bind the destination while drawing, before another notification can replace it.
    pub fn notification(n: &os::notify::Note) -> Self {
        if n.aumid.eq_ignore_ascii_case(os::notify::WHATSAPP) {
            if let Some(args)=&n.discord_args {return Self::WhatsAppOpen(n.id,args.clone());}
            if let Some(url)=n.link.as_ref().filter(|s|s.starts_with("whatsapp://") || s.starts_with("https://web.whatsapp.com/") || s.starts_with("https://wa.me/")) {
                return Self::WhatsAppLink(n.id,url.clone());
            }
        }
        if n.aumid.eq_ignore_ascii_case(os::notify::DISCORD) {
            if let Some(args) = &n.discord_args {
                return Self::DiscordOpen(n.id, args.clone());
            }
        }
        Self::NoteOpen(n.id)
    }
}

#[test]
fn discord_click_keeps_original_chat_after_replacement() {
    let mut n = os::notify::Note { id: 7, app: "Discord".into(), aumid: os::notify::DISCORD.into(),
        title: "Same name".into(), body: String::new(), at: 0, face: None, link: None, discord_args: Some("first".into()) };
    let click = Act::notification(&n);
    n.discord_args = Some("second".into());
    assert!(matches!(click, Act::DiscordOpen(7, a) if a == "first"));
    assert!(matches!(Act::notification(&n), Act::DiscordOpen(7, a) if a == "second"));
    n.discord_args = None;
    assert!(matches!(Act::notification(&n), Act::NoteOpen(7)));
    n.aumid=os::notify::WHATSAPP.into();
    n.link=Some("whatsapp://send?phone=1".into());
    let click=Act::notification(&n);
    n.link=Some("whatsapp://send?phone=2".into());
    assert!(matches!(click,Act::WhatsAppLink(7,url) if url.ends_with("=1")));
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    EndResource(String, Vec<(u32,u64)>),
    CloseResource(String, Vec<(isize, u32)>),
    Media(os::media::Cmd),
    Lyrics(bool),
    Sync(i64),
    ReloadLyrics,
    NextLyricVersion,
    ToggleReading,
    ToggleLargeLyrics,
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    WhatsAppOpen(u32,String),
    WhatsAppLink(u32,String),
    DiscordOpen(u32, String),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    NotesClear,
    CollapseBar,
    NoticeDetails,
    LocalNotice,
    CopyCode,
    Day(Date),
    Month,
    AlarmForm(bool),
    AlarmMonth(Option<Date>),
    AlarmDate(Date),
    AlarmFormat(bool),
    AlarmPm(bool),
    AlarmLead(u16),
    AlarmPick(usize),
    AlarmPreview(usize),
    AlarmDefault(usize),
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    MuteApp(String, bool),
    /// Silence Spotifast by its own volume, or go back to what it was.
    MuteSpotifast,
    Mode(os::power::Mode),
    Plan(u128),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub monitor: isize,
    pub note: os::notify::Note,
    pub until: Instant,
    /// Where a click leads.
    pub to: To,
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub monitor: isize,
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    Handle,
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Volume,
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub lyrics: crate::lyrics::Lyrics,
    pub players: Vec<os::media::Player>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    /// The volume Spotifast keeps for itself.
    pub spotifast: Option<f32>,
    /// What it was before it was silenced here.
    pub spotifast_before: f32,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub plans: Vec<os::power::Plan>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_denied: bool,
    pub toast: Option<Toast>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub notice_details: bool,
    pub local_notice: Option<(String,bool)>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    pub volume_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub weather_status: String,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub alarm_day: Option<Date>,
    pub alarm_month: Option<Date>,
    pub alarm_pm: bool,
    pub alarm_sounds: [String; 2],
    pub alarm_error: String,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    pub switch: Vec<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub collapsed: Vec<isize>,
    pub music_displays: Vec<(String,bool,isize)>,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            lyrics: Default::default(),
            players: vec![],
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            spotifast: None,
            spotifast_before: 0.5,
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            plans: vec![],
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_denied: false,
            toast: None,
            notice_details: false,
            local_notice: None,
            code: None,
            shot: None,
            volume_until: None,
            tray: vec![],
            weather: None,
            weather_status: String::new(),
            towns: vec![],
            events: vec![],
            alarm_day: None, alarm_month: None, alarm_pm: false, alarm_sounds: Default::default(), alarm_error: String::new(),
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            switch: vec![],
            monitor: 0,
            main: 0,
            collapsed: Vec::new(),
            music_displays: Vec::new(),
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let icons = self.icons.borrow();
        match icons.get(key) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(key.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    /// What the player on show sounds like in the mixer of Windows.
    pub fn spotify_player(&self)->bool {
        self.track.as_ref().is_some_and(|t|os::audio::is_spotify(&t.app))
    }
    pub fn player_session(&self) -> Option<&os::audio::Session> {
        let app = self.track.as_ref()?.app.to_lowercase();
        own_session(&app, &self.sound.sessions)
    }
    /// Its own volume, while Spotifast is the player on show.
    pub fn spotifast_volume(&self) -> Option<f32> {
        if self.spotify_player() {return self.spotifast;}
        self.track.as_ref().filter(|t| t.app.eq_ignore_ascii_case(os::spotifast::FILE)).and(self.spotifast)
    }
    /// Where Spotifast runs from, while it is the player on show.
    pub fn spotifast_path(&self) -> Option<String> {
        if self.spotify_player() {
            return self.wins.iter().find(|w|os::audio::is_spotify(&w.exe)).map(|w|format!("spotify-window:{}",w.hwnd));
        }
        self.track.as_ref().filter(|t| t.app.eq_ignore_ascii_case(os::spotifast::FILE))?;
        let its = |p: &&str| p.rsplit_once('\\').is_some_and(|(_, f)| f.eq_ignore_ascii_case(os::spotifast::FILE));
        let sounds = self.sound.sessions.iter().map(|s| s.exe.as_str());
        sounds.chain(self.wins.iter().map(|w| w.exe.as_str())).find(its).map(str::to_owned)
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    pub fn click_windows(&self,id:&str,monitor:isize)->Vec<isize>{
        let windows=self.windows_on(id,monitor);
        let prefer_here=self.cfg.bar.open_here && windows.iter().any(|w|w.monitor==monitor);
        windows.into_iter().filter(|w|!prefer_here || w.monitor==monitor).map(|w|w.hwnd).collect()
    }
    pub fn shows_music(&self, monitor: isize) -> bool {
        let Some(name) = self.cfg.bar.music_display.as_deref() else {
            return self.music_displays.iter().find(|d| d.2 == monitor).map_or(monitor == self.main, |d| d.1);
        };
        if name == "*" { return true; }
        self.music_displays.iter().find(|d| d.0.eq_ignore_ascii_case(name))
            .map_or_else(|| self.music_displays.iter().any(|d| d.2 == monitor && d.1), |d| d.2 == monitor)
    }
    pub fn pill_on(&self, monitor: isize) -> Pill {
        use smooth_core::config::CenterMode;
        let content = match self.pill_for(Some(monitor)) {
            Pill::Media if !self.shows_music(monitor) => Pill::Idle,
            other => other,
        };
        if self.collapsed.contains(&monitor) && !matches!(content,Pill::Code | Pill::Toast | Pill::Volume | Pill::Shot) {
            return Pill::Handle;
        }
        if content == Pill::Idle
            && matches!(self.cfg.bar.center_mode, CenterMode::AutoHide | CenterMode::Notices)
            && self.music_displays.iter().any(|d| d.2 == monitor && (!d.1 || self.cfg.bar.handle_primary))
        {
            Pill::Handle
        } else {
            content
        }
    }
    pub fn pill(&self) -> Pill {
        self.pill_for(None)
    }
    pub fn follow_alerts(&mut self,monitor:isize)->bool {
        if !self.cfg.alerts.cursor_alerts {return false}
        let mut changed=false;
        if let Some(t)=&mut self.toast {changed |= t.monitor!=monitor; t.monitor=monitor;}
        if let Some(c)=&mut self.code {changed |= c.monitor!=monitor; c.monitor=monitor;}
        changed
    }
    pub fn alert_on(&self, target: isize, monitor: isize) -> bool {
        if !self.cfg.alerts.cursor_alerts { return true; }
        let destination = if self.music_displays.iter().any(|d| d.2 == target) { target } else { self.main };
        monitor == destination
    }
    fn pill_for(&self, monitor: Option<isize>) -> Pill {
        let on_screen = |target| monitor.is_none_or(|m| self.alert_on(target, m));
        let now = Instant::now();
        let media = self.track.as_ref().filter(|t| !self.cfg.home.music_only_island || os::media::island_player(&t.app));
        let toast = self.toast.as_ref().filter(|t| on_screen(t.monitor)).map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        // An older private code can remain available for copying after a newer chat alert.
        if let (Some(end),Some(code))=(toast,self.code.as_ref().filter(|c|c.until>now && on_screen(c.monitor))) {
            if end + crate::app::CODE > code.until + std::time::Duration::from_secs(self.cfg.alerts.seconds as u64) {
                return Pill::Toast;
            }
        }
        if self.cfg.bar.center_mode == smooth_core::config::CenterMode::Notices {
            return if self.code.as_ref().is_some_and(|c| c.until > now && on_screen(c.monitor)) { Pill::Code }
                else if toast.is_some() { Pill::Toast } else { Pill::Idle };
        }
        if self.volume_until.is_some_and(|t| t > now) {
            Pill::Volume
        } else if self.code.as_ref().is_some_and(|c| c.until > now && on_screen(c.monitor)) {
            Pill::Code
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Pill::Shot
        } else if toast.is_some() {
            Pill::Toast
        } else if self.timer.is_some() {
            Pill::Timer
        } else if media.is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if media.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn music_only_keeps_browsers_out_of_the_pill_even_when_paused() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.track = Some(os::media::Track {
            app: "brave.exe".into(), title: String::new(), artist: String::new(), album: String::new(), cover: None, playing: true, position: 0.0, duration: 0.0,
            at: Instant::now(), can_next: false, can_prev: false, can_seek: false, sources: 1,
        });
        assert_eq!(st.pill(), Pill::Idle);
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(st.pill(), Pill::Idle);
        st.cfg.home.music_only_island = false;
        assert_eq!(st.pill(), Pill::Media);
        st.cfg.home.music_only_island = true;
        st.track.as_mut().unwrap().app = "spotifast.exe".into();
        st.cfg.bar.handle_primary=false;
        st.music_displays = vec![("A".into(), false, 1), ("B".into(), true, 2)];
        assert_eq!(st.pill_on(1), Pill::Idle);
        assert_eq!(st.pill_on(2), Pill::Media);
        st.cfg.bar.music_display = Some("a".into());
        assert_eq!(st.pill_on(1), Pill::Media);
        assert_eq!(st.pill_on(2), Pill::Idle);
        st.cfg.bar.music_display = Some("*".into());
        assert_eq!(st.pill_on(1), Pill::Media);
        assert_eq!(st.pill_on(2), Pill::Media);
        st.cfg.bar.music_display = Some("unplugged".into());
        assert_eq!(st.pill_on(2), Pill::Media);
        assert_eq!(st.pill(), Pill::Media);
        st.track.as_mut().unwrap().playing = true;
        st.toast = Some(Toast {
            monitor: 1,
            note: os::notify::Note { id: 1, app: "Discord".into(), aumid: String::new(), title: "Test".into(),
                body: String::new(), at: 0, face: None, discord_args: None, link: None },
            until: Instant::now() + std::time::Duration::from_secs(10),
            to: To::Sender,
        });
        assert_eq!(st.pill_on(1), Pill::Toast);
        assert_eq!(st.pill_on(2), Pill::Media);
        let expiry=st.toast.as_ref().unwrap().until;
        st.code=Some(Code {monitor:1,digits:"123456".into(),from:"Test".into(),copied:false,
            until:Instant::now()+crate::app::CODE-std::time::Duration::from_secs(12)});
        assert_eq!(st.pill_on(1),Pill::Toast);
        st.code=None;
        st.collapsed.push(2);
        assert_eq!(st.pill_on(2),Pill::Handle);
        assert!(st.follow_alerts(2));
        // The selected music display was unplugged. Only the primary (2) can show music.
        assert_eq!(st.pill_on(1),Pill::Idle);
        assert_eq!(st.pill_on(2),Pill::Toast);
        assert!(!st.follow_alerts(2));
        assert!(st.follow_alerts(1));
        assert_eq!(st.toast.as_ref().unwrap().until,expiry);
        assert_eq!(st.pill_on(2),Pill::Handle);
        st.collapsed.clear();
        st.cfg.bar.center_mode = smooth_core::config::CenterMode::Notices;
        assert_eq!(st.pill_on(1), Pill::Toast);
        assert_eq!(st.pill_on(2), Pill::Idle);
    }
    #[test]
    fn notices_stay_on_arrival_monitor_and_fall_back_when_unplugged() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main=1;
        st.music_displays=vec![("A".into(),true,1),("B".into(),false,2)];
        st.code=Some(Code{monitor:2,digits:"123456".into(),from:"Test".into(),copied:false,until:Instant::now()+std::time::Duration::from_secs(10)});
        st.monitor=1;
        assert_eq!(st.pill_on(2),Pill::Code);
        assert_eq!(st.pill_on(1),Pill::Idle);
        let expiry=st.code.as_ref().unwrap().until;
        assert!(st.follow_alerts(1));
        assert_eq!(st.pill_on(2),Pill::Idle);
        assert!(st.follow_alerts(2));
        assert_eq!(st.code.as_ref().unwrap().until,expiry);
        st.cfg.alerts.cursor_alerts=false;
        assert_eq!(st.pill_on(1),Pill::Code);
        st.cfg.alerts.cursor_alerts=true;
        st.music_displays.pop();
        assert_eq!(st.pill_on(1),Pill::Code);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.open_here = true;
        assert_eq!(st.click_windows("a",2),[11]);
        assert_eq!(st.click_windows("b",2),[12]);
        assert!(st.click_windows("missing",2).is_empty());
        st.cfg.bar.open_here = false;
        assert_eq!(st.click_windows("a",2),[10,11]);
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start, alarm: None };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
}

/// The session of a player, by the name it has in the media controls (in lower case): its file, or an id with the
/// name of the program in it.
fn own_session<'a>(app: &str, sessions: &'a [os::audio::Session]) -> Option<&'a os::audio::Session> {
    let file = |s: &os::audio::Session| s.exe.rsplit('\\').next().unwrap_or("").to_lowercase();
    if app.is_empty() {
        return None;
    }
    if os::audio::is_spotify(app) {
        return sessions.iter().filter(|s|os::audio::is_spotify(&s.exe)).max_by_key(|s|s.playing);
    }
    if let Some(s) = sessions.iter().find(|s| file(s) == app || s.exe.to_lowercase() == app) {
        return Some(s);
    }
    if app.ends_with(".exe") {
        return None;
    }
    let stem = |s: &os::audio::Session| file(s).trim_end_matches(".exe").to_string();
    sessions.iter().filter(|s| stem(s).len() > 2 && app.contains(&stem(s))).max_by_key(|s| stem(s).len())
}
#[test]
fn a_player_only_gets_its_own_volume() {
    let s = |exe: &str| os::audio::Session { exe: exe.into(), volume: 0.5, muted: false, playing: true };
    let all = [s(r"C:\Games\game.exe"), s(r"C:\Apps\Spotify.exe"), s(r"C:\Apps\spotifast.exe"), s("")];
    let find = |app: &str| own_session(app, &all).map(|s| s.exe.as_str());
    assert_eq!(find("spotifast.exe"), Some(r"C:\Apps\spotifast.exe"));
    assert_eq!(find("spotifyab.spotifymusic_zpdnekdrzrea0!spotify"), Some(r"C:\Apps\Spotify.exe"));
    assert_eq!(find("other.exe"), None);
    assert_eq!(find("308046b0af4a39cb"), None);
    assert_eq!(find(""), None);
}
