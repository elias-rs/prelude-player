//! Listas da interface. As linhas são montadas só quando aparecem na tela,
//! então uma biblioteca com milhares de músicas custa o mesmo que uma pequena.

use crate::ui::{GroupRow, TrackRow};
use auralis_core::scan::CoverCache;
use auralis_core::{format_time, Accent, Library, Rgb, Track, TrackId};
use image::{imageops, RgbImage};
use slint::{Color, Image, Model, ModelNotify, ModelTracker, Rgba8Pixel, SharedPixelBuffer};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::rc::Rc;

pub fn color(c: Rgb) -> Color {
    Color::from_rgb_u8(c.0, c.1, c.2)
}

/// Biblioteca + arquivos avulsos abertos de fora dela.
pub struct Catalog {
    pub library: Library,
    pub loose: HashMap<TrackId, Track>,
}

impl Catalog {
    pub fn get(&self, id: TrackId) -> Option<&Track> {
        self.library.get(id).or_else(|| self.loose.get(&id))
    }
}

/// Miniaturas em memória, com limite: as menos usadas saem.
pub struct Thumbs {
    covers: CoverCache,
    items: RefCell<HashMap<String, Stored>>,
    clock: Cell<u64>,
    radius: Cell<f32>,
}

struct Stored {
    image: Option<Image>,
    used: u64,
    bytes: usize,
}

const MAX_BYTES: usize = 24 << 20;
/// Lado das capas na grade de álbuns e playlists.
const CARD: u32 = 184;

impl Thumbs {
    pub fn new(covers: CoverCache) -> Self {
        Self { covers, items: RefCell::default(), clock: Cell::new(0), radius: Cell::new(0.24) }
    }

    fn get(&self, key: &str) -> Option<Image> {
        self.cached(key, || Some(rounded(&open(&self.covers.thumb(key))?, self.radius.get())))
    }

    /// Capa ou mosaico, no tamanho de uma linha.
    pub fn small(&self, keys: &[String]) -> Option<Image> {
        match keys {
            [] => None,
            [one] => self.get(one),
            many => self.cached(&many.join("|"), || {
                Some(rounded(&mosaic(many.iter().map(|k| self.covers.thumb(k)), 112)?, self.radius.get()))
            }),
        }
    }

    /// Capa ou mosaico, no tamanho da grade.
    fn card(&self, keys: &[String]) -> Option<Image> {
        self.cached(&format!("grade:{}", keys.join("|")), || {
            let art = mosaic(keys.iter().map(|k| self.covers.full(k)), CARD)?;
            Some(rounded(&art, self.radius.get() / 2.0))
        })
    }

    fn cached(&self, key: &str, make: impl FnOnce() -> Option<Image>) -> Option<Image> {
        let now = self.clock.get() + 1;
        self.clock.set(now);
        let mut items = self.items.borrow_mut();
        if let Some(found) = items.get_mut(key) {
            found.used = now;
            return found.image.clone();
        }
        if items.values().map(|s| s.bytes).sum::<usize>() > MAX_BYTES {
            let mut uses: Vec<u64> = items.values().map(|s| s.used).collect();
            uses.sort_unstable();
            let limit = uses[uses.len() / 2];
            items.retain(|_, s| s.used > limit);
        }
        let image = make();
        let bytes = image.as_ref().map_or(64, |i| (i.size().width * i.size().height * 4) as usize);
        items.insert(key.to_owned(), Stored { image: image.clone(), used: now, bytes });
        image
    }

    /// Canto das miniaturas, como parte da largura. Devolve se mudou.
    pub fn set_radius(&self, radius: f32) -> bool {
        let changed = self.radius.replace(radius) != radius;
        if changed {
            self.clear();
        }
        changed
    }

    pub fn clear(&self) {
        self.items.borrow_mut().clear();
    }
}

fn open(path: &Path) -> Option<RgbImage> {
    Some(image::open(path).ok()?.into_rgb8())
}

/// Até quatro capas juntas num quadrado. Com uma, é ela mesma; com duas ou três,
/// as que sobram ficam mais altas ou mais largas, sem deixar buraco.
fn mosaic(paths: impl Iterator<Item = PathBuf>, side: u32) -> Option<RgbImage> {
    let arts: Vec<RgbImage> = paths.filter_map(|p| open(&p)).take(4).collect();
    let half = side / 2;
    let rest = side - half;
    let cells: &[(u32, u32, u32, u32)] = match arts.len() {
        0 => return None,
        1 => &[(0, 0, side, side)],
        2 => &[(0, 0, half, side), (half, 0, rest, side)],
        3 => &[(0, 0, half, half), (half, 0, rest, half), (0, half, side, rest)],
        _ => &[(0, 0, half, half), (half, 0, rest, half), (0, half, half, rest), (half, half, rest, rest)],
    };
    let mut out = RgbImage::new(side, side);
    for (art, &(x, y, w, h)) in arts.iter().zip(cells) {
        // recorta o centro na proporção da célula
        let scale = (art.width() as f32 / w as f32).min(art.height() as f32 / h as f32);
        let (cw, ch) = (((w as f32 * scale) as u32).max(1), ((h as f32 * scale) as u32).max(1));
        let crop = imageops::crop_imm(art, (art.width() - cw) / 2, (art.height() - ch) / 2, cw, ch);
        let cell = imageops::resize(&*crop, w, h, imageops::FilterType::Triangle);
        imageops::replace(&mut out, &cell, x.into(), y.into());
    }
    Some(out)
}

/// Aplica uma transparência calculada ponto a ponto (0 a 1).
fn masked(img: &RgbImage, alpha: impl Fn(f32, f32) -> f32) -> Image {
    let (w, h) = img.dimensions();
    let mut buffer = SharedPixelBuffer::<Rgba8Pixel>::new(w, h);
    for ((x, y, px), out) in img.enumerate_pixels().zip(buffer.make_mut_slice()) {
        let alpha = alpha(x as f32 + 0.5, y as f32 + 0.5).clamp(0.0, 1.0);
        let c = |v: u8| (f32::from(v) * alpha) as u8;
        *out = Rgba8Pixel { r: c(px[0]), g: c(px[1]), b: c(px[2]), a: (alpha * 255.0) as u8 };
    }
    Image::from_rgba8_premultiplied(buffer)
}

/// Cantos arredondados e suavizados.
fn rounded(img: &RgbImage, radius: f32) -> Image {
    let half = (img.width() as f32 / 2.0, img.height() as f32 / 2.0);
    let r = radius * img.width() as f32;
    masked(img, |x, y| {
        // distância até a borda de um retângulo arredondado
        let dx = ((x - half.0).abs() - (half.0 - r)).max(0.0);
        let dy = ((y - half.1).abs() - (half.1 - r)).max(0.0);
        r - dx.hypot(dy) + 0.5
    })
}

/// A capa inteira do alto de um álbum ou playlist, com as bordas nítidas, e o
/// desfoque dela para o fundo. Feito uma vez só.
pub fn hero(covers: &CoverCache, keys: &[String]) -> Option<(Image, Image)> {
    let art = mosaic(keys.iter().map(|k| covers.full(k)), 640)?;
    let small = imageops::blur(&imageops::resize(&art, 48, 48, imageops::FilterType::Triangle), 4.0);
    let foot = |y: f32| if y < 0.58 { 1.0 } else if y < 0.78 { 1.0 - (y - 0.58) * 2.0 } else { 0.6 * (1.0 - y) / 0.22 };
    Some((masked(&art, |_, _| 1.0), masked(&small, |_, y| 0.85 * foot(y / 48.0))))
}

pub struct TrackModel {
    catalog: Rc<RefCell<Catalog>>,
    thumbs: Rc<Thumbs>,
    ids: RefCell<Vec<TrackId>>,
    current: Cell<Current>,
    /// Lugar de cada linha no bloco do seu álbum; só no visual Clássico.
    blocks: RefCell<Vec<(i32, i32)>>,
    grouped: Cell<bool>,
    /// Músicas marcadas na tela "Adicionar músicas".
    marks: RefCell<HashSet<TrackId>>,
    notify: ModelNotify,
}

/// Como saber qual linha está tocando.
#[derive(Clone, Copy, PartialEq)]
pub enum Current {
    None,
    Track(TrackId),
    /// Na fila a mesma música pode aparecer duas vezes: vale a posição.
    Row(usize),
}

impl TrackModel {
    pub fn new(catalog: Rc<RefCell<Catalog>>, thumbs: Rc<Thumbs>) -> Rc<Self> {
        Rc::new(Self {
            catalog,
            thumbs,
            ids: RefCell::default(),
            current: Cell::new(Current::None),
            blocks: RefCell::default(),
            grouped: Cell::new(false),
            marks: RefCell::default(),
            notify: ModelNotify::default(),
        })
    }

    pub fn set(&self, ids: Vec<TrackId>) {
        if *self.ids.borrow() == ids {
            return; // mantém a rolagem onde está
        }
        self.ids.replace(ids);
        self.arrange();
        self.notify.reset();
    }

    pub fn group_by_album(&self, on: bool) {
        if self.grouped.replace(on) != on {
            self.arrange();
            self.notify.reset();
        }
    }

    fn arrange(&self) {
        let mut blocks = self.blocks.borrow_mut();
        blocks.clear();
        if self.grouped.get() {
            let (ids, catalog) = (self.ids.borrow(), self.catalog.borrow());
            for block in ids.chunk_by(|a, b| catalog.get(*a).map(|t| &t.album) == catalog.get(*b).map(|t| &t.album)) {
                blocks.extend((0..block.len()).map(|i| (i as i32, block.len() as i32)));
            }
        }
    }

    /// Tira a linha de um lugar e põe em outro, avisando só as que mudaram.
    pub fn shift(&self, from: usize, to: usize) {
        {
            let mut ids = self.ids.borrow_mut();
            if from >= ids.len() || to >= ids.len() || from == to {
                return;
            }
            let id = ids.remove(from);
            ids.insert(to, id);
        }
        for row in from.min(to)..=from.max(to) {
            self.notify.row_changed(row);
        }
    }

    pub fn remove(&self, row: usize) {
        if row < self.row_count() {
            self.ids.borrow_mut().remove(row);
            self.notify.row_removed(row, 1);
        }
    }

    pub fn mark(&self, marks: HashSet<TrackId>) {
        self.marks.replace(marks);
        self.notify.reset();
    }

    /// Marca ou desmarca; devolve se ficou marcada.
    pub fn toggle_mark(&self, id: TrackId) -> bool {
        let on = {
            let mut marks = self.marks.borrow_mut();
            marks.insert(id) || !marks.remove(&id)
        };
        self.refresh(Current::Track(id));
        on
    }

    pub fn ids(&self) -> Vec<TrackId> {
        self.ids.borrow().clone()
    }

    pub fn id(&self, row: usize) -> Option<TrackId> {
        self.ids.borrow().get(row).copied()
    }

    pub fn set_current(&self, current: Current) {
        let old = self.current.replace(current);
        if old != current {
            self.refresh(old);
            self.refresh(current);
        }
    }

    pub fn refresh(&self, which: Current) {
        let rows: Vec<usize> = match which {
            Current::None => return,
            Current::Row(r) => vec![r],
            Current::Track(id) => {
                self.ids.borrow().iter().enumerate().filter(|(_, t)| **t == id).map(|(i, _)| i).collect()
            }
        };
        for row in rows.into_iter().filter(|r| *r < self.row_count()) {
            self.notify.row_changed(row);
        }
    }

    /// As capas mudaram, mas as linhas continuam no lugar: não mexe na rolagem.
    pub fn refresh_covers(&self) {
        for row in 0..self.row_count() {
            self.notify.row_changed(row);
        }
    }

    pub fn refresh_all(&self) {
        self.arrange();
        self.notify.reset();
    }
}

impl Model for TrackModel {
    type Data = TrackRow;

    fn row_count(&self) -> usize {
        self.ids.borrow().len()
    }

    fn row_data(&self, row: usize) -> Option<TrackRow> {
        let id = self.id(row)?;
        let catalog = self.catalog.borrow();
        let Some(t) = catalog.get(id) else {
            return Some(TrackRow::default());
        };
        let (index, count) = self.blocks.borrow().get(row).copied().unwrap_or((0, 1));
        // No Clássico as primeiras linhas desenham juntas a capa do álbum: tem de ser a mesma.
        let face = row.checked_sub(index as usize).and_then(|r| self.id(r)).and_then(|id| catalog.get(id)).unwrap_or(t);
        let cover = face.cover.as_deref().and_then(|k| self.thumbs.get(k));
        Some(TrackRow {
            year: t.year.filter(|y| *y > 0).map(|y| y.to_string()).unwrap_or_default().into(),
            index,
            count,
            included: self.marks.borrow().contains(&id),
            title: (&t.title).into(),
            artist: (&t.artist).into(),
            album: (&t.album).into(),
            duration: format_time(t.duration_ms).into(),
            favorite: catalog.library.is_favorite(id),
            current: match self.current.get() {
                Current::None => false,
                Current::Track(c) => c == id,
                Current::Row(r) => r == row,
            },
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            accent: color(t.accent.main),
            accent2: color(t.accent.second),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// Álbum, pasta ou playlist.
#[derive(Clone, PartialEq)]
pub struct GroupEntry {
    pub name: String,
    /// Artista, caminho da pasta ou número de músicas.
    pub info: String,
    pub included: bool,
    /// Uma capa, ou até quatro para o mosaico.
    pub covers: Vec<String>,
    /// Cores de quem não tem capa.
    pub accent: Accent,
}

pub struct GroupModel {
    thumbs: Rc<Thumbs>,
    rows: RefCell<Vec<GroupEntry>>,
    /// Aparece em grade, com capas grandes.
    grid: Cell<bool>,
    notify: ModelNotify,
}

impl GroupModel {
    pub fn new(thumbs: Rc<Thumbs>) -> Rc<Self> {
        Rc::new(Self { thumbs, rows: RefCell::default(), grid: Cell::new(false), notify: ModelNotify::default() })
    }

    pub fn set(&self, rows: Vec<GroupEntry>, grid: bool) {
        if self.grid.replace(grid) == grid && *self.rows.borrow() == rows {
            return;
        }
        self.rows.replace(rows);
        self.notify.reset();
    }
}

impl Model for GroupModel {
    type Data = GroupRow;

    fn row_count(&self) -> usize {
        self.rows.borrow().len()
    }

    fn row_data(&self, row: usize) -> Option<GroupRow> {
        let rows = self.rows.borrow();
        let g = rows.get(row)?;
        let cover = if self.grid.get() { self.thumbs.card(&g.covers) } else { self.thumbs.small(&g.covers) };
        Some(GroupRow {
            name: (&g.name).into(),
            count: (&g.info).into(),
            included: g.included,
            has_cover: cover.is_some(),
            cover: cover.unwrap_or_default(),
            accent: color(g.accent.main),
            accent2: color(g.accent.second),
        })
    }

    fn model_tracker(&self) -> &dyn ModelTracker {
        &self.notify
    }
}

/// "25 min" ou "1 h 5 min".
pub fn length_text(ms: u64) -> String {
    let minutes = (ms + 30_000) / 60_000;
    match (minutes / 60, minutes % 60) {
        (0, m) => format!("{} min", m.max(1)),
        (h, 0) => format!("{h} h"),
        (h, m) => format!("{h} h {m} min"),
    }
}

pub fn count_text(n: usize) -> String {
    if n == 0 { "Vazia".into() } else { count_of(n, "música", "músicas") }
}

pub fn count_of(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_read_naturally() {
        assert_eq!([20_000, 25 * 60_000, 3_600_000, 65 * 60_000].map(length_text), ["1 min", "25 min", "1 h", "1 h 5 min"]);
    }

    #[test]
    fn mosaic_fills_the_square_with_any_number_of_covers() {
        let dir = std::env::temp_dir().join(format!("prelude-mosaico-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let paths: Vec<PathBuf> = (0..5u8)
            .map(|i| {
                let path = dir.join(format!("{i}.png"));
                RgbImage::from_pixel(8, 8, image::Rgb([50 + i * 40; 3])).save(&path).unwrap();
                path
            })
            .collect();
        for n in 1..=5 {
            let art = mosaic(paths[..n].iter().cloned(), 101).unwrap();
            assert!(art.pixels().all(|p| p[0] >= 49), "buraco com {n} capas");
        }
        assert!(mosaic(std::iter::once(dir.join("falta.jpg")), 10).is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
}
