//! Renderizador OpenGL ES 2.0.
//!
//! Tudo na interface (retângulos arredondados, sombras, texto, ícones) é o mesmo quad, com o mesmo
//! shader e a mesma textura de atlas, então cada trecho recortado da tela custa um draw call.
//! O papel de parede tem um programa próprio, com crossfade e o escurecimento embutidos.

use ab_glyph::{Font, FontRef, GlyphId, PxScale};
use glow::HasContext;
use std::collections::HashMap;
use std::rc::Rc;

pub const DESIGN_WIDTH: f32 = 1920.0;
const ATLAS_SIZE: i32 = 2048;
/// Limite do índice u16: 4 vértices por quad.
const MAX_QUADS: usize = 16_384;
/// O papel de parede sobe para a GPU em faixas, para não travar uma animação em andamento.
const UPLOAD_ROWS_PER_FRAME: usize = 120;
pub const ICON_SIZE: usize = 128;

/// RGBA com alfa direto (não pré-multiplicado).
pub type Color = [f32; 4];

pub const fn rgb(hex: u32) -> Color {
    rgba(hex, 1.0)
}

pub const fn rgba(hex: u32, a: f32) -> Color {
    [((hex >> 16) & 255) as f32 / 255.0, ((hex >> 8) & 255) as f32 / 255.0, (hex & 255) as f32 / 255.0, a]
}

pub fn fade(c: Color, k: f32) -> Color {
    [c[0], c[1], c[2], c[3] * k]
}

pub fn mix(a: Color, b: Color, t: f32) -> Color {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }
    pub fn cx(&self) -> f32 {
        self.x + self.w / 2.0
    }
    pub fn cy(&self) -> f32 {
        self.y + self.h / 2.0
    }
    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }
    pub fn right(&self) -> f32 {
        self.x + self.w
    }
    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
    pub fn expand(&self, d: f32) -> Self {
        Self::new(self.x - d, self.y - d, self.w + 2.0 * d, self.h + 2.0 * d)
    }
    /// Escala em torno do centro de `pivot`.
    pub fn scaled(&self, s: f32, pivot: &Rect) -> Self {
        let (cx, cy) = (pivot.cx(), pivot.cy());
        Self::new(cx + (self.x - cx) * s, cy + (self.y - cy) * s, self.w * s, self.h * s)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub enum Weight {
    Regular,
    SemiBold,
    Bold,
}

#[derive(Clone, Copy)]
pub struct TextStyle {
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    local: [f32; 2],
    half: [f32; 2],
    /// raio, borda, suavização
    shape: [f32; 3],
    fill: [u8; 4],
    border: [u8; 4],
}

#[derive(Clone, Copy)]
struct Slot {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
}

#[derive(Clone, Copy)]
struct GlyphSlot {
    slot: Slot,
    /// Deslocamento do bitmap em relação à origem na linha de base, em pixels físicos.
    dx: f32,
    dy: f32,
}

#[derive(PartialEq, Eq, Hash)]
enum Key {
    Glyph(Weight, GlyphId, u32),
    Symbol(&'static str, u32),
    Icon(String),
}

/// Atlas com alocação em prateleiras.
struct Atlas {
    texture: glow::Texture,
    x: i32,
    y: i32,
    row: i32,
    full: bool,
    slots: HashMap<Key, Option<GlyphSlot>>,
}

impl Atlas {
    fn reset(&mut self) {
        // O primeiro bloco 4x4 é branco sólido: é a "textura" dos retângulos lisos.
        (self.x, self.y, self.row) = (6, 1, 4);
        self.full = false;
        self.slots.clear();
    }

    fn alloc(&mut self, w: i32, h: i32) -> Option<Slot> {
        if self.x + w + 1 > ATLAS_SIZE {
            self.y += self.row + 1;
            self.x = 1;
            self.row = 0;
        }
        if self.y + h + 1 > ATLAS_SIZE || w + 2 > ATLAS_SIZE {
            self.full = true;
            return None;
        }
        let slot = Slot { x: self.x, y: self.y, w, h };
        self.x += w + 1;
        self.row = self.row.max(h);
        Some(slot)
    }

    /// `pixels` é RGBA pré-multiplicado.
    fn insert(&mut self, gl: &glow::Context, w: usize, h: usize, pixels: &[u8]) -> Option<Slot> {
        let slot = self.alloc(w as i32, h as i32)?;
        unsafe {
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.texture));
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                slot.x,
                slot.y,
                slot.w,
                slot.h,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(pixels)),
            );
        }
        Some(slot)
    }
}

struct Upload {
    texture: glow::Texture,
    pixels: Vec<u8>,
    row: usize,
}

/// Papel de parede atual, o que está entrando e o que ainda está subindo para a GPU.
struct Backdrop {
    program: glow::Program,
    u_mix: Option<glow::UniformLocation>,
    fallback: glow::Texture,
    current: Option<glow::Texture>,
    /// `Some(None)` é um crossfade de volta para o gradiente padrão.
    next: Option<Option<glow::Texture>>,
    upload: Option<Upload>,
    t: f32,
}

/// Fonte com glifo e avanço (em frações de em) já resolvidos para os caracteres latinos.
struct Face {
    font: FontRef<'static>,
    upem: f32,
    latin: Vec<(GlyphId, f32)>,
}

impl Face {
    fn new(bytes: &'static [u8]) -> Result<Self, String> {
        let font = FontRef::try_from_slice(bytes).map_err(|e| e.to_string())?;
        let upem = font.units_per_em().unwrap_or(2048.0);
        let mut face = Self { font, upem, latin: Vec::new() };
        face.latin = ('\0'..'\u{250}').map(|c| face.lookup(c)).collect();
        Ok(face)
    }

    fn lookup(&self, c: char) -> (GlyphId, f32) {
        let id = self.font.glyph_id(c);
        (id, self.font.h_advance_unscaled(id) / self.upem)
    }

    fn advance(&self, c: char) -> (GlyphId, f32) {
        self.latin.get(c as usize).copied().unwrap_or_else(|| self.lookup(c))
    }
}

struct Segment {
    clip: Option<Rect>,
    first_quad: usize,
}

pub struct Gfx {
    gl: glow::Context,
    program: glow::Program,
    u_view: Option<glow::UniformLocation>,
    vbo: glow::Buffer,
    ibo: glow::Buffer,
    quad_vbo: glow::Buffer,
    fonts: [Face; 3],
    atlas: Atlas,
    backdrop: Backdrop,
    vertices: Vec<Vertex>,
    segments: Vec<Segment>,
    /// Tamanho físico da superfície.
    pub width: i32,
    pub height: i32,
    /// Pixels físicos por unidade de layout.
    scale: f32,
}

const UI_VS: &str = "
attribute vec2 a_pos; attribute vec2 a_uv; attribute vec2 a_local; attribute vec2 a_half;
attribute vec3 a_shape; attribute vec4 a_fill; attribute vec4 a_border;
uniform vec2 u_view;
varying vec2 v_uv; varying vec2 v_local; varying vec2 v_half; varying vec3 v_shape;
varying vec4 v_fill; varying vec4 v_border;
void main() {
  v_uv = a_uv; v_local = a_local; v_half = a_half; v_shape = a_shape;
  v_fill = a_fill; v_border = a_border;
  gl_Position = vec4(a_pos.x / u_view.x * 2.0 - 1.0, 1.0 - a_pos.y / u_view.y * 2.0, 0.0, 1.0);
}";

const FS_PRECISION: &str = "
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif
";

// SDF de retângulo arredondado. Cores entram com alfa direto e saem pré-multiplicadas.
const UI_FS: &str = "
uniform sampler2D u_atlas;
varying vec2 v_uv; varying vec2 v_local; varying vec2 v_half; varying vec3 v_shape;
varying vec4 v_fill; varying vec4 v_border;
void main() {
  vec2 q = abs(v_local) - v_half + v_shape.x;
  float d = length(max(q, 0.0)) + min(max(q.x, q.y), 0.0) - v_shape.x;
  float cover = 1.0 - smoothstep(-v_shape.z, v_shape.z, d);
  vec4 fill = texture2D(u_atlas, v_uv) * vec4(v_fill.rgb * v_fill.a, v_fill.a);
  vec4 border = vec4(v_border.rgb * v_border.a, v_border.a);
  float edge = v_shape.y > 0.0 ? smoothstep(-0.5, 0.5, d + v_shape.y) : 0.0;
  // Borda negativa: brilho, só do lado de fora.
  if (v_shape.y < 0.0) cover *= smoothstep(-0.5, 0.5, d);
  gl_FragColor = mix(fill, border + fill * (1.0 - border.a), edge) * cover;
}";

const BG_VS: &str = "
attribute vec2 a_pos; varying vec2 v_uv;
void main() { v_uv = vec2(a_pos.x, 1.0 - a_pos.y); gl_Position = vec4(a_pos * 2.0 - 1.0, 0.0, 1.0); }";

const BG_FS: &str = "
uniform sampler2D u_a; uniform sampler2D u_b; uniform float u_mix;
varying vec2 v_uv;
void main() {
  vec3 c = texture2D(u_a, v_uv).rgb;
  if (u_mix > 0.0) c = mix(c, texture2D(u_b, v_uv).rgb, u_mix);
  float y = v_uv.y;
  float s = y < 0.36 ? mix(0.72, 0.36, y / 0.36)
          : y < 0.84 ? mix(0.36, 0.88, (y - 0.36) / 0.48)
                     : mix(0.88, 0.96, (y - 0.84) / 0.16);
  gl_FragColor = vec4(mix(c, vec3(0.024, 0.031, 0.055), s), 1.0);
}";

const UI_ATTRIBS: [&str; 7] = ["a_pos", "a_uv", "a_local", "a_half", "a_shape", "a_fill", "a_border"];

unsafe fn link(gl: &glow::Context, vs: &str, fs: &str, attribs: &[&str]) -> Result<glow::Program, String> {
    unsafe {
        let program = gl.create_program()?;
        for (kind, source) in
            [(glow::VERTEX_SHADER, vs.to_string()), (glow::FRAGMENT_SHADER, format!("{FS_PRECISION}{fs}"))]
        {
            let shader = gl.create_shader(kind)?;
            gl.shader_source(shader, &source);
            gl.compile_shader(shader);
            if !gl.get_shader_compile_status(shader) {
                return Err(gl.get_shader_info_log(shader));
            }
            gl.attach_shader(program, shader);
        }
        for (i, name) in attribs.iter().enumerate() {
            gl.bind_attrib_location(program, i as u32, name);
        }
        gl.link_program(program);
        if !gl.get_program_link_status(program) {
            return Err(gl.get_program_info_log(program));
        }
        Ok(program)
    }
}

unsafe fn new_texture(
    gl: &glow::Context,
    format: u32,
    w: i32,
    h: i32,
    pixels: Option<&[u8]>,
) -> Result<glow::Texture, String> {
    unsafe {
        let texture = gl.create_texture()?;
        gl.active_texture(glow::TEXTURE0);
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        for (key, value) in [
            (glow::TEXTURE_MIN_FILTER, glow::LINEAR),
            (glow::TEXTURE_MAG_FILTER, glow::LINEAR),
            (glow::TEXTURE_WRAP_S, glow::CLAMP_TO_EDGE),
            (glow::TEXTURE_WRAP_T, glow::CLAMP_TO_EDGE),
        ] {
            gl.tex_parameter_i32(glow::TEXTURE_2D, key, value as i32);
        }
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            format as i32,
            w,
            h,
            0,
            format,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(pixels),
        );
        Ok(texture)
    }
}

/// Gradiente mostrado enquanto não há papel de parede (ou se ele falhar).
fn fallback_pixels(w: usize, h: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let (u, v) = (x as f32 / w as f32, y as f32 / h as f32);
            let t = (u + v) / 2.0;
            let base = if t < 0.55 {
                mix(rgb(0x07090f), rgb(0x0e1424), t / 0.55)
            } else {
                mix(rgb(0x0e1424), rgb(0x090c14), (t - 0.55) / 0.45)
            };
            let glow_at = |cx: f32, cy: f32, r: f32| {
                let d = ((u - cx).powi(2) + ((v - cy) * 0.5625).powi(2)).sqrt();
                0.3 * (1.0 - d / r).max(0.0)
            };
            let c = mix(base, rgb(0x38bdf8), glow_at(0.18, 0.22, 0.42));
            let c = mix(c, rgb(0xa78bfa), glow_at(0.82, 0.76, 0.46));
            out.extend(c[..3].iter().map(|k| (k * 255.0) as u8));
        }
    }
    out
}

impl Gfx {
    pub fn new(gl: glow::Context, width: i32, height: i32) -> Result<Self, String> {
        unsafe {
            gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
            gl.disable(glow::DEPTH_TEST);
            gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);

            let program = link(&gl, UI_VS, UI_FS, &UI_ATTRIBS)?;
            gl.use_program(Some(program));
            gl.uniform_1_i32(gl.get_uniform_location(program, "u_atlas").as_ref(), 0);
            let u_view = gl.get_uniform_location(program, "u_view");

            let bg = link(&gl, BG_VS, BG_FS, &["a_pos"])?;
            gl.use_program(Some(bg));
            gl.uniform_1_i32(gl.get_uniform_location(bg, "u_a").as_ref(), 0);
            gl.uniform_1_i32(gl.get_uniform_location(bg, "u_b").as_ref(), 1);
            let u_mix = gl.get_uniform_location(bg, "u_mix");

            let vbo = gl.create_buffer()?;
            let ibo = gl.create_buffer()?;
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(ibo));
            let indices: Vec<u8> = (0..MAX_QUADS)
                .flat_map(|q| [0, 1, 2, 2, 1, 3].map(|i| (q * 4 + i) as u16))
                .flat_map(u16::to_ne_bytes)
                .collect();
            gl.buffer_data_u8_slice(glow::ELEMENT_ARRAY_BUFFER, &indices, glow::STATIC_DRAW);

            let quad_vbo = gl.create_buffer()?;
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(quad_vbo));
            let quad: Vec<u8> =
                [0.0f32, 0.0, 1.0, 0.0, 0.0, 1.0, 1.0, 1.0].into_iter().flat_map(f32::to_ne_bytes).collect();
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, &quad, glow::STATIC_DRAW);

            let (fw, fh) = (480, 270);
            let fallback = new_texture(&gl, glow::RGB, fw, fh, Some(&fallback_pixels(fw as usize, fh as usize)))?;
            let texture = new_texture(&gl, glow::RGBA, ATLAS_SIZE, ATLAS_SIZE, None)?;
            gl.tex_sub_image_2d(
                glow::TEXTURE_2D,
                0,
                0,
                0,
                4,
                4,
                glow::RGBA,
                glow::UNSIGNED_BYTE,
                glow::PixelUnpackData::Slice(Some(&[255; 64])),
            );
            let mut atlas = Atlas { texture, x: 0, y: 0, row: 0, full: false, slots: HashMap::new() };
            atlas.reset();

            Ok(Self {
                program,
                u_view,
                vbo,
                ibo,
                quad_vbo,
                fonts: [
                    Face::new(include_bytes!("../assets/fonts/Inter-Regular.ttf"))?,
                    Face::new(include_bytes!("../assets/fonts/Inter-SemiBold.ttf"))?,
                    Face::new(include_bytes!("../assets/fonts/Inter-Bold.ttf"))?,
                ],
                atlas,
                backdrop: Backdrop { program: bg, u_mix, fallback, current: None, next: None, upload: None, t: 0.0 },
                vertices: Vec::new(),
                segments: Vec::new(),
                width,
                height,
                scale: width as f32 / DESIGN_WIDTH,
                gl,
            })
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        if (width, height) != (self.width, self.height) && width > 0 && height > 0 {
            (self.width, self.height) = (width, height);
            self.scale = width as f32 / DESIGN_WIDTH;
            self.atlas.reset();
        }
    }

    /// Altura do layout; a largura é sempre `DESIGN_WIDTH`.
    pub fn design_height(&self) -> f32 {
        self.height as f32 / self.scale
    }

    // ---------------------------------------------------------------- papel de parede

    /// Inicia a troca de fundo. `pixels` é RGB com o tamanho exato da superfície.
    pub fn set_wallpaper(&mut self, image: Option<(usize, usize, Vec<u8>)>) {
        self.finish_crossfade();
        if let Some(old) = self.backdrop.upload.take() {
            unsafe { self.gl.delete_texture(old.texture) };
        }
        match image {
            Some((w, h, pixels)) if (w as i32, h as i32) == (self.width, self.height) => {
                match unsafe { new_texture(&self.gl, glow::RGB, w as i32, h as i32, None) } {
                    Ok(texture) => self.backdrop.upload = Some(Upload { texture, pixels, row: 0 }),
                    Err(e) => eprintln!("textura do papel de parede: {e}"),
                }
            }
            Some(_) => {}
            None if self.backdrop.current.is_some() => self.backdrop.next = Some(None),
            None => {}
        }
    }

    fn finish_crossfade(&mut self) {
        if let Some(next) = self.backdrop.next.take()
            && let Some(old) = std::mem::replace(&mut self.backdrop.current, next)
        {
            unsafe { self.gl.delete_texture(old) };
        }
        self.backdrop.t = 0.0;
    }

    /// Avança upload e crossfade; devolve se ainda há o que animar.
    pub fn step_wallpaper(&mut self, dt: f32) -> bool {
        if let Some(up) = &mut self.backdrop.upload {
            let stride = self.width as usize * 3;
            let rows = UPLOAD_ROWS_PER_FRAME.min(up.pixels.len() / stride - up.row);
            unsafe {
                self.gl.active_texture(glow::TEXTURE0);
                self.gl.bind_texture(glow::TEXTURE_2D, Some(up.texture));
                self.gl.tex_sub_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    0,
                    up.row as i32,
                    self.width,
                    rows as i32,
                    glow::RGB,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&up.pixels[up.row * stride..(up.row + rows) * stride])),
                );
            }
            up.row += rows;
            if up.row * stride >= up.pixels.len() {
                self.backdrop.next = self.backdrop.upload.take().map(|u| Some(u.texture));
            }
            return true;
        }
        if self.backdrop.next.is_some() {
            self.backdrop.t += dt / 0.9;
            if self.backdrop.t >= 1.0 {
                self.finish_crossfade();
            }
            return true;
        }
        false
    }

    // ---------------------------------------------------------------- quads

    pub fn begin(&mut self) {
        self.vertices.clear();
        self.segments.clear();
        self.segments.push(Segment { clip: None, first_quad: 0 });
    }

    pub fn clip(&mut self, clip: Option<Rect>) {
        self.segments.push(Segment { clip, first_quad: self.vertices.len() / 4 });
    }

    /// Coordenadas físicas.
    #[allow(clippy::too_many_arguments)]
    fn quad(&mut self, r: Rect, uv: [f32; 4], half: [f32; 2], shape: [f32; 3], fill: Color, border: Color) {
        if self.vertices.len() / 4 >= MAX_QUADS {
            return;
        }
        let pack = |c: Color| c.map(|k| (k.clamp(0.0, 1.0) * 255.0 + 0.5) as u8);
        let (fill, border) = (pack(fill), pack(border));
        for (i, j) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (fx, fy) = (i as f32, j as f32);
            self.vertices.push(Vertex {
                pos: [r.x + r.w * fx, r.y + r.h * fy],
                uv: [uv[0] + (uv[2] - uv[0]) * fx, uv[1] + (uv[3] - uv[1]) * fy],
                local: [r.w * (fx - 0.5), r.h * (fy - 0.5)],
                half,
                shape,
                fill,
                border,
            });
        }
    }

    fn physical(&self, r: Rect) -> Rect {
        let s = self.scale;
        Rect::new(r.x * s, r.y * s, r.w * s, r.h * s)
    }

    pub fn rect(&mut self, r: Rect, radius: f32, fill: Color) {
        self.bordered(r, radius, fill, 0.0, [0.0; 4]);
    }

    pub fn bordered(&mut self, r: Rect, radius: f32, fill: Color, border: f32, border_color: Color) {
        let s = self.scale;
        let p = self.physical(r);
        let radius = (radius * s).min(p.w / 2.0).min(p.h / 2.0);
        let white = 2.0 / ATLAS_SIZE as f32;
        // Uma folga de 1px para o antialiasing da borda externa.
        self.quad(p.expand(1.0), [white; 4], [p.w / 2.0, p.h / 2.0], [radius, border * s, 0.5], fill, border_color);
    }

    /// Sombra/brilho: o mesmo SDF com a borda bem suavizada.
    pub fn shadow(&mut self, r: Rect, radius: f32, blur: f32, color: Color) {
        let s = self.scale;
        let p = self.physical(r);
        let white = 2.0 / ATLAS_SIZE as f32;
        let blur = blur * s;
        let radius = (radius * s + blur).min(p.w / 2.0).min(p.h / 2.0);
        self.quad(p.expand(blur), [white; 4], [p.w / 2.0, p.h / 2.0], [radius, 0.0, blur], color, [0.0; 4]);
    }

    /// Brilho em volta de `r`, sem cobrir o interior.
    pub fn glow(&mut self, r: Rect, radius: f32, blur: f32, color: Color) {
        let s = self.scale;
        let p = self.physical(r);
        let white = 2.0 / ATLAS_SIZE as f32;
        let radius = (radius * s).min(p.w / 2.0).min(p.h / 2.0);
        self.quad(p.expand(blur * s), [white; 4], [p.w / 2.0, p.h / 2.0], [radius, -1.0, blur * s], color, [0.0; 4]);
    }

    fn textured(&mut self, p: Rect, slot: Slot, radius: f32, tint: Color) {
        let k = 1.0 / ATLAS_SIZE as f32;
        let uv = [slot.x as f32 * k, slot.y as f32 * k, (slot.x + slot.w) as f32 * k, (slot.y + slot.h) as f32 * k];
        self.quad(p, uv, [p.w / 2.0, p.h / 2.0], [radius, 0.0, 0.5], tint, [0.0; 4]);
    }

    /// Ícone de app, `ICON_SIZE`² RGBA pré-multiplicado.
    pub fn icon(&mut self, key: &str, pixels: &Rc<[u8]>, r: Rect, radius: f32, opacity: f32) {
        let key = Key::Icon(key.to_string());
        let slot = match self.atlas.slots.get(&key) {
            Some(slot) => *slot,
            None => {
                let slot = self.atlas.insert(&self.gl, ICON_SIZE, ICON_SIZE, pixels).map(|slot| GlyphSlot {
                    slot,
                    dx: 0.0,
                    dy: 0.0,
                });
                self.atlas.slots.insert(key, slot);
                slot
            }
        };
        if let Some(g) = slot {
            let p = self.physical(r);
            self.textured(p, g.slot, radius * self.scale, [1.0, 1.0, 1.0, opacity]);
        }
    }

    /// Esquece o ícone, para que uma versão recarregada seja enviada de novo.
    pub fn forget_icon(&mut self, key: &str) {
        self.atlas.slots.remove(&Key::Icon(key.to_string()));
    }

    /// Símbolo SVG monocromático, tingido com `color`.
    pub fn symbol(&mut self, svg: &'static str, r: Rect, color: Color) {
        let size = (r.w * self.scale).round().max(1.0) as u32;
        let slot = match self.atlas.slots.get(&Key::Symbol(svg, size)) {
            Some(slot) => *slot,
            None => {
                let slot = crate::icons::rasterize_svg(svg.as_bytes(), size)
                    .and_then(|px| self.atlas.insert(&self.gl, size as usize, size as usize, &px))
                    .map(|slot| GlyphSlot { slot, dx: 0.0, dy: 0.0 });
                self.atlas.slots.insert(Key::Symbol(svg, size), slot);
                slot
            }
        };
        if let Some(g) = slot {
            let mut p = self.physical(r);
            (p.x, p.y) = (p.x.round(), p.y.round());
            self.textured(p, g.slot, 0.0, color);
        }
    }

    // ---------------------------------------------------------------- texto

    fn advance(&self, weight: Weight, size: f32, c: char) -> (GlyphId, f32) {
        let (id, em) = self.fonts[weight as usize].advance(c);
        (id, em * size)
    }

    pub fn text_width(&self, style: &TextStyle, text: &str) -> f32 {
        text.chars().map(|c| self.advance(style.weight, style.size, c).1).sum()
    }

    fn glyph(&mut self, weight: Weight, id: GlyphId, size: f32) -> Option<GlyphSlot> {
        // Quartos de pixel bastam para distinguir os tamanhos usados.
        let key = Key::Glyph(weight, id, (size * 4.0).round() as u32);
        if let Some(slot) = self.atlas.slots.get(&key) {
            return *slot;
        }
        let Face { font, upem, .. } = &self.fonts[weight as usize];
        let scale = PxScale::from(size * font.height_unscaled() / upem);
        let slot = font.outline_glyph(id.with_scale(scale)).and_then(|outline| {
            let b = outline.px_bounds();
            let (w, h) = (b.width() as usize, b.height() as usize);
            let mut pixels = vec![0u8; w * h * 4];
            outline.draw(|x, y, cover| {
                let i = (y as usize * w + x as usize) * 4;
                if let Some(px) = pixels.get_mut(i..i + 4) {
                    px.fill((cover.min(1.0) * 255.0) as u8);
                }
            });
            let slot = self.atlas.insert(&self.gl, w, h, &pixels)?;
            Some(GlyphSlot { slot, dx: b.min.x, dy: b.min.y })
        });
        self.atlas.slots.insert(key, slot);
        slot
    }

    /// Desenha a partir da linha de base. `zoom` amplia os glifos já rasterizados (animação de foco).
    pub fn text(&mut self, x: f32, baseline: f32, style: &TextStyle, zoom: f32, text: &str) {
        let s = self.scale;
        let (mut x, mut y) = (x * s, baseline * s);
        if zoom == 1.0 {
            (x, y) = (x.round(), y.round());
        }
        for c in text.chars() {
            let (id, advance) = self.advance(style.weight, style.size * s, c);
            if let Some(g) = self.glyph(style.weight, id, style.size * s) {
                let gx = x + g.dx * zoom;
                let gx = if zoom == 1.0 { gx.round() } else { gx };
                let p = Rect::new(gx, y + g.dy * zoom, g.slot.w as f32 * zoom, g.slot.h as f32 * zoom);
                self.textured(p, g.slot, 0.0, style.color);
            }
            x += advance * zoom;
        }
    }

    /// Centraliza verticalmente pela altura das maiúsculas.
    pub fn text_mid(&mut self, x: f32, cy: f32, style: &TextStyle, text: &str) {
        self.text(x, cy + style.size * 0.36, style, 1.0, text);
    }

    pub fn text_center(&mut self, cx: f32, cy: f32, style: &TextStyle, zoom: f32, text: &str) {
        let w = self.text_width(style, text) * zoom;
        self.text(cx - w / 2.0, cy + style.size * 0.36 * zoom, style, zoom, text);
    }

    pub fn ellipsize(&self, style: &TextStyle, text: &str, max: f32) -> String {
        if self.text_width(style, text) <= max {
            return text.to_string();
        }
        let mut out = text.to_string();
        while out.pop().is_some() {
            let candidate = format!("{}…", out.trim_end());
            if self.text_width(style, &candidate) <= max {
                return candidate;
            }
        }
        String::new()
    }

    /// Quebra em até duas linhas, com reticências no excedente.
    pub fn wrap2(&self, style: &TextStyle, text: &str, max: f32) -> Vec<String> {
        if self.text_width(style, text) <= max {
            return vec![text.to_string()];
        }
        let mut first = String::new();
        let mut rest = text.trim();
        while let Some(word) = rest.split_whitespace().next() {
            let candidate = if first.is_empty() { word.to_string() } else { format!("{first} {word}") };
            if self.text_width(style, &candidate) > max {
                break;
            }
            first = candidate;
            rest = rest[word.len()..].trim_start();
        }
        if first.is_empty() {
            return vec![self.ellipsize(style, text, max)];
        }
        vec![first, self.ellipsize(style, rest, max)]
    }

    // ---------------------------------------------------------------- envio

    /// Desenha fundo + interface. Devolve `true` se o atlas lotou: ele foi esvaziado e o quadro
    /// precisa ser montado outra vez.
    pub fn end(&mut self) -> bool {
        let gl = &self.gl;
        let view_h = self.height;
        unsafe {
            gl.viewport(0, 0, self.width, view_h);
            gl.disable(glow::SCISSOR_TEST);
            gl.disable(glow::BLEND);

            let bg = &self.backdrop;
            gl.use_program(Some(bg.program));
            let t = bg.t.clamp(0.0, 1.0);
            gl.uniform_1_f32(bg.u_mix.as_ref(), if bg.next.is_some() { t * t * (3.0 - 2.0 * t) } else { 0.0 });
            let current = bg.current.unwrap_or(bg.fallback);
            gl.active_texture(glow::TEXTURE1);
            gl.bind_texture(glow::TEXTURE_2D, Some(bg.next.flatten().unwrap_or(bg.fallback)));
            gl.active_texture(glow::TEXTURE0);
            gl.bind_texture(glow::TEXTURE_2D, Some(current));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.quad_vbo));
            for i in 0..UI_ATTRIBS.len() as u32 {
                gl.disable_vertex_attrib_array(i);
            }
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 0, 0);
            gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);

            gl.enable(glow::BLEND);
            gl.use_program(Some(self.program));
            gl.uniform_2_f32(self.u_view.as_ref(), self.width as f32, view_h as f32);
            gl.bind_texture(glow::TEXTURE_2D, Some(self.atlas.texture));
            gl.bind_buffer(glow::ELEMENT_ARRAY_BUFFER, Some(self.ibo));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            // SAFETY: `Vertex` é repr(C), só f32/u8 e sem padding (52 bytes).
            let bytes = std::slice::from_raw_parts(
                self.vertices.as_ptr().cast::<u8>(),
                std::mem::size_of_val(self.vertices.as_slice()),
            );
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            let stride = std::mem::size_of::<Vertex>() as i32;
            let mut offset = 0;
            for (i, n) in [2, 2, 2, 2, 3].into_iter().enumerate() {
                gl.enable_vertex_attrib_array(i as u32);
                gl.vertex_attrib_pointer_f32(i as u32, n, glow::FLOAT, false, stride, offset);
                offset += n * 4;
            }
            for i in [5, 6] {
                gl.enable_vertex_attrib_array(i);
                gl.vertex_attrib_pointer_f32(i, 4, glow::UNSIGNED_BYTE, true, stride, offset);
                offset += 4;
            }

            for (i, seg) in self.segments.iter().enumerate() {
                let end = self.segments.get(i + 1).map_or(self.vertices.len() / 4, |n| n.first_quad);
                if end == seg.first_quad {
                    continue;
                }
                match seg.clip {
                    Some(c) => {
                        let p = self.physical(c);
                        gl.enable(glow::SCISSOR_TEST);
                        gl.scissor(p.x as i32, view_h - p.bottom() as i32, p.w as i32, p.h as i32);
                    }
                    None => gl.disable(glow::SCISSOR_TEST),
                }
                let count = (end - seg.first_quad) * 6;
                gl.draw_elements(glow::TRIANGLES, count as i32, glow::UNSIGNED_SHORT, (seg.first_quad * 12) as i32);
            }
        }
        let overflow = self.atlas.full;
        if overflow {
            self.atlas.reset();
        }
        overflow
    }
}
