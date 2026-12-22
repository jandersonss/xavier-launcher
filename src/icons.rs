//! Símbolos da interface (SVG) e conversão dos ícones dos apps para o formato do atlas.

use crate::gfx::ICON_SIZE;
use image::{DynamicImage, ImageReader, Limits, RgbaImage, imageops};
use resvg::{tiny_skia, usvg};
use std::io::Cursor;

macro_rules! symbol {
    ($name:ident, $body:literal) => {
        pub const $name: &str = concat!(
            r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="#fff" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">"##,
            $body,
            "</svg>"
        );
    };
}

symbol!(VOL_DOWN, r#"<path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M16 12h6"/>"#);
symbol!(VOL_UP, r#"<path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M19 9v6M16 12h6"/>"#);
symbol!(
    VOLUME,
    r#"<path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M15.54 8.46a5 5 0 0 1 0 7.07"/><path d="M19.07 4.93a10 10 0 0 1 0 14.14"/>"#
);
symbol!(MUTED, r#"<path d="M11 5L6 9H2v6h4l5 4V5z"/><path d="M22 9l-6 6M16 9l6 6"/>"#);
symbol!(
    BRIGHTNESS,
    r#"<circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/>"#
);
symbol!(POWER, r#"<path d="M18.36 6.64a9 9 0 1 1-12.73 0"/><path d="M12 2v10"/>"#);
symbol!(
    PICTURE,
    r#"<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="8.5" cy="8.5" r="1.5"/><path d="M21 15l-5-5L5 21"/>"#
);
symbol!(
    GEAR,
    r#"<circle cx="12" cy="12" r="3"/><path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 0 1-4 0v-.09A1.65 1.65 0 0 0 9 19.4a1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 0 1 0-4h.09A1.65 1.65 0 0 0 4.6 9a1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33H9a1.65 1.65 0 0 0 1-1.51V3a2 2 0 0 1 4 0v.09a1.65 1.65 0 0 0 1 1.51 1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82V9a1.65 1.65 0 0 0 1.51 1H21a2 2 0 0 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1z"/>"#
);
symbol!(CLOSE, r#"<path d="M6 6l12 12M18 6L6 18"/>"#);
symbol!(PLUS, r#"<path d="M12 5v14M5 12h14"/>"#);
symbol!(CHECK, r#"<path d="M5 12.5l4.5 4.5L19 7.5" stroke-width="3"/>"#);

/// Rasteriza um SVG centralizado num quadrado; RGBA pré-multiplicado.
pub fn rasterize_svg(svg: &[u8], size: u32) -> Option<Vec<u8>> {
    let tree = usvg::Tree::from_data(svg, &usvg::Options::default()).ok()?;
    let (w, h) = (tree.size().width(), tree.size().height());
    let k = size as f32 / w.max(h);
    let transform =
        tiny_skia::Transform::from_scale(k, k).post_translate((size as f32 - w * k) / 2.0, (size as f32 - h * k) / 2.0);
    let mut pixmap = tiny_skia::Pixmap::new(size, size)?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap.take())
}

/// Decodifica uma imagem com limites: o conteúdo vem de apps de terceiros e da internet.
pub fn decode_image(bytes: &[u8], max_side: u32) -> Result<DynamicImage, String> {
    let mut reader = ImageReader::new(Cursor::new(bytes)).with_guessed_format().map_err(|e| e.to_string())?;
    let mut limits = Limits::default();
    limits.max_image_width = Some(max_side);
    limits.max_image_height = Some(max_side);
    limits.max_alloc = Some(128 * 1024 * 1024);
    reader.limits(limits);
    reader.decode().map_err(|e| e.to_string())
}

/// Ícone de app (PNG, JPEG, WebP ou SVG) no formato do atlas.
pub fn decode_icon(bytes: &[u8]) -> Option<Vec<u8>> {
    let size = ICON_SIZE as u32;
    let Ok(image) = decode_image(bytes, 4096) else {
        return rasterize_svg(bytes, size);
    };
    // Pré-multiplica antes de reduzir, senão as bordas transparentes escurecem ou clareiam.
    let mut image = image.into_rgba8();
    for px in image.pixels_mut() {
        let a = px[3] as u16;
        for k in 0..3 {
            px[k] = (px[k] as u16 * a / 255) as u8;
        }
    }
    let k = size as f32 / image.width().max(image.height()) as f32;
    let w = ((image.width() as f32 * k).round() as u32).clamp(1, size);
    let h = ((image.height() as f32 * k).round() as u32).clamp(1, size);
    let resized = imageops::resize(&image, w, h, imageops::FilterType::CatmullRom);
    let mut out = RgbaImage::new(size, size);
    imageops::replace(&mut out, &resized, ((size - w) / 2) as i64, ((size - h) / 2) as i64);
    Some(out.into_raw())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn icon_is_square_premultiplied_and_centered() {
        // Barra larga, vermelha e semitransparente.
        let src = RgbaImage::from_pixel(64, 16, image::Rgba([255, 0, 0, 128]));
        let mut png = Cursor::new(Vec::new());
        src.write_to(&mut png, image::ImageFormat::Png).unwrap();
        let icon = decode_icon(png.get_ref()).unwrap();
        assert_eq!(icon.len(), ICON_SIZE * ICON_SIZE * 4);
        assert_eq!(&icon[..4], [0, 0, 0, 0]);
        let mid = (ICON_SIZE / 2 * ICON_SIZE + ICON_SIZE / 2) * 4;
        assert!((127..=129).contains(&icon[mid]) && icon[mid + 1] == 0 && (127..=129).contains(&icon[mid + 3]));
    }

    #[test]
    fn svg_icon_and_garbage() {
        assert!(decode_icon(GEAR.as_bytes()).unwrap().iter().any(|&b| b > 200));
        assert!(decode_icon(b"nada aqui").is_none());
    }
}
