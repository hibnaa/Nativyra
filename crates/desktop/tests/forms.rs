//! The forms example without a window, at every usual scale and theme.
#[allow(dead_code)]
#[path = "../examples/forms.rs"]
mod example;
use example::Forms;
use nativyra::*;

/// Controls without children, which must not cover each other.
fn leaves(ui: &Ui, id: Id, found: &mut Vec<Id>) {
    let children: Vec<Id> = ui.children(id).collect();
    if children.is_empty() {
        found.push(id);
    }
    for child in children {
        leaves(ui, child, found);
    }
}

#[test]
fn nothing_overlaps_at_any_scale() {
    let mut text = Text::default();
    for scale in [1., 1.25, 1.5, 1.75, 2.] {
        let mut ui = Ui::default();
        let Forms { page, groups, .. } = Forms::new(&mut ui, Some(0));
        let (w, h) = (620. * scale, 640. * scale);
        let v = Viewport::new(w as u32, h as u32, scale).unwrap();
        ui.layout(&mut text, v);
        assert!(!ui.layout(&mut text, v), "settled at {scale}");
        assert!(ui.bounds(groups).unwrap().h > 300.);
        let mut found = Vec::new();
        leaves(&ui, page, &mut found);
        assert!(found.len() > 25, "{}", found.len());
        let bounds: Vec<Rect> = found.iter().map(|&id| ui.bounds(id).unwrap()).collect();
        for (i, a) in bounds.iter().enumerate() {
            let window = v.bounds();
            assert!(
                a.x >= 0. && a.x + a.w <= window.w + 0.01,
                "{a:?} at {scale}"
            );
            assert!(
                a.y >= 0. && a.y + a.h <= window.h + 0.01,
                "{a:?} at {scale}"
            );
            for b in &bounds[..i] {
                let apart = a.x + a.w <= b.x + 0.01
                    || b.x + b.w <= a.x + 0.01
                    || a.y + a.h <= b.y + 0.01
                    || b.y + b.h <= a.y + 0.01;
                assert!(apart, "{a:?} covers {b:?} at {scale}");
            }
        }
    }
}
