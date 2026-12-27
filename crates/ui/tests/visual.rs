//! Compares drawn controls with a picture in the repository, so that a change
//! of their look is never an accident. Fonts differ between machines and have
//! tests of their own, so nothing here has text.
//!
//! After an intended change run with `NATIVYRA_BLESS=1` and look at the
//! difference before committing it. The GPU has to match the software
//! renderer, which the tests of `nativyra-render` check.
use nativyra_ui::*;
use std::path::{Path, PathBuf};

const WIDTH: u32 = 312;
const HEIGHT: u32 = 256;

fn controls(ui: &mut Ui) {
    let page = ui.group(Rect::default());
    let ids = ui.build(page, |b| {
        b.row(|b| {
            b.checkbox("", true);
            b.checkbox("", false);
            b.checkbox("", Check::Mixed);
            b.switch("", true);
            b.switch("", false).disabled();
        });
        b.radio_group("", ["", ""], Some(1));
        b.slider("", 0. ..=10., 1., 3.);
        b.progress("", Some(0.7));
        b.row(|b| {
            let plain = b.button("").width(40.).id();
            let accent = b.button("").accent().width(40.).id();
            b.button("").width(40.).disabled();
            let decorated = b.button("").width(60.).id();
            (plain, accent, decorated)
        })
    });
    let look = Look {
        radius: Some(6.),
        border: Some((2., Paint::ACCENT)),
        gradient: Some(Gradient {
            from: Paint(Ink::Accent, 255),
            to: Paint(Ink::Secondary, 255),
            vertical: true,
        }),
        shadow: Some(Shadow {
            offset: (2., 3.),
            blur: 6.,
            paint: Paint(Ink::Rgb(0), 160),
        }),
    };
    ui.set_look(ids.2, look);
    ui.set_pieces(
        ids.0,
        vec![
            Piece::Polygon {
                points: vec![(6., 24.), (20., 5.), (34., 24.)],
                paint: Paint::ACCENT,
            },
            Piece::Line {
                from: (4., 4.),
                to: (36., 28.),
                width: 1.5,
                paint: Paint::TEXT,
            },
        ],
    );
}
fn draw() -> Vec<u32> {
    let mut all = Vec::new();
    for (theme, scale) in [(Theme::DARK, 1.), (Theme::LIGHT, 1.25)] {
        let mut ui = Ui::default();
        ui.theme = theme;
        controls(&mut ui);
        let v = Viewport::new(WIDTH, HEIGHT, scale).unwrap();
        let mut text = Text::default();
        ui.layout(&mut text, v);
        ui.input(Input::Tab { reverse: false });
        let mut pixels = vec![0; (WIDTH * HEIGHT) as usize];
        let scene = ui.scene(v, &mut text);
        scene.paint(&mut pixels, scene.bounds()).unwrap();
        all.extend(pixels);
    }
    all
}
/// An uncompressed bitmap, which every viewer opens. The width is a multiple
/// of four, so rows need no padding.
fn bitmap(pixels: &[u32]) -> Vec<u8> {
    let height = pixels.len() as u32 / WIDTH;
    let size = WIDTH * height * 3;
    let mut out = b"BM".to_vec();
    for v in [
        54 + size,
        0,
        54,
        40,
        WIDTH,
        height,
        1 | 24 << 16,
        0,
        size,
        0,
        0,
        0,
        0,
    ] {
        out.extend(v.to_le_bytes());
    }
    for row in pixels.rchunks(WIDTH as usize) {
        out.extend(row.iter().flat_map(|p| p.to_le_bytes().into_iter().take(3)));
    }
    out
}

#[test]
fn controls_look_as_before() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/visual/controls.bmp");
    let now = bitmap(&draw());
    if std::env::var_os("NATIVYRA_BLESS").is_some() {
        return std::fs::write(path, now).unwrap();
    }
    let wanted = std::fs::read(path).unwrap();
    assert_eq!(wanted.len(), now.len(), "size of the picture");
    // Rounding differs a little between processors.
    let wrong = |(a, b): &(&u8, &u8)| a.abs_diff(**b) > 2;
    let count = wanted.iter().zip(&now).filter(wrong).count();
    if count > 0 {
        let actual = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("controls.bmp");
        std::fs::write(&actual, now).unwrap();
        panic!("{count} values differ, see {}", actual.display());
    }
}
