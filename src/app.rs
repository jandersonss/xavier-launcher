//! Estado do launcher e reação às teclas, ao ponteiro e aos eventos da TV.

use crate::config::{ACCENTS, BG_INTERVALS, MAX_SHORTCUTS, Settings, suggested_shortcuts};
use crate::gfx::{Gfx, Rect};
use crate::nav::{self, Dir, Hit, Id};
use crate::system::{self, AppInfo, Event, IconJob, Request, RunningApp, System};
use crate::wallpaper::{self, CATEGORIES};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

const TOAST_TIME: Duration = Duration::from_millis(2400);
const WALLPAPER_RETRY: Duration = Duration::from_secs(60);
const FOCUS_TIME: f32 = 0.16;
const BRIGHTNESS_STEPS: [u32; 4] = [100, 80, 50, 25];

pub enum Input {
    Move(Dir),
    Ok,
    Back,
    Red,
    Green,
    Yellow,
    Blue,
    Text(String),
    Erase,
    Pointer(f32, f32),
    Click(f32, f32),
    Wheel(f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Screen {
    Home,
    Settings,
    Picker,
    Running,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Field {
    Name,
    Subtitle,
    Url,
}

/// Região rolável da tela atual.
#[derive(Default)]
pub struct Scroll {
    pub pos: f32,
    pub target: f32,
    pub max: f32,
    pub view: Option<Rect>,
}

pub struct App {
    pub settings: Settings,
    pub apps: Vec<AppInfo>,
    pub apps_error: bool,
    pub apps_loaded: bool,
    pub icons: HashMap<String, Rc<[u8]>>,
    requested_icons: HashSet<String>,
    stale_icons: Vec<String>,
    /// Negativo enquanto a TV não informou.
    pub volume: i64,
    pub muted: bool,
    pub backlight: u32,
    pub online: bool,
    pub net_label: String,
    pub screen: Screen,
    pub running: Option<Vec<RunningApp>>,
    pub focus: Id,
    focus_anim: HashMap<Id, f32>,
    pub home_scroll: Scroll,
    pub modal_scroll: Scroll,
    pub hits: Vec<Hit>,
    pub drafts: [String; 3],
    pub editing: Option<Field>,
    pub toast: Option<(String, Instant)>,
    pub toast_anim: f32,
    wallpaper_url: String,
    wallpaper_since: Instant,
    wallpaper_retry: Option<Instant>,
    system: System,
    wallpapers: Sender<wallpaper::Request>,
    pub dirty: bool,
}

impl App {
    pub fn new(system: System, wallpapers: Sender<wallpaper::Request>) -> Self {
        let mut app = Self {
            settings: Settings::load(),
            apps: vec![],
            apps_error: false,
            apps_loaded: false,
            icons: HashMap::new(),
            requested_icons: HashSet::new(),
            stale_icons: vec![],
            volume: -1,
            muted: false,
            backlight: 80,
            online: true,
            net_label: "Conectando…".into(),
            screen: Screen::Home,
            running: None,
            focus: Id::Shortcut(0),
            focus_anim: HashMap::new(),
            home_scroll: Scroll::default(),
            modal_scroll: Scroll::default(),
            hits: vec![],
            drafts: Default::default(),
            editing: None,
            toast: None,
            toast_anim: 0.0,
            wallpaper_url: String::new(),
            wallpaper_since: Instant::now(),
            wallpaper_retry: None,
            system,
            wallpapers,
            dirty: true,
        };
        app.set_apps(system::cached_apps());
        app.apps_loaded = !app.apps.is_empty();
        app
    }

    /// Consulta de novo o que pode ter mudado enquanto o launcher estava em segundo plano.
    pub fn refresh(&mut self) {
        self.system.send(Request::Apps);
        self.system.send(Request::Status);
        self.dirty = true;
    }

    // ------------------------------------------------------------ apps e atalhos

    fn set_apps(&mut self, apps: Vec<AppInfo>) {
        self.apps = apps;
        for app in &self.apps {
            let key = app.icon_key();
            if !app.icon.is_empty() && self.requested_icons.insert(key.clone()) {
                self.system.load_icon(IconJob { key, path: app.icon.clone() });
            }
        }
    }

    pub fn find_app(&self, id: &str) -> Option<&AppInfo> {
        self.apps.iter().find(|a| a.id == id)
    }

    pub fn shortcut_ids(&self) -> Vec<String> {
        match &self.settings.shortcut_ids {
            Some(ids) => ids.clone(),
            None => suggested_shortcuts(|id| self.find_app(id).is_some()),
        }
    }

    /// Atalhos cujo app continua instalado.
    pub fn shortcuts(&self) -> Vec<&AppInfo> {
        self.shortcut_ids().iter().filter_map(|id| self.find_app(id)).take(MAX_SHORTCUTS).collect()
    }

    fn toggle_shortcut(&mut self, id: String) {
        // Atalhos de apps desinstalados não ocupam vaga.
        let mut ids: Vec<String> = self.shortcuts().iter().map(|a| a.id.clone()).collect();
        if let Some(i) = ids.iter().position(|x| *x == id) {
            ids.remove(i);
        } else if ids.len() >= MAX_SHORTCUTS {
            return self.say(format!("Máximo de {MAX_SHORTCUTS} atalhos"));
        } else {
            ids.push(id);
        }
        self.settings.shortcut_ids = Some(ids);
        self.settings.save();
    }

    fn launch(&mut self, id: String, title: String) {
        self.say(format!("Abrindo {title}..."));
        self.system.send(Request::Launch { id, title });
    }

    fn reload_apps(&mut self) {
        system::clear_icon_cache();
        self.stale_icons.extend(self.requested_icons.drain());
        self.system.send(Request::Apps);
        self.say("Lista de apps atualizada");
    }

    // ------------------------------------------------------------ papel de parede

    pub fn wallpaper_caption(&self) -> String {
        if self.settings.custom_bg_url.is_empty() {
            format!("Fundo: {}", self.current_wallpaper().title)
        } else {
            "Fundo: Personalizado".into()
        }
    }

    fn current_wallpaper(&self) -> &'static wallpaper::Wallpaper {
        let items = wallpaper::category(&self.settings.bg_category).items;
        &items[self.settings.bg_index % items.len()]
    }

    pub fn apply_wallpaper(&mut self, gfx: &Gfx) {
        let url = if self.settings.custom_bg_url.is_empty() {
            self.current_wallpaper().url()
        } else {
            self.settings.custom_bg_url.clone()
        };
        self.wallpaper_since = Instant::now();
        self.wallpaper_retry = None;
        self.wallpaper_url = url.clone();
        let _ = self.wallpapers.send(wallpaper::Request { url, width: gfx.width as u32, height: gfx.height as u32 });
        self.dirty = true;
    }

    fn next_wallpaper(&mut self, gfx: &Gfx) {
        self.settings.custom_bg_url.clear();
        let items = wallpaper::category(&self.settings.bg_category).items;
        self.settings.bg_index = (self.settings.bg_index + 1) % items.len();
        self.settings.save();
        self.apply_wallpaper(gfx);
        self.say(format!("Fundo alterado: {}", self.current_wallpaper().title));
    }

    // ------------------------------------------------------------ telas

    fn open(&mut self, screen: Screen) {
        self.screen = screen;
        self.editing = None;
        self.modal_scroll = Scroll::default();
        // Os alvos da tela anterior não valem mais; o próximo quadro os refaz.
        self.hits.clear();
        self.focus = if screen == Screen::Home { Id::Shortcut(0) } else { Id::Close };
        match screen {
            Screen::Home => self.home_scroll.target = 0.0,
            Screen::Settings => self.reset_drafts(),
            Screen::Running => {
                self.running = None;
                self.system.send(Request::Running);
            }
            Screen::Picker => {}
        }
    }

    fn reset_drafts(&mut self) {
        let s = &self.settings;
        self.drafts = [s.tv_name.clone(), s.tv_subtitle.clone(), s.custom_bg_url.clone()];
    }

    pub fn say(&mut self, text: impl Into<String>) {
        self.toast = Some((text.into(), Instant::now() + TOAST_TIME));
    }

    /// Depois de montar o quadro: se o item focado sumiu, foca algo que exista.
    pub fn repair_focus(&mut self) -> bool {
        if self.hits.is_empty() || self.hits.iter().any(|h| h.id == self.focus) {
            return false;
        }
        let first = |f: fn(&Id) -> bool| self.hits.iter().map(|h| h.id).find(f);
        let fallback = match self.focus {
            Id::Shortcut(_) => first(|id| matches!(id, Id::AddShortcut)),
            Id::AddShortcut => self.hits.iter().map(|h| h.id).rfind(|id| matches!(id, Id::Shortcut(_))),
            Id::OpenRunning(_) | Id::CloseRunning(_) => first(|id| matches!(id, Id::OpenRunning(_))),
            _ => None,
        };
        self.focus = fallback.unwrap_or(self.hits[0].id);
        true
    }

    // ------------------------------------------------------------ entrada

    pub fn input(&mut self, input: Input, gfx: &Gfx) {
        self.dirty = true;
        match input {
            Input::Text(text) => {
                if let Some(field) = self.editing {
                    self.drafts[field as usize].extend(text.chars().filter(|c| !c.is_control()));
                }
            }
            Input::Erase => match self.editing {
                Some(field) => drop(self.drafts[field as usize].pop()),
                None => self.back(),
            },
            Input::Move(dir) => {
                self.editing = None;
                if let Some(id) = nav::next(&self.hits, self.focus, dir) {
                    self.focus = id;
                    self.reveal_focus();
                }
            }
            Input::Ok if self.editing.is_some() => self.editing = None,
            Input::Ok => self.activate(self.focus, gfx),
            Input::Back => self.back(),
            Input::Red => self.system.send(Request::Mute(!self.muted)),
            Input::Green => self.next_wallpaper(gfx),
            Input::Yellow => self.reload_apps(),
            Input::Blue => self.open(Screen::Settings),
            Input::Pointer(x, y) => {
                if let Some(id) = self.hit(x, y).filter(|_| self.editing.is_none()) {
                    self.focus = id;
                }
            }
            Input::Click(x, y) => {
                self.editing = None;
                if let Some(id) = self.hit(x, y) {
                    self.focus = id;
                    self.activate(id, gfx);
                }
            }
            Input::Wheel(dy) => {
                let s = self.scroll();
                s.target = (s.target - dy * 120.0).clamp(0.0, s.max);
            }
        }
    }

    fn back(&mut self) {
        if self.editing.take().is_some() {
            return;
        }
        self.open(if self.screen == Screen::Home { Screen::Running } else { Screen::Home });
    }

    fn hit(&self, x: f32, y: f32) -> Option<Id> {
        let scroll = if self.screen == Screen::Home { &self.home_scroll } else { &self.modal_scroll };
        self.hits
            .iter()
            .find(|h| h.rect.contains(x, y) && (!h.scrolls || scroll.view.is_none_or(|v| v.contains(x, y))))
            .map(|h| h.id)
    }

    pub fn scroll(&mut self) -> &mut Scroll {
        if self.screen == Screen::Home { &mut self.home_scroll } else { &mut self.modal_scroll }
    }

    fn reveal_focus(&mut self) {
        let Some(hit) = self.hits.iter().find(|h| h.id == self.focus).copied() else { return };
        // A primeira linha mostra também o título da seção.
        let to_top = matches!(self.focus, Id::Shortcut(_) | Id::AddShortcut);
        let s = self.scroll();
        let (true, Some(view)) = (hit.scrolls, s.view) else { return };
        let r = hit.rect.expand(24.0);
        let (top, bottom) = (r.y + s.pos - view.y, r.bottom() + s.pos - view.y);
        if to_top {
            s.target = 0.0;
        } else if top < s.target {
            s.target = top;
        } else if bottom > s.target + view.h {
            s.target = bottom - view.h;
        }
        s.target = s.target.clamp(0.0, s.max);
    }

    fn activate(&mut self, id: Id, gfx: &Gfx) {
        match id {
            Id::Brand | Id::Settings => self.open(Screen::Settings),
            Id::VolDown => self.system.send(Request::VolumeDown),
            Id::VolUp => self.system.send(Request::VolumeUp),
            Id::Mute => self.system.send(Request::Mute(!self.muted)),
            Id::Brightness => {
                let i = BRIGHTNESS_STEPS.iter().position(|v| *v == self.backlight).map_or(0, |i| i + 1);
                self.system.send(Request::Backlight(BRIGHTNESS_STEPS[i % BRIGHTNESS_STEPS.len()]));
            }
            Id::ScreenOff => {
                self.say("Desligando painel...");
                self.system.send(Request::ScreenOff);
            }
            Id::NextBg => self.next_wallpaper(gfx),
            Id::Shortcut(i) => {
                if let Some((id, title)) = self.shortcuts().get(i).map(|a| (a.id.clone(), a.title.clone())) {
                    self.launch(id, title);
                }
            }
            Id::App(i) => {
                if let Some((id, title)) = self.apps.get(i).map(|a| (a.id.clone(), a.title.clone())) {
                    self.launch(id, title);
                }
            }
            Id::AddShortcut | Id::EditShortcuts => self.open(Screen::Picker),
            Id::Close => self.open(Screen::Home),
            Id::NameInput => self.editing = Some(Field::Name),
            Id::SubtitleInput => self.editing = Some(Field::Subtitle),
            Id::UrlInput => self.editing = Some(Field::Url),
            Id::SaveIdentity => {
                let name = self.drafts[Field::Name as usize].trim();
                if !name.is_empty() {
                    self.settings.tv_name = name.to_string();
                }
                self.settings.tv_subtitle = self.drafts[Field::Subtitle as usize].trim().to_string();
                self.settings.save();
                self.say("Identificação salva");
            }
            Id::Accent(i) => {
                self.settings.accent_id = ACCENTS[i].id.into();
                self.settings.save();
                self.say(format!("Cor alterada: {}", ACCENTS[i].name));
            }
            Id::Category(i) => {
                self.settings.bg_category = CATEGORIES[i].id.into();
                self.settings.bg_index = 0;
                self.settings.custom_bg_url.clear();
                self.drafts[Field::Url as usize].clear();
                self.settings.save();
                self.apply_wallpaper(gfx);
            }
            Id::Interval(i) => {
                let minutes = BG_INTERVALS[i].0;
                self.settings.bg_interval_min = minutes;
                self.settings.save();
                self.wallpaper_since = Instant::now();
                self.say(match minutes {
                    0 => "Troca automática desligada".into(),
                    m => format!("Troca a cada {m} min"),
                });
            }
            Id::ApplyUrl => {
                let url = self.drafts[Field::Url as usize].trim().to_string();
                if !url.is_empty() {
                    self.settings.custom_bg_url = url;
                    self.settings.save();
                    self.apply_wallpaper(gfx);
                    self.say("Fundo personalizado aplicado");
                }
            }
            Id::ClearUrl => {
                self.settings.custom_bg_url.clear();
                self.drafts[Field::Url as usize].clear();
                self.settings.save();
                self.apply_wallpaper(gfx);
                self.say("Fundo padrão restaurado");
            }
            Id::AutoShortcuts => {
                self.settings.shortcut_ids = None;
                self.settings.save();
                self.say("Acesso rápido automático");
            }
            Id::TvSettings => {
                self.open(Screen::Home);
                self.launch("com.palm.app.settings".into(), "Configurações".into());
            }
            Id::RefreshApps => self.reload_apps(),
            Id::Reset => {
                self.settings = Settings::default();
                self.settings.save();
                self.reset_drafts();
                self.apply_wallpaper(gfx);
                self.say("Padrões restaurados");
            }
            Id::Pick(i) => {
                if let Some(id) = self.apps.get(i).map(|a| a.id.clone()) {
                    self.toggle_shortcut(id);
                }
            }
            Id::OpenRunning(i) => {
                if let Some(app) = self.running_app(i) {
                    self.open(Screen::Home);
                    self.launch(app.id, app.title);
                }
            }
            Id::CloseRunning(i) => {
                if let Some(app) = self.running_app(i) {
                    self.system.send(Request::Close { id: app.id, title: app.title });
                }
            }
            Id::CloseAll => self.system.send(Request::CloseAll),
        }
    }

    fn running_app(&self, i: usize) -> Option<RunningApp> {
        self.running.as_ref()?.get(i).cloned()
    }

    // ------------------------------------------------------------ eventos

    pub fn event(&mut self, event: Event, gfx: &mut Gfx) {
        self.dirty = true;
        match event {
            Event::Apps(Ok(apps)) => {
                for key in self.stale_icons.drain(..) {
                    self.icons.remove(&key);
                    gfx.forget_icon(&key);
                }
                if !self.apps_loaded && self.screen == Screen::Home {
                    self.focus = Id::Shortcut(0);
                }
                (self.apps_error, self.apps_loaded) = (false, true);
                self.set_apps(apps);
            }
            // Mantém a última lista conhecida na tela.
            Event::Apps(Err(_)) => (self.apps_error, self.apps_loaded) = (true, true),
            Event::Audio { volume, muted, changed } => {
                if changed {
                    self.say(match (muted, self.muted) {
                        (true, _) => "Áudio silenciado".into(),
                        (false, true) => "Áudio restaurado".into(),
                        _ => format!("Volume: {volume}%"),
                    });
                }
                (self.volume, self.muted) = (volume, muted);
            }
            Event::Backlight { value, changed } => {
                self.backlight = value;
                if changed {
                    self.say(format!("Brilho da tela: {value}%"));
                }
            }
            Event::Network { connected, label } => {
                // A rede costuma subir depois do launcher quando a TV liga.
                if connected && !self.online && self.wallpaper_retry.is_some() {
                    self.wallpaper_retry = Some(Instant::now());
                }
                (self.online, self.net_label) = (connected, label);
            }
            Event::Running(list) => {
                let first_load = self.running.is_none();
                if self.screen == Screen::Running && first_load && !list.is_empty() {
                    self.focus = Id::OpenRunning(0);
                }
                self.running = Some(list);
            }
            Event::Closed(message) => {
                self.say(message);
                if self.screen == Screen::Running {
                    self.system.send(Request::Running);
                }
            }
            Event::Failed(message) => self.say(message),
            Event::Icon { key, pixels } => {
                gfx.forget_icon(&key);
                self.icons.insert(key, pixels.into());
            }
            Event::Wallpaper { url, image } if url == self.wallpaper_url => {
                if image.is_none() && !self.settings.custom_bg_url.is_empty() {
                    self.say("Não foi possível carregar o fundo personalizado");
                } else if image.is_none() {
                    self.wallpaper_retry = Some(Instant::now() + WALLPAPER_RETRY);
                }
                gfx.set_wallpaper(image);
            }
            Event::Wallpaper { .. } => {}
        }
    }

    // ------------------------------------------------------------ tempo

    /// Prazos vencidos (aviso, troca de fundo). Só roda com o launcher visível.
    pub fn tick(&mut self, gfx: &Gfx) {
        let now = Instant::now();
        if self.toast.as_ref().is_some_and(|(_, until)| *until <= now) {
            self.dirty = true;
        }
        if self.wallpaper_deadline().is_some_and(|at| at <= now) {
            self.next_wallpaper(gfx);
        } else if self.wallpaper_retry.is_some_and(|at| at <= now) {
            self.apply_wallpaper(gfx);
        }
    }

    fn wallpaper_deadline(&self) -> Option<Instant> {
        let minutes = self.settings.bg_interval_min;
        (minutes > 0).then(|| self.wallpaper_since + Duration::from_secs(minutes as u64 * 60))
    }

    /// Quando a tela precisa ser reavaliada, se nada acontecer antes.
    pub fn next_deadline(&self) -> Option<Instant> {
        [self.toast.as_ref().map(|t| t.1), self.wallpaper_deadline(), self.wallpaper_retry].into_iter().flatten().min()
    }

    /// Avança as animações; devolve se alguma continua.
    pub fn animate(&mut self, dt: f32) -> bool {
        let mut active = false;
        self.focus_anim.entry(self.focus).or_insert(0.0);
        let focus = self.focus;
        self.focus_anim.retain(|id, v| {
            let target = if *id == focus { 1.0 } else { 0.0 };
            if *v != target {
                let step = dt / FOCUS_TIME;
                *v = if target > *v { (*v + step).min(1.0) } else { (*v - step).max(0.0) };
                active = true;
            }
            *v > 0.0 || *id == focus
        });
        for s in [&mut self.home_scroll, &mut self.modal_scroll] {
            s.target = s.target.clamp(0.0, s.max);
            if s.pos != s.target {
                s.pos += (s.target - s.pos) * (1.0 - (-dt * 16.0).exp());
                if (s.pos - s.target).abs() < 0.5 {
                    s.pos = s.target;
                }
                active = true;
            }
        }
        let now = Instant::now();
        let showing = self.toast.as_ref().is_some_and(|(_, until)| *until > now);
        let target = if showing { 1.0 } else { 0.0 };
        if self.toast_anim != target {
            let step = dt / 0.2;
            self.toast_anim =
                if showing { (self.toast_anim + step).min(1.0) } else { (self.toast_anim - step).max(0.0) };
            active = true;
        } else if !showing {
            self.toast = None;
        }
        active
    }

    /// Intensidade do foco de 0 a 1, já suavizada.
    pub fn focus_level(&self, id: Id) -> f32 {
        let t = self.focus_anim.get(&id).copied().unwrap_or(0.0);
        1.0 - (1.0 - t).powi(3)
    }
}
