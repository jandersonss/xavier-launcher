//! Navegação espacial do controle remoto.

use crate::gfx::Rect;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Id {
    Brand,
    VolDown,
    Mute,
    VolUp,
    Brightness,
    ScreenOff,
    NextBg,
    Settings,
    Shortcut(usize),
    AddShortcut,
    App(usize),
    /// Fecha a janela aberta.
    Close,
    NameInput,
    SubtitleInput,
    SaveIdentity,
    Accent(usize),
    Category(usize),
    Interval(usize),
    UrlInput,
    ApplyUrl,
    ClearUrl,
    EditShortcuts,
    AutoShortcuts,
    TvSettings,
    RefreshApps,
    Reset,
    Pick(usize),
    OpenRunning(usize),
    CloseRunning(usize),
    CloseAll,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Dir {
    Left,
    Right,
    Up,
    Down,
}

/// Área focável do último quadro montado.
#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub id: Id,
    pub rect: Rect,
    /// Dentro da região rolável da tela atual.
    pub scrolls: bool,
}

/// Vizinho mais próximo na direção, com peso maior para o desalinhamento.
pub fn next(hits: &[Hit], from: Id, dir: Dir) -> Option<Id> {
    let current = hits.iter().find(|h| h.id == from)?;
    let score = |h: &Hit| {
        let (dx, dy) = (h.rect.cx() - current.rect.cx(), h.rect.cy() - current.rect.cy());
        let (along, across) = match dir {
            Dir::Left => (-dx, dy),
            Dir::Right => (dx, dy),
            Dir::Up => (-dy, dx),
            Dir::Down => (dy, dx),
        };
        (along > 4.0).then_some(along + across.abs() * 2.2)
    };
    let best = |same_region: bool| {
        hits.iter()
            .filter(|h| h.id != from && (h.scrolls == current.scrolls) == same_region)
            .filter(|h| match dir {
                // Na horizontal só vale quem está na mesma linha.
                Dir::Left | Dir::Right => (h.rect.cy() - current.rect.cy()).abs() < h.rect.h.max(current.rect.h) / 2.0,
                _ => true,
            })
            .filter_map(|h| Some((score(h)?, h.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .map(|(_, id)| id)
    };
    // Itens rolados para trás do topo não podem perder para os botões fixos, e vice-versa.
    best(true).or_else(|| best(false))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hit(id: Id, x: f32, y: f32, scrolls: bool) -> Hit {
        Hit { id, rect: Rect::new(x, y, 100.0, 100.0), scrolls }
    }

    #[test]
    fn grid_moves() {
        let hits = [
            hit(Id::Mute, 200.0, 0.0, false),
            hit(Id::App(0), 0.0, 200.0, true),
            hit(Id::App(1), 110.0, 200.0, true),
            hit(Id::App(2), 0.0, 310.0, true),
        ];
        assert_eq!(next(&hits, Id::App(0), Dir::Right), Some(Id::App(1)));
        assert_eq!(next(&hits, Id::App(1), Dir::Right), None);
        assert_eq!(next(&hits, Id::App(1), Dir::Down), Some(Id::App(2)));
        assert_eq!(next(&hits, Id::App(1), Dir::Up), Some(Id::Mute));
        assert_eq!(next(&hits, Id::Mute, Dir::Down), Some(Id::App(1)));
    }

    #[test]
    fn scrolled_rows_win_over_fixed_header() {
        // A linha 0 rolou para trás do cabeçalho; subir da linha 1 deve ir para ela.
        let hits =
            [hit(Id::Mute, 0.0, 40.0, false), hit(Id::App(0), 0.0, -60.0, true), hit(Id::App(1), 0.0, 130.0, true)];
        assert_eq!(next(&hits, Id::App(1), Dir::Up), Some(Id::App(0)));
    }
}
