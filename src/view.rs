//! Montagem das telas. Cada quadro redesenha tudo a partir do estado e devolve as áreas focáveis.
//! Coordenadas no espaço de projeto (1920 de largura).

use crate::app::{App, Field, Screen, Scroll};
use crate::config::{ACCENTS, BG_INTERVALS, MAX_SHORTCUTS};
use crate::gfx::{Color, DESIGN_WIDTH, Gfx, Rect, TextStyle, Weight, fade, mix, rgb, rgba};
use crate::icons;
use crate::nav::{Hit, Id};
use crate::system::AppInfo;
use crate::wallpaper::CATEGORIES;
use Weight::{Bold, Regular, SemiBold};

const TEXT: Color = rgb(0xf8fafc);
const MUTED: Color = rgb(0x94a3b8);
const DANGER: Color = rgb(0xf87171);
const OK_GREEN: Color = rgb(0x34d399);
const ON_ACCENT: Color = rgb(0x06101c);
const SURFACE: Color = rgba(0x0f1420, 0.78);
const LINE: Color = rgba(0xffffff, 0.14);
const PAD_X: f32 = 64.0;
const CONTENT_W: f32 = DESIGN_WIDTH - 2.0 * PAD_X;

const fn style(size: f32, weight: Weight, color: Color) -> TextStyle {
    TextStyle { size, weight, color }
}

pub struct Clock {
    pub time: String,
    pub date: String,
}

struct Ui<'a> {
    g: &'a mut Gfx,
    app: &'a App,
    accent: Color,
    hits: Vec<Hit>,
}

#[derive(Clone, Copy, PartialEq)]
enum Button {
    Normal,
    Active,
    Primary,
    Danger,
}

struct Tile<'a> {
    id: Id,
    rect: Rect,
    app: &'a AppInfo,
    icon: f32,
    title: f32,
    selected: bool,
}

pub fn draw(app: &mut App, g: &mut Gfx, clock: &Clock) {
    g.begin();
    let mut home = std::mem::take(&mut app.home_scroll);
    let mut modal = std::mem::take(&mut app.modal_scroll);
    let accent = app.settings.accent().color;
    let mut ui = Ui { g, app, accent, hits: vec![] };
    ui.home(&mut home, clock);
    if app.screen != Screen::Home {
        // Só a janela aberta recebe foco e ponteiro.
        ui.hits.clear();
        let full = Rect::new(0.0, 0.0, DESIGN_WIDTH, ui.g.design_height());
        ui.g.rect(full, 0.0, rgba(0x04060c, 0.82));
        match app.screen {
            Screen::Settings => ui.settings(),
            Screen::Picker => ui.picker(&mut modal),
            Screen::Running => ui.running(&mut modal),
            Screen::Home => {}
        }
    }
    ui.toast();
    let hits = ui.hits;
    app.hits = hits;
    app.home_scroll = home;
    app.modal_scroll = modal;
}

fn hex(css: &str) -> Option<Color> {
    let digits = css.trim().strip_prefix('#')?;
    let value = u32::from_str_radix(digits, 16).ok()?;
    match digits.len() {
        6 => Some(rgb(value)),
        3 => {
            let (r, g, b) = (value >> 8 & 15, value >> 4 & 15, value & 15);
            Some(rgb((r * 17) << 16 | (g * 17) << 8 | (b * 17)))
        }
        _ => None,
    }
}

impl Ui<'_> {
    fn focusable(&mut self, id: Id, rect: Rect, scrolls: bool) -> f32 {
        self.hits.push(Hit { id, rect, scrolls });
        self.app.focus_level(id)
    }

    /// Anel, brilho e sombra do item focado.
    fn focus_ring(&mut self, r: Rect, radius: f32, f: f32) {
        self.g.glow(r, radius, 30.0, rgba(0x000000, 0.6 * f));
        self.g.glow(r, radius, 22.0, fade(self.accent, 0.6 * f));
        self.g.bordered(r.expand(3.0), radius + 3.0, [0.0; 4], 3.0, fade(self.accent, f));
    }

    fn shadowed_text(&mut self, x: f32, cy: f32, st: &TextStyle, text: &str) {
        self.g.text_mid(x, cy + 2.0, &TextStyle { color: rgba(0x000000, 0.5), ..*st }, text);
        self.g.text_mid(x, cy, st, text);
    }

    // ------------------------------------------------------------ tela inicial

    fn home(&mut self, scroll: &mut Scroll, clock: &Clock) {
        let h = self.g.design_height();
        self.top_bar(clock);

        let view = Rect::new(0.0, 118.0, DESIGN_WIDTH, h - 118.0 - 74.0);
        let top = view.y + 18.0 - scroll.pos;
        self.g.clip(Some(view));

        let title = style(22.0, Bold, TEXT);
        let meta = style(14.0, Regular, MUTED);
        self.shadowed_text(PAD_X, top + 14.0, &title, "Acesso Rápido");
        let caption = self.app.wallpaper_caption();
        let w = self.g.text_width(&meta, &caption);
        self.shadowed_text(DESIGN_WIDTH - PAD_X - w, top + 14.0, &meta, &caption);

        let row_y = top + 41.0;
        let shortcuts = self.app.shortcuts();
        let cell = |cols: f32, gap: f32, i: usize| {
            let w = (CONTENT_W - gap * (cols - 1.0)) / cols;
            (PAD_X + (w + gap) * i as f32, w)
        };
        let mut tiles: Vec<Tile> = shortcuts
            .iter()
            .enumerate()
            .map(|(i, app)| {
                let (x, w) = cell(MAX_SHORTCUTS as f32, 18.0, i);
                Tile {
                    id: Id::Shortcut(i),
                    rect: Rect::new(x, row_y, w, 194.0),
                    app,
                    icon: 116.0,
                    title: 19.0,
                    selected: false,
                }
            })
            .collect();
        if shortcuts.len() < MAX_SHORTCUTS {
            let (x, w) = cell(MAX_SHORTCUTS as f32, 18.0, shortcuts.len());
            self.add_tile(Rect::new(x, row_y, w, 194.0));
        }

        let apps_y = row_y + 194.0 + 30.0;
        self.shadowed_text(PAD_X, apps_y + 14.0, &title, "Apps Instalados");
        let n = self.app.apps.len();
        let count = format!("{n} app{}", if n == 1 { "" } else { "s" });
        let w = self.g.text_width(&meta, &count);
        self.shadowed_text(DESIGN_WIDTH - PAD_X - w, apps_y + 14.0, &meta, &count);

        let grid_y = apps_y + 41.0;
        const COLS: usize = 8;
        let (tile_h, gap) = (174.0, 16.0);
        for (i, app) in self.app.apps.iter().enumerate() {
            let (x, w) = cell(COLS as f32, gap, i % COLS);
            let y = grid_y + (i / COLS) as f32 * (tile_h + gap);
            tiles.push(Tile {
                id: Id::App(i),
                rect: Rect::new(x, y, w, tile_h),
                app,
                icon: 100.0,
                title: 17.0,
                selected: false,
            });
        }
        let mut bottom = grid_y + n.div_ceil(COLS) as f32 * (tile_h + gap);
        if n == 0 {
            let message = if self.app.apps_error {
                "Não foi possível listar os apps instalados via Luna Service."
            } else if self.app.apps_loaded {
                "Nenhum app instalado encontrado."
            } else {
                "Carregando apps..."
            };
            self.notice(Rect::new(PAD_X, grid_y, CONTENT_W, 76.0), message);
            bottom = grid_y + 76.0;
        }
        self.tiles(&tiles, view);
        self.g.clip(None);
        scroll.max = (bottom + 12.0 + scroll.pos - view.bottom()).max(0.0);
        scroll.view = Some(view);

        self.bottom_bar(h);
    }

    fn top_bar(&mut self, clock: &Clock) {
        const CY: f32 = 70.0;
        let app = self.app;
        // Identificação da TV
        let name = style(20.0, Bold, TEXT);
        let sub = style(13.0, Regular, MUTED);
        let tv_name = self.g.ellipsize(&name, &app.settings.tv_name, 420.0);
        let subtitle = self.g.ellipsize(&sub, &app.settings.tv_subtitle, 420.0);
        let w = 60.0 + self.g.text_width(&name, &tv_name).max(self.g.text_width(&sub, &subtitle));
        let pill = Rect::new(PAD_X, CY - 30.0, w, 60.0);
        let f = self.focusable(Id::Brand, pill, false);
        let r = pill.scaled(1.0 + 0.05 * f, &pill);
        if f > 0.0 {
            self.focus_ring(r, 32.0, f);
        }
        self.g.bordered(r, 32.0, mix(SURFACE, rgba(0x182032, 0.92), f), 1.0, LINE);
        let dot = Rect::new(PAD_X + 18.0, CY - 6.0, 12.0, 12.0);
        self.g.shadow(dot, 6.0, 9.0, fade(self.accent, 0.8));
        self.g.rect(dot, 6.0, self.accent);
        let offset = if subtitle.is_empty() { 0.0 } else { 9.0 };
        self.g.text_mid(PAD_X + 42.0, CY - offset, &name, &tv_name);
        self.g.text_mid(PAD_X + 42.0, CY + 13.0, &sub, &subtitle);

        // Rede
        let net = style(14.0, Regular, MUTED);
        let label = self.g.ellipsize(&net, &app.net_label, 300.0);
        let nw = self.g.text_width(&net, &label) + 48.0;
        let net_pill = Rect::new(pill.right() + 16.0, CY - 19.0, nw, 38.0);
        self.g.bordered(net_pill, 19.0, rgba(0x0f1420, 0.62), 1.0, rgba(0xffffff, 0.1));
        let color = if app.online { rgb(0x22c55e) } else { rgb(0xef4444) };
        self.g.rect(Rect::new(net_pill.x + 16.0, CY - 4.0, 8.0, 8.0), 4.0, color);
        self.g.text_mid(net_pill.x + 32.0, CY, &net, &label);

        // Relógio
        let time = style(40.0, Bold, TEXT);
        let date = style(15.0, Regular, MUTED);
        let right = DESIGN_WIDTH - PAD_X;
        let (tw, dw) = (self.g.text_width(&time, &clock.time), self.g.text_width(&date, &clock.date));
        self.shadowed_text(right - tw, CY - 10.0, &time, &clock.time);
        self.shadowed_text(right - dw, CY + 24.0, &date, &clock.date);

        // Controles rápidos, montados da direita para a esquerda a partir do relógio
        let volume = match (app.muted, app.volume) {
            (true, _) => "Mudo".to_string(),
            (_, v) if v < 0 => "–".to_string(),
            (_, v) => format!("{v}%"),
        };
        let brightness = format!("{}%", app.backlight);
        let sound = if app.muted { icons::MUTED } else { icons::VOLUME };
        let items: [Option<(Id, &'static str, &str)>; 8] = [
            Some((Id::VolDown, icons::VOL_DOWN, "")),
            Some((Id::Mute, sound, &volume)),
            Some((Id::VolUp, icons::VOL_UP, "")),
            None,
            Some((Id::Brightness, icons::BRIGHTNESS, &brightness)),
            Some((Id::ScreenOff, icons::POWER, "")),
            Some((Id::NextBg, icons::PICTURE, "")),
            Some((Id::Settings, icons::GEAR, "")),
        ];
        let label = style(15.0, SemiBold, TEXT);
        // Rótulos com largura fixa: a barra não muda de tamanho a cada passo de volume.
        let item_w = |item: &Option<(Id, &str, &str)>| match item {
            None => 13.0,
            Some((_, _, "")) => 42.0,
            Some(_) => 98.0,
        };
        let total: f32 = items.iter().map(|i| item_w(i) + 6.0).sum::<f32>() - 6.0 + 20.0;
        // Reserva a maior data possível, para a barra também não andar com o relógio.
        let mut x = right - self.g.text_width(&date, "Qua, 30 de Setembro").max(tw).max(dw) - 26.0 - total;
        self.g.bordered(Rect::new(x, CY - 28.0, total, 56.0), 28.0, SURFACE, 1.0, LINE);
        x += 10.0;
        for item in &items {
            let w = item_w(item);
            let Some((id, svg, text)) = item else {
                self.g.rect(Rect::new(x + 6.0, CY - 11.0, 1.0, 22.0), 0.0, LINE);
                x += w + 6.0;
                continue;
            };
            let muted = *id == Id::Mute && app.muted;
            let base = match (muted, text.is_empty()) {
                (true, _) => rgba(0xef4444, 0.16),
                (_, true) => rgba(0xffffff, 0.0),
                (_, false) => rgba(0xffffff, 0.06),
            };
            let color = if muted { DANGER } else { TEXT };
            let rect = Rect::new(x, CY - 21.0, w, 42.0);
            let f = self.focusable(*id, rect, false);
            let r = rect.scaled(1.0 + 0.08 * f, &rect);
            if f > 0.0 {
                self.focus_ring(r, 23.0, f);
            }
            self.g.rect(r, 23.0, mix(base, rgba(0x3a465c, 1.0), f));
            let icon_x = if text.is_empty() { rect.cx() - 10.0 } else { x + 14.0 };
            self.g.symbol(svg, Rect::new(icon_x, CY - 10.0, 20.0, 20.0), color);
            self.g.text_mid(x + 42.0, CY, &TextStyle { color, ..label }, text);
            x += w + 6.0;
        }
    }

    fn bottom_bar(&mut self, h: f32) {
        self.g.rect(Rect::new(PAD_X, h - 62.0, CONTENT_W, 1.0), 0.0, rgba(0xffffff, 0.08));
        let st = style(14.0, Regular, MUTED);
        let cy = h - 38.0;
        let mut x = PAD_X;
        for (color, text) in [
            (0xef4444, "Mudo"),
            (0x22c55e, "Trocar Fundo"),
            (0xeab308, "Recarregar Apps"),
            (0x3b82f6, "Personalizar"),
            (0xe2e8f0, "Voltar: Apps Abertos"),
        ] {
            self.g.rect(Rect::new(x, cy - 6.0, 12.0, 12.0), 6.0, rgb(color));
            self.g.text_mid(x + 20.0, cy, &st, text);
            x += 44.0 + self.g.text_width(&st, text);
        }
        let brand = concat!("Xavier Launcher v", env!("CARGO_PKG_VERSION"), " · webOS");
        let w = self.g.text_width(&st, brand);
        self.g.text_mid(DESIGN_WIDTH - PAD_X - w, cy, &st, brand);
    }

    // ------------------------------------------------------------ cartões

    fn tiles(&mut self, tiles: &[Tile], view: Rect) {
        // O focado cresce por cima dos vizinhos, então vai por último.
        let mut raised = vec![];
        for tile in tiles {
            let f = self.focusable(tile.id, tile.rect, true);
            if tile.rect.bottom() < view.y || tile.rect.y > view.bottom() {
                continue;
            }
            if f > 0.0 { raised.push((tile, f)) } else { self.tile(tile, 0.0) }
        }
        for (tile, f) in raised {
            self.tile(tile, f);
        }
    }

    fn tile(&mut self, t: &Tile, f: f32) {
        let zoom = 1.0 + 0.06 * f;
        let r = t.rect.scaled(zoom, &t.rect);
        if f > 0.0 {
            self.focus_ring(r, 20.0, f);
            self.g.rect(r, 20.0, rgba(0xffffff, 0.12 * f));
        }
        if t.selected {
            self.g.bordered(r, 20.0, fade(OK_GREEN, 0.1), 2.0, OK_GREEN);
        }
        let icon = Rect::new(t.rect.cx() - t.icon / 2.0, t.rect.y + 12.0, t.icon, t.icon).scaled(zoom, &t.rect);
        self.app_icon(t.app, icon, true);

        let st = style(t.title, SemiBold, TEXT);
        let line = t.title * 1.2;
        let mut y = t.rect.y + 12.0 + t.icon + 10.0 + line / 2.0;
        for text in self.g.wrap2(&st, &t.app.title, t.rect.w - 16.0) {
            let cy = t.rect.cy() + (y - t.rect.cy()) * zoom;
            let dark = TextStyle { color: rgba(0x000000, 0.6), ..st };
            self.g.text_center(t.rect.cx(), cy + 2.0, &dark, zoom, &text);
            self.g.text_center(t.rect.cx(), cy, &st, zoom, &text);
            y += line;
        }
        if t.selected {
            let badge = Rect::new(r.right() - 32.0, r.y + 8.0, 24.0, 24.0);
            self.g.rect(badge, 12.0, OK_GREEN);
            self.g.symbol(icons::CHECK, badge.expand(-4.0), ON_ACCENT);
        }
    }

    fn app_icon(&mut self, app: &AppInfo, r: Rect, shadow: bool) {
        let radius = r.w * 0.24;
        if shadow {
            self.g.shadow(Rect::new(r.x, r.y + 7.0, r.w, r.h), radius, 14.0, rgba(0x000000, 0.45));
        }
        let key = app.icon_key();
        if let Some(pixels) = self.app.icons.get(&key) {
            self.g.rect(r, radius, hex(&app.bg_color).unwrap_or(rgba(0xffffff, 0.08)));
            let inner = r.expand(-r.w * 0.035);
            self.g.icon(&key, pixels, inner, inner.w * 0.22, 1.0);
        } else {
            self.g.rect(r, radius, hex(&app.icon_color).unwrap_or(rgb(0x1e293b)));
            let initial: String = app.title.chars().next().unwrap_or('?').to_uppercase().collect();
            let color = if hex(&app.icon_color).is_some_and(|c| c[0] + c[1] + c[2] > 2.4) { ON_ACCENT } else { TEXT };
            self.g.text_center(r.cx(), r.cy(), &style((r.w * 0.4).round(), Bold, color), 1.0, &initial);
        }
    }

    fn add_tile(&mut self, rect: Rect) {
        let f = self.focusable(Id::AddShortcut, rect, true);
        let r = rect.scaled(1.0 + 0.06 * f, &rect);
        if f > 0.0 {
            self.focus_ring(r, 20.0, f);
        }
        let color = mix(MUTED, TEXT, f);
        self.g.bordered(r, 20.0, rgba(0xffffff, 0.03 + 0.09 * f), 2.0, rgba(0xffffff, 0.24));
        self.g.symbol(icons::PLUS, Rect::new(r.cx() - 20.0, r.cy() - 36.0, 40.0, 40.0), color);
        self.g.text_center(r.cx(), r.cy() + 28.0, &style(17.0, SemiBold, color), 1.0, "Adicionar app");
    }

    fn notice(&mut self, r: Rect, text: &str) {
        self.g.bordered(r, 14.0, rgba(0x0f1420, 0.68), 1.0, rgba(0xffffff, 0.18));
        self.g.text_center(r.cx(), r.cy(), &style(16.0, Regular, MUTED), 1.0, text);
    }

    // ------------------------------------------------------------ janelas

    /// Moldura centralizada com título e botão de fechar; devolve a área interna abaixo do cabeçalho.
    fn modal(&mut self, w: f32, h: f32, title: &str, subtitle: &str, close: &str) -> Rect {
        let card = Rect::new((DESIGN_WIDTH - w) / 2.0, ((self.g.design_height() - h) / 2.0).round(), w, h);
        self.g.shadow(Rect::new(card.x, card.y + 24.0, w, h), 22.0, 48.0, rgba(0x000000, 0.7));
        self.g.bordered(card, 22.0, rgb(0x101624), 1.0, rgba(0xffffff, 0.16));
        let inner = card.expand(-32.0);
        self.g.text_mid(inner.x, inner.y + 15.0, &style(26.0, Bold, TEXT), title);
        self.g.text_mid(inner.x, inner.y + 44.0, &style(14.0, Regular, MUTED), subtitle);
        if close.is_empty() {
            let rect = Rect::new(inner.right() - 42.0, inner.y, 42.0, 42.0);
            let f = self.focusable(Id::Close, rect, false);
            if f > 0.0 {
                self.focus_ring(rect, 21.0, f);
            }
            self.g.rect(rect, 21.0, rgba(0xffffff, 0.06 + 0.1 * f));
            self.g.symbol(icons::CLOSE, rect.expand(-11.0), TEXT);
        } else {
            let w = self.button_width(close);
            self.button(Id::Close, inner.right() - w, inner.y, close, Button::Primary, false);
        }
        Rect::new(inner.x, inner.y + 76.0, inner.w, inner.h - 76.0)
    }

    fn button_width(&self, text: &str) -> f32 {
        self.g.text_width(&style(16.0, SemiBold, TEXT), text).ceil() + 40.0
    }

    /// Devolve a largura ocupada.
    fn button(&mut self, id: Id, x: f32, y: f32, text: &str, kind: Button, scrolls: bool) -> f32 {
        let rect = Rect::new(x, y, self.button_width(text), 46.0);
        let f = self.focusable(id, rect, scrolls);
        let (fill, border, color) = match kind {
            Button::Normal => (rgba(0xffffff, 0.06), rgba(0xffffff, 0.12), TEXT),
            Button::Active => (fade(self.accent, 0.18), self.accent, self.accent),
            Button::Primary => (self.accent, self.accent, ON_ACCENT),
            Button::Danger => (rgba(0xffffff, 0.06), fade(DANGER, 0.5), DANGER),
        };
        self.control(rect, f, fill, border);
        self.g.text_center(rect.cx(), rect.cy(), &style(16.0, SemiBold, color), 1.0, text);
        rect.w
    }

    fn control(&mut self, rect: Rect, f: f32, fill: Color, border: Color) {
        if f > 0.0 {
            self.focus_ring(rect, 12.0, f);
            // Fundo opaco para o brilho do foco não vazar por baixo do botão translúcido.
            self.g.rect(rect, 12.0, rgba(0x182032, f));
        }
        self.g.bordered(rect, 12.0, fill, 1.0, border);
    }

    fn input(&mut self, id: Id, field: Field, rect: Rect, placeholder: &str) {
        let f = self.focusable(id, rect, false);
        let editing = self.app.editing == Some(field);
        self.control(rect, f, rgba(0x000000, 0.35), if editing { self.accent } else { rgba(0xffffff, 0.15) });
        let st = style(16.0, Regular, TEXT);
        let max = rect.w - 36.0;
        // Mostra o fim do texto, que é onde se digita.
        let mut text = self.app.drafts[field as usize].as_str();
        while self.g.text_width(&st, text) > max {
            text = &text[text.chars().next().map_or(0, char::len_utf8)..];
        }
        if text.is_empty() && !editing {
            self.g.text_mid(rect.x + 16.0, rect.cy(), &TextStyle { color: fade(MUTED, 0.7), ..st }, placeholder);
        }
        self.g.text_mid(rect.x + 16.0, rect.cy(), &st, text);
        if editing {
            let x = rect.x + 17.0 + self.g.text_width(&st, text);
            self.g.rect(Rect::new(x, rect.cy() - 11.0, 2.0, 22.0), 0.0, self.accent);
        }
    }

    fn settings(&mut self) {
        let s = &self.app.settings;
        const GROUP: f32 = 93.0;
        let area = self.modal(
            880.0,
            64.0 + 76.0 + 7.0 * GROUP - 20.0,
            "Personalização e Configurações",
            "As preferências são salvas localmente nesta TV",
            "",
        );
        let label = style(14.0, SemiBold, MUTED);
        let mut y = area.y;
        // Cada grupo: rótulo e uma linha de controles.
        let mut group = |ui: &mut Self, title: &str| {
            ui.g.text_mid(area.x, y + 8.0, &label, title);
            let row = y + 27.0;
            y += GROUP;
            row
        };

        let row = group(self, "IDENTIFICAÇÃO DA TV");
        let save = self.button_width("Salvar");
        let w = (area.w - save - 24.0) / 2.0;
        self.input(Id::NameInput, Field::Name, Rect::new(area.x, row, w, 46.0), "Nome (ex: TV Sala)");
        self.input(
            Id::SubtitleInput,
            Field::Subtitle,
            Rect::new(area.x + w + 12.0, row, w, 46.0),
            "Subtítulo (ex: Sala Principal)",
        );
        self.button(Id::SaveIdentity, area.right() - save, row, "Salvar", Button::Primary, false);

        let row = group(self, "COR DE DESTAQUE");
        let mut x = area.x;
        for (i, accent) in ACCENTS.iter().enumerate() {
            let st = style(15.0, SemiBold, TEXT);
            let rect = Rect::new(x, row, self.g.text_width(&st, accent.name).ceil() + 50.0, 46.0);
            let f = self.focusable(Id::Accent(i), rect, false);
            let active = accent.id == s.accent_id;
            let (fill, border) = if active { (0.14, 1.0) } else { (0.06, 0.12) };
            self.control(rect, f, rgba(0xffffff, fill), rgba(0xffffff, border));
            self.g.rect(Rect::new(x + 14.0, rect.cy() - 7.0, 14.0, 14.0), 7.0, accent.color);
            self.g.text_mid(x + 36.0, rect.cy(), &st, accent.name);
            x += rect.w + 10.0;
        }

        let kind = |active: bool| if active { Button::Active } else { Button::Normal };
        let row = group(self, "PAPEL DE PAREDE (INTERNET)");
        let categories = CATEGORIES.iter().enumerate();
        self.row(area.x, row, categories.map(|(i, c)| (Id::Category(i), c.name, kind(c.id == s.bg_category))));
        let row = group(self, "TROCA AUTOMÁTICA DE FUNDO");
        let intervals = BG_INTERVALS.iter().enumerate();
        self.row(area.x, row, intervals.map(|(i, (m, name))| (Id::Interval(i), *name, kind(*m == s.bg_interval_min))));

        let row = group(self, "URL DE FUNDO PERSONALIZADA (OPCIONAL)");
        let (apply, clear) = (self.button_width("Aplicar"), self.button_width("Limpar"));
        let w = area.w - apply - clear - 24.0;
        self.input(Id::UrlInput, Field::Url, Rect::new(area.x, row, w, 46.0), "https://exemplo.com/imagem-4k.jpg");
        self.button(Id::ApplyUrl, area.x + w + 12.0, row, "Aplicar", Button::Primary, false);
        self.button(Id::ClearUrl, area.right() - clear, row, "Limpar", Button::Normal, false);

        let row = group(self, "ACESSO RÁPIDO");
        self.row(
            area.x,
            row,
            [
                (Id::EditShortcuts, "Escolher Apps", Button::Primary),
                (Id::AutoShortcuts, "Sugestão Automática", kind(s.shortcut_ids.is_none())),
            ],
        );
        let row = group(self, "SISTEMA");
        self.row(
            area.x,
            row,
            [
                (Id::TvSettings, "Configurações webOS", Button::Normal),
                (Id::RefreshApps, "Recarregar Apps", Button::Normal),
                (Id::Reset, "Restaurar Padrões", Button::Normal),
            ],
        );
    }

    fn row<'t>(&mut self, mut x: f32, y: f32, items: impl IntoIterator<Item = (Id, &'t str, Button)>) {
        for (id, text, kind) in items {
            x += self.button(id, x, y, text, kind, false) + 12.0;
        }
    }

    fn picker(&mut self, scroll: &mut Scroll) {
        let app = self.app;
        let selected = app.shortcuts();
        let subtitle = format!("Escolha até {MAX_SHORTCUTS} apps instalados ({}/{MAX_SHORTCUTS})", selected.len());
        const COLS: usize = 6;
        let (tile_h, gap) = (160.0, 16.0);
        let content = app.apps.len().div_ceil(COLS).max(1) as f32 * (tile_h + gap) - gap;
        let h = (content + 64.0 + 76.0 + 36.0).min(self.g.design_height() * 0.88);
        let area = self.modal(1120.0, h, "Acesso Rápido", &subtitle, "Concluído");
        // Folga em volta para o anel de foco não ser cortado.
        let view = Rect::new(area.x - 28.0, area.y - 4.0, area.w + 56.0, area.h + 28.0);
        self.g.clip(Some(view));
        let top = area.y + 16.0 - scroll.pos;
        if app.apps.is_empty() {
            self.notice(Rect::new(area.x, top, area.w, 76.0), "Nenhum app instalado encontrado.");
        }
        let w = (area.w - gap * (COLS - 1) as f32) / COLS as f32;
        let tiles: Vec<Tile> = app
            .apps
            .iter()
            .enumerate()
            .map(|(i, a)| Tile {
                id: Id::Pick(i),
                rect: Rect::new(
                    area.x + (w + gap) * (i % COLS) as f32,
                    top + (i / COLS) as f32 * (tile_h + gap),
                    w,
                    tile_h,
                ),
                app: a,
                icon: 84.0,
                title: 16.0,
                selected: selected.iter().any(|s| s.id == a.id),
            })
            .collect();
        self.tiles(&tiles, view);
        self.g.clip(None);
        scroll.max = (content + 48.0 - view.h).max(0.0);
        scroll.view = Some(view);
    }

    fn running(&mut self, scroll: &mut Scroll) {
        let app = self.app;
        let items = app.running.as_deref().unwrap_or_default();
        let (row_h, gap) = (74.0, 10.0);
        let content = items.len().max(1) as f32 * (row_h + gap) - gap;
        let footer = if items.is_empty() { 0.0 } else { 70.0 };
        let h = (content + footer + 64.0 + 76.0 + 20.0).min(self.g.design_height() * 0.88);
        let area = self.modal(
            880.0,
            h,
            "Apps Abertos",
            "Abra um app ou feche-o para liberar memória · Voltar fecha esta janela",
            "",
        );
        let view = Rect::new(area.x - 28.0, area.y - 4.0, area.w + 56.0, area.h - footer + 12.0);
        let top = area.y + 10.0 - scroll.pos;
        if items.is_empty() {
            let message = if app.running.is_none() { "Carregando..." } else { "Nenhum app aberto no momento." };
            self.notice(Rect::new(area.x, top, area.w, row_h), message);
            return;
        }
        self.g.clip(Some(view));
        for (i, item) in items.iter().enumerate() {
            let r = Rect::new(area.x, top + i as f32 * (row_h + gap), area.w, row_h);
            self.g.bordered(r, 14.0, rgba(0xffffff, 0.05), 1.0, rgba(0xffffff, 0.1));
            let unknown = AppInfo {
                id: item.id.clone(),
                title: item.title.clone(),
                version: String::new(),
                icon: String::new(),
                icon_color: String::new(),
                bg_color: String::new(),
            };
            let info = app.find_app(&item.id).unwrap_or(&unknown);
            self.app_icon(info, Rect::new(r.x + 14.0, r.cy() - 26.0, 52.0, 52.0), false);
            let (open_w, close_w) = (self.button_width("Abrir"), self.button_width("Fechar"));
            let close_x = r.right() - 16.0 - close_w;
            let open_x = close_x - 10.0 - open_w;
            let st = style(19.0, SemiBold, TEXT);
            let title = self.g.ellipsize(&st, &info.title, open_x - r.x - 100.0);
            self.g.text_mid(r.x + 82.0, r.cy(), &st, &title);
            self.button(Id::OpenRunning(i), open_x, r.cy() - 23.0, "Abrir", Button::Normal, true);
            self.button(Id::CloseRunning(i), close_x, r.cy() - 23.0, "Fechar", Button::Danger, true);
        }
        self.g.clip(None);
        scroll.max = (content + 24.0 - view.h).max(0.0);
        scroll.view = Some(view);
        self.button(Id::CloseAll, area.x, area.bottom() - 46.0, "Fechar Todos", Button::Normal, false);
    }

    fn toast(&mut self) {
        let Some((text, _)) = &self.app.toast else { return };
        let k = self.app.toast_anim;
        let st = style(16.0, SemiBold, fade(TEXT, k));
        let w = self.g.text_width(&st, text) + 48.0;
        let y = self.g.design_height() - 72.0 - 46.0 + 16.0 * (1.0 - k);
        let r = Rect::new((DESIGN_WIDTH - w) / 2.0, y, w, 46.0);
        self.g.bordered(r, 23.0, rgba(0x0f172a, 0.94 * k), 1.0, fade(self.accent, k));
        self.g.text_center(r.cx(), r.cy(), &st, 1.0, text);
    }
}
