//! Tudo que fala com a TV, em threads próprias: a interface nunca espera por uma chamada Luna.

use crate::config::{APP_ID, data_dir, read_json, write_atomic, write_json};
use crate::icons::decode_icon;
use crate::luna::{Luna, shell_quote};
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

const ICON_WORKERS: usize = 3;
const MAX_ICON_BYTES: u64 = 4 * 1024 * 1024;
const HIDDEN_RUNNING: [&str; 6] = [
    APP_ID,
    "com.webos.app.home",
    "com.webos.app.fullhome",
    "com.webos.app.googleassistant",
    "com.webos.app.volume",
    "com.webos.app.notificationcenter",
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AppInfo {
    pub id: String,
    pub title: String,
    pub version: String,
    /// Caminho absoluto do ícone, ou vazio.
    pub icon: String,
    pub icon_color: String,
    pub bg_color: String,
}

impl AppInfo {
    /// Muda quando o app é atualizado ou troca de ícone.
    pub fn icon_key(&self) -> String {
        format!("{}|{}|{}", self.id, self.version, self.icon)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct RunningApp {
    pub id: String,
    pub title: String,
}

pub enum Request {
    Apps,
    Status,
    VolumeUp,
    VolumeDown,
    Mute(bool),
    Backlight(u32),
    ScreenOff,
    Launch { id: String, title: String },
    Running,
    Close { id: String, title: String },
    CloseAll,
}

pub enum Event {
    Apps(Result<Vec<AppInfo>, String>),
    /// `changed`: resposta a um comando do usuário, que merece aviso na tela.
    Audio {
        volume: i64,
        muted: bool,
        changed: bool,
    },
    Backlight {
        value: u32,
        changed: bool,
    },
    Network {
        connected: bool,
        label: String,
    },
    Running(Vec<RunningApp>),
    Closed(String),
    Failed(String),
    Icon {
        key: String,
        pixels: Vec<u8>,
    },
    Wallpaper {
        url: String,
        image: Option<(usize, usize, Vec<u8>)>,
    },
}

/// Envia eventos à thread de UI e a acorda.
#[derive(Clone)]
pub struct Notifier {
    tx: Sender<Event>,
    wake: fn(),
}

impl Notifier {
    pub fn new(wake: fn()) -> (Self, Receiver<Event>) {
        let (tx, rx) = channel();
        (Self { tx, wake }, rx)
    }
    pub fn send(&self, event: Event) {
        let _ = self.tx.send(event);
        (self.wake)();
    }
}

pub struct IconJob {
    pub key: String,
    pub path: String,
}

pub struct System {
    /// Ações do usuário; separadas para não esperarem atrás de consultas lentas.
    actions: Sender<Request>,
    queries: Sender<Request>,
    icons: Sender<IconJob>,
}

impl System {
    /// `demo` simula a TV, para desenvolver no computador.
    pub fn start(events: Notifier, demo: bool) -> Self {
        let worker = |events: Notifier| {
            let (tx, rx) = channel::<Request>();
            thread::spawn(move || if demo { demo_worker(rx, events) } else { tv_worker(rx, events) });
            tx
        };
        let (icons, icon_rx) = channel();
        let icon_rx = Arc::new(Mutex::new(icon_rx));
        for _ in 0..ICON_WORKERS {
            let (rx, events) = (icon_rx.clone(), events.clone());
            thread::spawn(move || icon_worker(&rx, &events, demo));
        }
        let queries = worker(events.clone());
        // Na demonstração há um só estado simulado, logo uma só thread.
        let actions = if demo { queries.clone() } else { worker(events) };
        Self { actions, queries, icons }
    }

    pub fn send(&self, request: Request) {
        let queue = match request {
            Request::Apps | Request::Status | Request::Running => &self.queries,
            _ => &self.actions,
        };
        let _ = queue.send(request);
    }

    pub fn load_icon(&self, job: IconJob) {
        let _ = self.icons.send(job);
    }
}

// -------------------------------------------------------------------------------- TV

fn tv_worker(rx: Receiver<Request>, events: Notifier) {
    let mut luna = match Luna::connect() {
        Ok(luna) => luna,
        Err(e) => {
            eprintln!("Luna Bus: {e}");
            for request in rx {
                match request {
                    Request::Apps => events.send(Event::Apps(Err(e.clone()))),
                    Request::Running => events.send(Event::Running(vec![])),
                    Request::Status => {}
                    _ => events.send(Event::Failed("Serviço da TV indisponível".into())),
                }
            }
            return;
        }
    };
    for request in rx {
        handle(&mut luna, request, &events);
    }
}

fn handle(luna: &mut Luna, request: Request, events: &Notifier) {
    match request {
        Request::Apps => events.send(Event::Apps(list_apps(luna))),
        Request::Status => {
            send_audio(luna, events, false);
            if let Ok(r) = luna.call(
                "luna://com.webos.settingsservice/getSystemSettings",
                json!({"category": "picture", "keys": ["backlight"]}),
            ) {
                let v = &r["settings"]["backlight"];
                let value = v.as_str().and_then(|s| s.parse().ok()).or(v.as_u64().map(|n| n as u32));
                if let Some(value) = value {
                    events.send(Event::Backlight { value, changed: false });
                }
            }
            if let Ok(r) = luna.call("luna://com.webos.service.connectionmanager/getStatus", json!({})) {
                let (connected, label) = parse_network(&r);
                events.send(Event::Network { connected, label });
            }
        }
        Request::VolumeUp => audio_command(luna, events, "volumeUp", json!({})),
        Request::VolumeDown => audio_command(luna, events, "volumeDown", json!({})),
        Request::Mute(muted) => audio_command(luna, events, "setMuted", json!({ "muted": muted })),
        Request::Backlight(value) => {
            let result = luna.call(
                "luna://com.webos.settingsservice/setSystemSettings",
                json!({"category": "picture", "settings": {"backlight": value.to_string()}}),
            );
            events.send(match result {
                Ok(_) => Event::Backlight { value, changed: true },
                Err(_) => Event::Failed("Não foi possível ajustar o brilho".into()),
            });
        }
        Request::ScreenOff => {
            let uri = "luna://com.webos.service.tvpower/power/turnOffScreen";
            if luna.call(uri, json!({"standbyMode": "active"})).is_err() {
                events.send(Event::Failed("Não foi possível desligar a tela".into()));
            }
        }
        Request::Launch { id, title } => {
            if luna.call("luna://com.webos.applicationManager/launch", json!({ "id": id })).is_err() {
                events.send(Event::Failed(format!("Não foi possível abrir {title}")));
            }
        }
        Request::Running => events.send(Event::Running(list_running(luna))),
        Request::Close { id, title } => {
            events.send(if close(luna, &id) {
                // O gerenciador leva um instante para tirar o app da lista.
                thread::sleep(Duration::from_millis(400));
                Event::Closed(format!("{title} fechado"))
            } else {
                Event::Failed(format!("Não foi possível fechar {title}"))
            });
        }
        Request::CloseAll => {
            let closed = list_running(luna).iter().filter(|app| close(luna, &app.id)).count();
            thread::sleep(Duration::from_millis(400));
            events.send(Event::Closed(format!("{closed} app(s) fechado(s)")));
        }
    }
}

fn close(luna: &mut Luna, id: &str) -> bool {
    luna.call("luna://com.webos.applicationManager/closeByAppId", json!({ "id": id })).is_ok()
}

fn audio_command(luna: &mut Luna, events: &Notifier, method: &str, params: Value) {
    match luna.call(&format!("luna://com.webos.audio/{method}"), params) {
        Ok(_) => send_audio(luna, events, true),
        Err(_) => events.send(Event::Failed("Não foi possível ajustar o áudio".into())),
    }
}

fn send_audio(luna: &mut Luna, events: &Notifier, changed: bool) {
    // O método e o formato da resposta mudam conforme a versão do webOS.
    let status = ["luna://com.webos.audio/getVolume", "luna://com.webos.service.apiadapter/audio/getStatus"]
        .iter()
        .find_map(|uri| parse_audio(&luna.call(uri, json!({})).ok()?));
    if let Some((volume, muted)) = status {
        events.send(Event::Audio { volume, muted, changed });
    }
}

fn parse_audio(r: &Value) -> Option<(i64, bool)> {
    let status = if r["volumeStatus"].is_object() { &r["volumeStatus"] } else { r };
    let muted = ["muted", "mute", "muteStatus"].iter().find_map(|k| status[*k].as_bool()).unwrap_or(false);
    Some((status["volume"].as_i64()?, muted))
}

fn list_running(luna: &mut Luna) -> Vec<RunningApp> {
    luna.call("luna://com.webos.applicationManager/running", json!({})).map(|r| parse_running(&r)).unwrap_or_default()
}

fn list_apps(luna: &mut Luna) -> Result<Vec<AppInfo>, String> {
    let apps = luna
        .call("luna://com.webos.applicationManager/listLaunchPoints", json!({}))
        .map(|r| parse_apps(&r["launchPoints"]))
        .or_else(|_| {
            luna.call("luna://com.webos.applicationManager/listApps", json!({})).map(|r| parse_apps(&r["apps"]))
        })?;
    write_json("apps.json", &apps);
    Ok(apps)
}

/// Última lista conhecida, para a grade aparecer já no primeiro quadro.
pub fn cached_apps() -> Vec<AppInfo> {
    read_json("apps.json").unwrap_or_default()
}

fn text(item: &Value, keys: &[&str]) -> String {
    keys.iter().filter_map(|k| item[*k].as_str()).find(|s| !s.is_empty()).unwrap_or("").to_string()
}

fn parse_apps(list: &Value) -> Vec<AppInfo> {
    let mut seen = HashSet::new();
    let items = list.as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter_map(|item| {
            let id = text(item, &["id"]);
            if id.is_empty() || id == APP_ID || item["visible"] == false || !seen.insert(id.clone()) {
                return None;
            }
            let mut icon = text(item, &["largeIcon", "icon", "mediumLargeIcon", "miniicon"]);
            if let Some(path) = icon.strip_prefix("file://") {
                icon = path.to_string();
            }
            if !icon.is_empty() && !icon.starts_with('/') {
                let folder = text(item, &["folderPath"]);
                icon = if folder.starts_with('/') && !icon.contains("://") {
                    format!("{}/{icon}", folder.trim_end_matches('/'))
                } else {
                    String::new()
                };
            }
            let title = text(item, &["title", "menuName", "id"]);
            Some(AppInfo {
                id,
                title,
                version: text(item, &["version"]),
                icon,
                icon_color: text(item, &["iconColor"]),
                bg_color: text(item, &["bgColor"]),
            })
        })
        .collect()
}

fn parse_running(reply: &Value) -> Vec<RunningApp> {
    let items = reply["running"].as_array().map(Vec::as_slice).unwrap_or_default();
    items
        .iter()
        .filter(|i| i["defaultWindowType"] != "home" && i["defaultWindowType"] != "overlay")
        .map(|i| RunningApp { id: text(i, &["id"]), title: text(i, &["title", "id"]) })
        .filter(|a| !a.id.is_empty() && !HIDDEN_RUNNING.contains(&a.id.as_str()))
        .collect()
}

fn parse_network(r: &Value) -> (bool, String) {
    let wifi = r["wifi"]["state"] == "connected";
    let wired = r["wired"]["state"] == "connected";
    let connected = r["isInternetConnectionAvailable"] == true || wifi || wired;
    let label = if !connected {
        "Offline"
    } else if wired {
        "Cabo Conectado"
    } else {
        r["wifi"]["ssid"].as_str().filter(|s| !s.is_empty()).unwrap_or("Wi-Fi Conectado")
    };
    (connected, label.to_string())
}

// -------------------------------------------------------------------------------- ícones

fn icon_dir() -> PathBuf {
    data_dir().join("icons")
}

pub fn clear_icon_cache() {
    let _ = fs::remove_dir_all(icon_dir());
}

fn icon_worker(rx: &Mutex<Receiver<IconJob>>, events: &Notifier, demo: bool) {
    let mut luna: Option<Luna> = None;
    loop {
        let job = match rx.lock().map(|rx| rx.recv()) {
            Ok(Ok(job)) => job,
            _ => return,
        };
        let mut hasher = DefaultHasher::new();
        job.key.hash(&mut hasher);
        let cache = icon_dir().join(format!("{:016x}", hasher.finish()));
        // O cache já guarda os pixels prontos: nada a decodificar na próxima abertura.
        let size = crate::gfx::ICON_SIZE * crate::gfx::ICON_SIZE * 4;
        if let Some(pixels) = fs::read(&cache).ok().filter(|p| p.len() == size) {
            events.send(Event::Icon { key: job.key, pixels });
            continue;
        }
        let bytes = read_direct(&job.path).or_else(|| {
            if demo {
                return None;
            }
            if luna.is_none() {
                luna = Luna::connect().ok();
            }
            read_as_root(luna.as_ref()?, &job.path)
        });
        if let Some(pixels) = bytes.and_then(|b| decode_icon(&b)) {
            let _ = fs::create_dir_all(icon_dir());
            let _ = write_atomic(&cache, &pixels);
            events.send(Event::Icon { key: job.key, pixels });
        }
    }
}

fn read_direct(path: &str) -> Option<Vec<u8>> {
    let meta = fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() > MAX_ICON_BYTES {
        return None;
    }
    fs::read(path).ok()
}

/// O jail esconde a pasta de outros apps; o Homebrew Channel lê por nós.
fn read_as_root(luna: &Luna, path: &str) -> Option<Vec<u8>> {
    if !path.starts_with('/') {
        return None;
    }
    let out = luna.exec(&format!("base64 {} | tr -d '\\n'", shell_quote(path))).ok()?;
    let bytes = base64::engine::general_purpose::STANDARD.decode(out.trim()).ok()?;
    (!bytes.is_empty()).then_some(bytes)
}

// -------------------------------------------------------------------------------- demonstração

fn demo_worker(rx: Receiver<Request>, events: Notifier) {
    let apps = json!([
        {"id": "youtube.leanback.v4", "title": "YouTube AdFree", "iconColor": "#ef4444"},
        {"id": "com.ottplayer.app", "title": "IPTV Player", "iconColor": "#06b6d4"},
        {"id": "org.xbmc.kodi", "title": "Kodi", "iconColor": "#0284c7"},
        {"id": "com.limelight.webos", "title": "Moonlight", "iconColor": "#8b5cf6"},
        {"id": "org.webosbrew.hbchannel", "title": "Homebrew Channel", "iconColor": "#ec4899"},
        {"id": "com.webos.app.hdmi1", "title": "HDMI 1", "iconColor": "#10b981"},
        {"id": "com.webos.app.livetv", "title": "TV ao Vivo", "iconColor": "#f59e0b"},
        {"id": "com.palm.app.settings", "title": "Configurações", "iconColor": "#94a3b8"}
    ]);
    let mut apps = parse_apps(&apps);
    // XAVIER_DEMO=40 preenche a grade para testar rolagem.
    let total = std::env::var("XAVIER_DEMO").ok().and_then(|v| v.parse().ok()).unwrap_or(0);
    let icon = std::env::current_dir().unwrap_or_default().join("assets/largeIcon.png");
    for i in apps.len()..total {
        let item = json!([{"id": format!("demo.{i}"), "title": format!("Aplicativo de Demonstração {i}"),
            "icon": icon, "bgColor": "#1e293b"}]);
        apps.extend(parse_apps(&item));
    }
    let (mut volume, mut muted) = (28, false);
    let mut running = vec![
        RunningApp { id: "netflix".into(), title: "Netflix".into() },
        RunningApp { id: "youtube.leanback.v4".into(), title: "YouTube".into() },
    ];
    for request in rx {
        match request {
            Request::Apps => events.send(Event::Apps(Ok(apps.clone()))),
            Request::Status => {
                events.send(Event::Audio { volume, muted, changed: false });
                events.send(Event::Network { connected: true, label: "Rede Local".into() });
            }
            Request::VolumeUp | Request::VolumeDown | Request::Mute(_) => {
                match request {
                    Request::VolumeUp => volume = (volume + 1).min(100),
                    Request::VolumeDown => volume = (volume - 1).max(0),
                    Request::Mute(m) => muted = m,
                    _ => {}
                }
                events.send(Event::Audio { volume, muted, changed: true });
            }
            Request::Backlight(value) => events.send(Event::Backlight { value, changed: true }),
            Request::Running => events.send(Event::Running(running.clone())),
            Request::Close { id, title } => {
                running.retain(|app| app.id != id);
                events.send(Event::Closed(format!("{title} fechado")));
            }
            Request::CloseAll => {
                events.send(Event::Closed(format!("{} app(s) fechado(s)", running.len())));
                running.clear();
            }
            Request::ScreenOff | Request::Launch { .. } => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn apps_are_normalized() {
        let apps = parse_apps(&json!([
            {"id": "a", "title": "A", "icon": "file:///x/i.png"},
            {"id": "a", "title": "repetido"},
            {"id": "b", "menuName": "B", "icon": "i.png", "folderPath": "/apps/b/", "version": "1.2"},
            {"id": "c", "visible": false},
            {"id": "d", "icon": "http://exemplo/i.png", "folderPath": "/d"},
            {"id": APP_ID},
            {"title": "sem id"}
        ]));
        let got: Vec<_> = apps.iter().map(|a| (a.id.as_str(), a.title.as_str(), a.icon.as_str())).collect();
        assert_eq!(got, [("a", "A", "/x/i.png"), ("b", "B", "/apps/b/i.png"), ("d", "d", "")]);
        assert_eq!(apps[1].icon_key(), "b|1.2|/apps/b/i.png");
        assert!(parse_apps(&Value::Null).is_empty());
    }

    #[test]
    fn running_hides_system_windows() {
        let r = parse_running(&json!({"running": [
            {"id": APP_ID}, {"id": "com.webos.app.home"}, {"id": "x", "defaultWindowType": "overlay"}, {"id": "netflix"}
        ]}));
        assert_eq!(r, [RunningApp { id: "netflix".into(), title: "netflix".into() }]);
    }

    #[test]
    fn audio_reply_formats() {
        // Respostas do webOS 4 (com.webos.audio e apiadapter) e do formato aninhado mais novo.
        assert_eq!(parse_audio(&json!({"volume": 10, "muted": true})), Some((10, true)));
        assert_eq!(parse_audio(&json!({"volume": 10, "mute": false})), Some((10, false)));
        assert_eq!(parse_audio(&json!({"volumeStatus": {"volume": 7, "muteStatus": true}})), Some((7, true)));
        assert_eq!(parse_audio(&json!({"returnValue": true})), None);
    }

    #[test]
    fn network_labels() {
        let label = |v| parse_network(&v).1;
        assert_eq!(
            label(json!({"wired": {"state": "connected"}, "wifi": {"state": "connected", "ssid": "x"}})),
            "Cabo Conectado"
        );
        assert_eq!(label(json!({"wifi": {"state": "connected", "ssid": "Casa"}})), "Casa");
        assert_eq!(parse_network(&json!({})), (false, "Offline".to_string()));
    }
}
