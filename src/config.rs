//! Preferências persistidas e diretório de dados.

use crate::gfx::{Color, rgb};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub const APP_ID: &str = "com.usexavier.launcher";
pub const MAX_SHORTCUTS: usize = 6;

pub struct Accent {
    pub id: &'static str,
    pub name: &'static str,
    pub color: Color,
}

pub const ACCENTS: [Accent; 6] = [
    Accent { id: "cyan", name: "Ciano", color: rgb(0x38bdf8) },
    Accent { id: "violet", name: "Violeta", color: rgb(0xa78bfa) },
    Accent { id: "emerald", name: "Esmeralda", color: rgb(0x34d399) },
    Accent { id: "amber", name: "Âmbar", color: rgb(0xfbbf24) },
    Accent { id: "rose", name: "Rosa", color: rgb(0xfb7185) },
    Accent { id: "red", name: "Rubi", color: rgb(0xf87171) },
];

pub const BG_INTERVALS: [(u32, &str); 4] = [(0, "Desligado"), (5, "5 min"), (10, "10 min"), (30, "30 min")];

/// Atalhos sugeridos, em ordem; cada linha lista ids alternativos do mesmo app.
const SUGGESTED: [&[&str]; 6] = [
    &["youtube.leanback.v4", "com.webos.app.youtube"],
    &["com.ottplayer.app", "com.siptv.app", "ssiptv.app", "com.webos.app.iptv"],
    &["org.xbmc.kodi"],
    &["com.limelight.webos", "org.webosbrew.moonlight"],
    &["com.webos.app.hdmi1", "com.webos.app.externalinput.hdmi1"],
    &["com.webos.app.livetv"],
];

pub fn suggested_shortcuts(installed: impl Fn(&str) -> bool) -> Vec<String> {
    SUGGESTED
        .iter()
        .filter_map(|ids| ids.iter().find(|id| installed(id)))
        .map(|id| id.to_string())
        .take(MAX_SHORTCUTS)
        .collect()
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    pub tv_name: String,
    pub tv_subtitle: String,
    pub accent_id: String,
    pub bg_category: String,
    pub bg_index: usize,
    pub custom_bg_url: String,
    pub bg_interval_min: u32,
    /// `None`: sugestão automática.
    pub shortcut_ids: Option<Vec<String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            tv_name: "Xavier TV".into(),
            tv_subtitle: "webOS Launcher".into(),
            accent_id: "cyan".into(),
            bg_category: "nature".into(),
            bg_index: 0,
            custom_bg_url: String::new(),
            bg_interval_min: 10,
            shortcut_ids: None,
        }
    }
}

impl Settings {
    pub fn load() -> Self {
        read_json("config.json").unwrap_or_default()
    }
    pub fn save(&self) {
        write_json("config.json", self);
    }
    pub fn accent(&self) -> &'static Accent {
        ACCENTS.iter().find(|a| a.id == self.accent_id).unwrap_or(&ACCENTS[0])
    }
}

pub fn read_json<T: serde::de::DeserializeOwned>(name: &str) -> Option<T> {
    serde_json::from_slice(&fs::read(data_dir().join(name)).ok()?).ok()
}

pub fn write_json<T: Serialize>(name: &str, value: &T) {
    let result = serde_json::to_vec(value)
        .map_err(std::io::Error::from)
        .and_then(|bytes| write_atomic(&data_dir().join(name), &bytes));
    if let Err(e) = result {
        eprintln!("gravar {name}: {e}");
    }
}

/// Grava em arquivo temporário e renomeia: a TV pode perder energia a qualquer momento.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    fs::write(&tmp, bytes)?;
    fs::rename(&tmp, path)
}

/// Diretório de dados que sobrevive a atualizações do app.
pub fn data_dir() -> &'static Path {
    static DIR: OnceLock<PathBuf> = OnceLock::new();
    DIR.get_or_init(|| {
        if let Some(dir) = std::env::var_os("XAVIER_DATA_DIR") {
            let dir = PathBuf::from(dir);
            let _ = fs::create_dir_all(&dir);
            return dir;
        }
        // O que o jail expõe para escrita varia conforme a versão do webOS e o tipo de instalação.
        let candidates = [
            format!("/media/developer/{APP_ID}"),
            format!("/media/developer/temp/{APP_ID}"),
            format!("/media/internal/.{APP_ID}"),
        ]
        .map(PathBuf::from);
        let writable = |dir: &PathBuf| {
            // Cria só a própria pasta, nunca a hierarquia do sistema.
            let _ = fs::create_dir(dir);
            let probe = dir.join(".probe");
            let ok = fs::write(&probe, b"").is_ok();
            let _ = fs::remove_file(&probe);
            ok
        };
        let used = candidates.iter().find(|d| d.join("config.json").exists() && writable(d));
        used.or_else(|| candidates.iter().find(|d| writable(d))).cloned().unwrap_or_else(|| {
            let dir = std::env::temp_dir().join(APP_ID);
            eprintln!("sem diretório persistente; usando {}", dir.display());
            let _ = fs::create_dir_all(&dir);
            dir
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_config_keeps_defaults() {
        let s: Settings = serde_json::from_str(r#"{"tvName":"Sala","shortcutIds":["a"]}"#).unwrap();
        assert_eq!((s.tv_name.as_str(), s.bg_interval_min), ("Sala", 10));
        assert_eq!(s.shortcut_ids, Some(vec!["a".into()]));
    }

    #[test]
    fn suggestions_use_fallback_ids() {
        let ids = suggested_shortcuts(|id| ["ssiptv.app", "org.xbmc.kodi"].contains(&id));
        assert_eq!(ids, ["ssiptv.app", "org.xbmc.kodi"]);
    }
}
