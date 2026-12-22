//! Papéis de parede: catálogo, download com cache em disco e decodificação fora da thread de UI.

use crate::config::{data_dir, write_atomic};
use crate::icons::decode_image;
use crate::system::{Event, Notifier};
use image::{RgbImage, imageops};
use std::collections::hash_map::DefaultHasher;
use std::fs;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Sender, channel};
use std::time::Duration;

const MAX_DOWNLOAD: u64 = 25 * 1024 * 1024;

pub struct Wallpaper {
    pub title: &'static str,
    photo: &'static str,
}

pub struct Category {
    pub id: &'static str,
    pub name: &'static str,
    pub items: &'static [Wallpaper],
}

const fn photo(title: &'static str, photo: &'static str) -> Wallpaper {
    Wallpaper { title, photo }
}

pub const CATEGORIES: [Category; 4] = [
    Category {
        id: "nature",
        name: "Natureza",
        items: &[
            photo("Montanhas ao Amanhecer", "1506744038136-46273834b3fb"),
            photo("Aurora Boreal", "1531366936337-7c912a4589a7"),
            photo("Floresta Nebulosa", "1448375240586-882707db888b"),
            photo("Costa Oceânica", "1507525428034-b723cf961d3e"),
        ],
    },
    Category {
        id: "space",
        name: "Espaço",
        items: &[
            photo("Nebulosa Profunda", "1462331940025-496dfbfc7564"),
            photo("Via Láctea", "1419242902214-272b3f66ee7a"),
            photo("Horizonte Cósmico", "1451187580459-43490279c0fa"),
        ],
    },
    Category {
        id: "architecture",
        name: "Arquitetura",
        items: &[
            photo("Tóquio Noturna", "1540959733332-eab4deabeeaf"),
            photo("Linhas Modernas", "1486406146926-c627a92ad1ab"),
        ],
    },
    Category {
        id: "minimal",
        name: "Minimalista",
        items: &[
            photo("Ondas Escuras", "1618005182384-a83a8bd57fbe"),
            photo("Gradiente Abstrato", "1557683316-973673baf926"),
        ],
    },
];

pub fn category(id: &str) -> &'static Category {
    CATEGORIES.iter().find(|c| c.id == id).unwrap_or(&CATEGORIES[0])
}

impl Wallpaper {
    pub fn url(&self) -> String {
        format!("https://images.unsplash.com/photo-{}?fm=jpg&fit=crop&w=1920&q=85", self.photo)
    }
}

pub struct Request {
    pub url: String,
    pub width: u32,
    pub height: u32,
}

pub fn spawn(events: Notifier) -> Sender<Request> {
    // `ring` está marcado como obsoleto só por não ter algoritmos pós-quânticos, irrelevante aqui.
    // A instalação só falha se já houver um provedor, o que também serve.
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let (tx, rx) = channel::<Request>();
    std::thread::spawn(move || {
        while let Ok(mut request) = rx.recv() {
            // Só a troca mais recente interessa.
            while let Ok(newer) = rx.try_recv() {
                request = newer;
            }
            let image = load(&request).map_err(|e| eprintln!("papel de parede: {e}")).ok();
            events.send(Event::Wallpaper { url: request.url, image });
        }
    });
    tx
}

fn cache_path(url: &str) -> PathBuf {
    let mut hasher = DefaultHasher::new();
    url.hash(&mut hasher);
    data_dir().join("wallpapers").join(format!("{:016x}", hasher.finish()))
}

fn load(request: &Request) -> Result<(usize, usize, Vec<u8>), String> {
    let path = cache_path(&request.url);
    let image = match fs::read(&path).ok().and_then(|bytes| decode_image(&bytes, 8192).ok()) {
        Some(image) => image,
        None => {
            let bytes = download(&request.url)?;
            let image = decode_image(&bytes, 8192)?;
            // Falha ao gravar o cache não impede de mostrar a imagem.
            if let Err(e) = store(&path, &bytes) {
                eprintln!("cache de papel de parede: {e}");
            }
            image
        }
    };
    let image = cover(image.into_rgb8(), request.width, request.height);
    Ok((request.width as usize, request.height as usize, image.into_raw()))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with("https://") && !url.starts_with("http://") {
        return Err("a URL precisa começar com http:// ou https://".into());
    }
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(30))).build().into();
    agent
        .get(url)
        .header("Accept", "image/jpeg,image/png,image/webp")
        .call()
        .and_then(|mut r| r.body_mut().with_config().limit(MAX_DOWNLOAD).read_to_vec())
        .map_err(|e| e.to_string())
}

/// Guarda o arquivo e descarta os que não são do catálogo (URLs personalizadas antigas).
fn store(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = data_dir().join("wallpapers");
    fs::create_dir_all(&dir)?;
    let mut keep: Vec<PathBuf> = CATEGORIES.iter().flat_map(|c| c.items).map(|w| cache_path(&w.url())).collect();
    keep.push(path.to_path_buf());
    for entry in fs::read_dir(&dir)?.flatten() {
        if !keep.contains(&entry.path()) {
            let _ = fs::remove_file(entry.path());
        }
    }
    write_atomic(path, bytes)
}

/// Equivalente a `object-fit: cover`. Só reamostra quando o tamanho exige.
fn cover(image: RgbImage, w: u32, h: u32) -> RgbImage {
    let k = (w as f32 / image.width() as f32).max(h as f32 / image.height() as f32);
    let sw = ((image.width() as f32 * k).round() as u32).max(w);
    let sh = ((image.height() as f32 * k).round() as u32).max(h);
    let image = if (sw, sh) == image.dimensions() {
        image
    } else {
        imageops::resize(&image, sw, sh, imageops::FilterType::Triangle)
    };
    imageops::crop_imm(&image, (sw - w) / 2, (sh - h) / 2, w, h).to_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cover_always_fills_the_target() {
        for (w, h) in [(1920, 1280), (1920, 800), (300, 1000), (1920, 1080), (7, 5)] {
            assert_eq!(cover(RgbImage::new(w, h), 1920, 1080).dimensions(), (1920, 1080));
        }
    }

    #[test]
    fn cover_keeps_the_center() {
        let image = RgbImage::from_fn(100, 300, |_, y| image::Rgb([if (100..200).contains(&y) { 255 } else { 0 }; 3]));
        let out = cover(image, 100, 100);
        assert!(out.pixels().all(|p| p[0] == 255));
    }

    #[test]
    fn only_http_urls_are_fetched() {
        assert!(download("file:///etc/passwd").is_err());
    }
}
