//! Enbate7's one-colour logo, as the menu bar icon has it: a sleeping
//! cat's head, in pixels. `app/enbate7/draw.swift` draws the same ones.

use rune::shape::{FillRule, Path};
use rune::{Color, Shape};

/// The cat's head (`#`), his nose and mouth (`b`) and his shut eyes (`e`).
const PIXELS: [&str; 16] = [
    ".##..........##.",
    ".###........###.",
    ".####......####.",
    ".#..########..#.",
    ".#............#.",
    "#..............#",
    "#..............#",
    "#..eee....eee..#",
    "#..............#",
    "#......bb......#",
    "#...b..bb..b...#",
    "#....bb..bb....#",
    ".#............#.",
    ".##..........##.",
    "...##########...",
    "................",
];
/// What each of the three steps draws.
const STEPS: [u8; 3] = [b'#', b'b', b'e'];

/// The pixels of `step` as one path in a 16-unit square, joined into runs so no
/// seam shows between them.
fn pixels(step: u8) -> Path {
    let mut d = String::new();
    for (y, row) in PIXELS.iter().enumerate() {
        let mut x = 0;
        for run in row.as_bytes().chunk_by(|a, b| a == b) {
            let end = x + run.len();
            if run[0] == step {
                d += &format!("M{x} {y}L{end} {y}L{end} {}L{x} {}Z", y + 1, y + 1);
            }
            x = end;
        }
    }
    Path::from_svg(&d)
}

/// The logo in `ink`, `size` points across with `pad` around, built in three steps:
/// his head, his nose and mouth, then his eyes. `stage` gives each step's scale and
/// how far it has appeared.
pub(super) fn logo(size: f32, pad: f32, stage: impl Fn(usize) -> (f32, f32), ink: Color) -> Shape {
    let mut shape = Shape::new();
    for (i, step) in STEPS.into_iter().enumerate() {
        let (scale, shown) = stage(i);
        if shown <= 0.0 {
            continue;
        }
        let mut path = pixels(step);
        for point in path.subpaths.iter_mut().flat_map(|part| &mut part.points) {
            *point = point.map(|at| pad + size * (0.5 + (at / 16.0 - 0.5) * scale));
        }
        shape = shape.fill_path_with(&path, FillRule::NonZero, ink.alpha(shown));
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The pixels are written twice, in Swift for the icons and here.
    #[test]
    fn the_icons_and_the_window_draw_the_same_logo() {
        let swift = include_str!("../../../app/enbate7/draw.swift");
        assert!(swift.contains(&PIXELS.join("\n")));
    }

    #[test]
    fn every_pixel_belongs_to_a_step() {
        for row in PIXELS {
            assert_eq!(row.len(), PIXELS.len());
            assert!(
                row.bytes()
                    .all(|pixel| pixel == b'.' || STEPS.contains(&pixel))
            );
        }
        assert!(STEPS.iter().all(|step| !pixels(*step).subpaths.is_empty()));
    }
}
