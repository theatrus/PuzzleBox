use crate::Options;
use fontdue::Font;
use fontdue::layout::{CoordinateSystem, Layout, TextStyle};
use std::path::Path;

pub enum Mark {
    Text(Raster),
    Ajk,
    Aa,
}

pub struct Raster {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

pub struct Markings {
    ends: Vec<Option<Mark>>,
    pub inside: Option<Mark>,
    pub sides: Vec<Option<Mark>>,
}

impl Markings {
    pub fn new(o: &Options) -> Result<Self, String> {
        let general = if o.text_inside.is_some() || o.text_side.is_some() {
            Some(font(o.text_font.as_deref())?)
        } else {
            None
        };
        let ends = if let Some(labels) = &o.text_end {
            let font = font(o.text_font_end.as_deref().or(o.text_font.as_deref()))?;
            marks(&font, labels)?
        } else {
            vec![]
        };
        let inside = match (&general, &o.text_inside) {
            (Some(font), Some(label)) => raster(font, label)?.map(Mark::Text),
            _ => None,
        };
        let sides = match (&general, &o.text_side) {
            (Some(font), Some(labels)) => marks(font, labels)?,
            _ => vec![],
        };
        Ok(Self {
            ends,
            inside,
            sides,
        })
    }

    pub fn end(&self, outer_index: usize) -> Option<&Mark> {
        self.ends.get(outer_index)?.as_ref()
    }

    pub fn floor(&self, o: &Options, outermost: bool) -> Option<(&Mark, f64)> {
        if outermost && o.ajk_logo {
            Some((&Mark::Ajk, o.logo_depth))
        } else if outermost && o.aa_logo {
            Some((&Mark::Aa, o.logo_depth))
        } else {
            self.inside.as_ref().map(|mark| (mark, o.text_depth))
        }
    }
}

fn font(path: Option<&Path>) -> Result<Font, String> {
    let known = [
        "/System/Library/Fonts/Supplemental/Arial.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation2/LiberationSans-Regular.ttf",
        "C:/Windows/Fonts/arial.ttf",
    ];
    let path = path
        .or_else(|| known.iter().map(Path::new).find(|p| p.is_file()))
        .ok_or("no default font found; pass the path to a font with --text-font")?;
    let bytes = std::fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Font::from_bytes(bytes, Default::default()).map_err(|e| format!("{}: {e}", path.display()))
}

fn marks(font: &Font, labels: &str) -> Result<Vec<Option<Mark>>, String> {
    labels
        .split('\\')
        .map(|label| Ok(raster(font, label)?.map(Mark::Text)))
        .collect()
}

fn raster(font: &Font, label: &str) -> Result<Option<Raster>, String> {
    if label.chars().count() > 128 {
        return Err("each engraving label is limited to 128 characters".into());
    }
    if label.trim().is_empty() {
        return Ok(None);
    }
    let mut layout = Layout::new(CoordinateSystem::PositiveYDown);
    layout.append(&[font], &TextStyle::new(label, 96.0, 0));
    let glyphs = layout.glyphs();
    let min_x = glyphs.iter().map(|g| g.x as i32).min().unwrap_or(0);
    let min_y = glyphs.iter().map(|g| g.y as i32).min().unwrap_or(0);
    let width = glyphs
        .iter()
        .map(|g| (g.x as i32 - min_x) as usize + g.width)
        .max()
        .unwrap_or(0);
    let height = glyphs
        .iter()
        .map(|g| (g.y as i32 - min_y) as usize + g.height)
        .max()
        .unwrap_or(0);
    if width == 0 || height == 0 {
        return Ok(None);
    }
    let mut alpha = vec![0; width * height];
    for glyph in glyphs {
        let (_, pixels) = font.rasterize_config(glyph.key);
        let x = (glyph.x as i32 - min_x) as usize;
        let y = (glyph.y as i32 - min_y) as usize;
        for j in 0..glyph.height {
            for i in 0..glyph.width {
                let index = (y + j) * width + x + i;
                alpha[index] = alpha[index].max(pixels[j * glyph.width + i]);
            }
        }
    }
    Ok(Some(Raster {
        width,
        height,
        alpha,
    }))
}

impl Mark {
    pub fn relief(&self, x: f64, y: f64, width: f64, height: f64, bevel: bool) -> f64 {
        let sample = |x, y| self.sample(x, y, width, height);
        let center = sample(x, y);
        if !bevel {
            return center;
        }
        let radius = 0.18;
        center * 0.5
            + (sample(x - radius, y)
                + sample(x + radius, y)
                + sample(x, y - radius)
                + sample(x, y + radius))
                * 0.125
    }

    pub fn sample(&self, x: f64, y: f64, width: f64, height: f64) -> f64 {
        match self {
            Self::Text(raster) => {
                let scale = (width / raster.width as f64).min(height / raster.height as f64);
                let px = x / scale + raster.width as f64 / 2.0 - 0.5;
                let py = -y / scale + raster.height as f64 / 2.0 - 0.5;
                let ix = px.floor() as isize;
                let iy = py.floor() as isize;
                let tx = px - ix as f64;
                let ty = py - iy as f64;
                let pixel = |x: isize, y: isize| {
                    if x >= 0
                        && y >= 0
                        && (x as usize) < raster.width
                        && (y as usize) < raster.height
                    {
                        f64::from(raster.alpha[y as usize * raster.width + x as usize]) / 255.0
                    } else {
                        0.0
                    }
                };
                let row = |y| pixel(ix, y) * (1.0 - tx) + pixel(ix + 1, y) * tx;
                row(iy) * (1.0 - ty) + row(iy + 1) * ty
            }
            Self::Ajk => {
                // RevK's AJK stencil: the diagonal, spine, K, crossbar and hook.
                let scale = width.min(height) / 25.0;
                let [x, y] = [x / scale, y / scale];
                let segments = [
                    [[-10.0, -7.0], [0.0, 7.0]],
                    [[0.0, 7.0], [0.0, -7.0]],
                    [[0.0, 0.0], [6.0, 7.0]],
                    [[0.0, 0.0], [6.0, -7.0]],
                    [[0.0, 0.0], [-5.0, 0.0]],
                ];
                let line = segments
                    .into_iter()
                    .map(|[mut a, mut b]| {
                        a[0] -= x;
                        b[0] -= x;
                        crate::maze::distance(y, [a, b])
                    })
                    .fold(f64::INFINITY, f64::min);
                let hook = if y <= -7.0 {
                    ((x + 2.5).hypot(y + 7.0) - 2.5).abs()
                } else {
                    f64::INFINITY
                };
                ((0.7 - line.min(hook)) * 2.5).clamp(0.0, 1.0)
            }
            Self::Aa => {
                // Andrews & Arnold Ltd's original paired ring stencil.
                let scale = width.min(height) / 100.0;
                let [x, y] = [x.abs() / scale, y / scale];
                let r = x.hypot(y);
                let annulus = (x - 24.0).hypot(y);
                let bar = (x - 1.5)
                    .min(9.0 - x)
                    .min(22.0 - y)
                    .min(y + 22.0 - (x - 1.5) * 3.5 / 7.5);
                (50.0 - r)
                    .min(
                        (r - 46.0)
                            .max((annulus - 15.0).min(22.5 - annulus))
                            .max(bar),
                    )
                    .clamp(0.0, 1.0)
            }
        }
    }
}
