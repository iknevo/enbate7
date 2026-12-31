//! Oolha's one-colour logo, as the menu bar icon has it: a bald man with
//! glasses and a short beard. `app/oolha/draw.swift` draws the same paths.

use rune::shape::{FillRule, Path};
use rune::{Color, LineCap, Shape};

/// His head, in a 200-unit square.
const HEAD: &str = "M100 18C70 18 49 38 48 70C48 82 50 92 51 104C53 128 62 146 76 156\
    C84 161 92 163 100 163C108 163 116 161 124 156C138 146 147 128 149 104\
    C150 92 152 82 152 70C151 38 130 18 100 18Z";
/// His beard, and in it his smile.
const BEARD: &str = "M48.6 94C49 122 56 144 71 155.5C80 162.5 90 165.5 100 165.5\
    C110 165.5 120 162.5 129 155.5C144 144 151 122 151.4 94C149.5 106 148 117 143 125\
    C139 131 133 133 126 131C117 128 108 125 100 125C92 125 83 128 74 131\
    C67 133 61 131 57 125C52 117 50.5 106 48.6 94ZM88 139C95 142.5 105 142.5 112 139\
    C109 147 105 149 100 149C95 149 91 147 88 139Z";
/// Both lenses; a line joins them.
const GLASSES: &str = "M63 78L88 78C92 78 94 80 93 85C92 96 87 101 77 101C66 101 62 95 60 85\
    C59 80 60 78 63 78ZM137 78L112 78C108 78 106 80 107 85C108 96 113 101 123 101\
    C134 101 138 95 140 85C141 80 140 78 137 78Z";
/// The bridge's ends and the lines' widths.
const BRIDGE: [[f32; 2]; 2] = [[90.0, 83.0], [110.0, 83.0]];
const HEAD_LINE: f32 = 11.0;
const LENS_LINE: f32 = 5.0;
const BRIDGE_LINE: f32 = 10.0;
/// How much of the square he fills, and his middle.
const ZOOM: f32 = 1.18;
const MIDDLE: [f32; 2] = [100.0, 94.1];

/// Him in `ink`, `size` points across with `pad` around, built in three steps:
/// his head, his beard, then his glasses. `stage` gives each step's scale and
/// how far it has appeared.
pub(super) fn logo(size: f32, pad: f32, stage: impl Fn(usize) -> (f32, f32), ink: Color) -> Shape {
    let unit = ZOOM * size / 200.0;
    let place = |[x, y]: [f32; 2], scale: f32| {
        let centre = pad + size * 0.5;
        [
            centre + (x - MIDDLE[0]) * unit * scale,
            centre + (y - MIDDLE[1]) * unit * scale,
        ]
    };
    let path = |d: &str, scale: f32| {
        let mut path = Path::from_svg(d);
        for point in path.subpaths.iter_mut().flat_map(|part| &mut part.points) {
            *point = place(*point, scale);
        }
        path
    };
    let outline = |mut shape: Shape, path: Path, width: f32, color: Color| {
        for part in path.subpaths {
            shape = shape.stroke_with(part.points, true, width * unit, LineCap::Round, color);
        }
        shape
    };

    let mut shape = Shape::new();
    let (scale, shown) = stage(0);
    if shown > 0.0 {
        shape = outline(shape, path(HEAD, scale), HEAD_LINE, ink.alpha(shown));
    }
    let (scale, shown) = stage(1);
    if shown > 0.0 {
        shape = shape.fill_path_with(&path(BEARD, scale), FillRule::EvenOdd, ink.alpha(shown));
    }
    let (scale, shown) = stage(2);
    if shown > 0.0 {
        let (glasses, color) = (path(GLASSES, scale), ink.alpha(shown));
        shape = outline(shape.fill_path(&glasses, color), glasses, LENS_LINE, color);
        let bridge = BRIDGE.map(|end| place(end, scale)).to_vec();
        shape = shape.stroke_with(bridge, false, BRIDGE_LINE * unit, LineCap::Round, color);
    }
    shape
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The paths are written twice, in Swift for the icons and here.
    #[test]
    fn the_icons_and_the_window_draw_the_same_man() {
        let swift = include_str!("../../../app/oolha/draw.swift");
        let written = |name: &str| {
            let start = format!("let {name} = \"");
            let rest = &swift[swift.find(&start).expect("a path") + start.len()..];
            rest[..rest.find('"').expect("its end")].to_owned()
        };
        assert_eq!(HEAD, written("skull"));
        assert_eq!(BEARD, written("beard") + &written("markSmile"));
        assert!(GLASSES.starts_with(&written("markLens")));
    }

    #[test]
    fn every_path_is_read_and_closed() {
        for (d, parts) in [(HEAD, 1), (BEARD, 2), (GLASSES, 2)] {
            let path = Path::from_svg(d);
            assert_eq!(path.subpaths.len(), parts);
            assert!(path.subpaths.iter().all(|part| part.closed));
        }
    }
}
