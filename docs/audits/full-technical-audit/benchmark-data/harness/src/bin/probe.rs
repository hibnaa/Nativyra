//! Correctness probes and seeded fuzzing against the public API. Reports, never asserts.
use nativyra_audit::*;
use nativyra_core::{Rect, Viewport};
use nativyra_layout::{Axis, Flow, Grid, Stack, Track, visible_rows};
use nativyra_render::{Scene, Text, rgb};
use nativyra_ui::*;
use std::panic::{AssertUnwindSafe, catch_unwind};

fn say(name: &str, ok: bool, detail: impl std::fmt::Display) {
    println!("{},{name},{detail}", if ok { "OK" } else { "DEFECT" });
}

/// Mirrors the desktop software path: persistent buffer, damage union, age one.
struct Host {
    ui: Ui,
    text: Text,
    px: Vec<u32>,
    v: Viewport,
}
impl Host {
    fn frame(&mut self) -> usize {
        let scene = self.ui.scene(self.v, &mut self.text);
        if let Some(d) = self.ui.take_damage(self.v) {
            scene.paint(&mut self.px, d).unwrap();
        }
        let mut full = vec![0; self.px.len()];
        scene.paint(&mut full, scene.bounds()).unwrap();
        let bad = self.px.iter().zip(&full).filter(|(a, b)| a != b).count();
        self.px = full;
        bad
    }
}
fn stale_hover_on_modal() {
    let v = Viewport::new(300, 200, 1.).unwrap();
    let mut h = Host { ui: Ui::default(), text: Text::default(), px: vec![0; 60_000], v };
    let b = h.ui.button("Row", Style::Normal);
    h.ui.set_bounds(b, Rect::new(0., 0., 300., 40.));
    h.frame();
    h.ui.input(Input::Move(10., 10.));
    h.frame();
    let mut menu = Menu::default();
    // Opened from the keyboard while the pointer rests on a control.
    menu.open(&mut h.ui, &[MenuItem::new("Copy")], (150., 100.), 120., v.bounds());
    h.ui.input(Input::Move(10., 10.));
    let bad = h.frame();
    say("modal_open_leaves_stale_hover_pixels", bad == 0, format!("{bad} stale pixels under damage painting"));
}
fn fuzz_damage(seeds: u64) {
    let v = Viewport::new(240, 160, 1.25).unwrap();
    let mut text = Some(Text::default());
    let mut failures = std::collections::BTreeMap::<&str, u32>::new();
    let (mut frames, mut panics) = (0u32, 0);
    for seed in 1..=seeds {
        let mut r = Rng(seed * 0x9E37_79B9_7F4A_7C15);
        let mut h = Host { ui: Ui::default(), text: text.take().unwrap_or_default(), px: vec![0; 240 * 160], v };
        let mut ids: Vec<Id> = Vec::new();
        let mut menu = Menu::default();
        h.frame();
        let run = catch_unwind(AssertUnwindSafe(|| {
            for _ in 0..60 {
                let rect = Rect::new(r.range(-20., 170.), r.range(-20., 110.), r.range(0., 90.), r.range(0., 50.));
                let id = (!ids.is_empty()).then(|| ids[r.below(ids.len())]);
                let op = match (r.below(19), id) {
                    (0, _) | (_, None) => {
                        let id = match r.below(4) {
                            0 => h.ui.label("Label", 14., Align::Start),
                            1 => h.ui.group(rect),
                            2 => h.ui.text_input("text").unwrap(),
                            _ => h.ui.button("Btn", [Style::Normal, Style::Flat, Style::Accent][r.below(3)]),
                        };
                        h.ui.set_bounds(id, rect);
                        ids.push(id);
                        "create"
                    }
                    (1 | 2 | 3, _) => { h.ui.input(Input::Move(r.range(0., 190.), r.range(0., 128.))); "move" }
                    (4, _) => { h.ui.input(Input::Down); "down" }
                    (5, _) => { h.ui.input(Input::Up); "up" }
                    (6, Some(i)) => { h.ui.set_bounds(i, rect); "set_bounds" }
                    (7, Some(i)) => { h.ui.set_text(i, ["a", "longer text", ""][r.below(3)]); "set_text" }
                    (8, Some(i)) => { let e = r.below(2) == 0; h.ui.set_enabled(i, e); "set_enabled" }
                    (9, Some(i)) => { let p = ids[r.below(ids.len())]; h.ui.set_parent(i, Some(p)); "set_parent" }
                    (10, Some(i)) => { h.ui.remove(i); ids.retain(|&x| h.ui.resolve(x.raw()).is_some()); "remove" }
                    (11, Some(i)) => { let on = r.below(2) == 0; h.ui.set_modal(on.then_some(i)); "set_modal" }
                    (12, _) => { let reverse = r.below(2) == 0; h.ui.input(Input::Tab { reverse }); "tab" }
                    (13, Some(i)) => { h.ui.set_tokens(i, Tokens { surface: Some(r.next() as u32 & 0xffffff), ..Default::default() }); "tokens" }
                    (14, _) => { h.ui.edit([Edit::Insert("x"), Edit::Left, Edit::SelectAll, Edit::Backspace, Edit::Preedit("ab", None)].into_iter().nth(r.below(5)).unwrap(), false); "edit" }
                    (15, _) => { menu.open(&mut h.ui, &[MenuItem::new("A"), MenuItem::new("B")], (rect.x, rect.y), 80., v.bounds()); "menu_open" }
                    (16, _) => { menu.close(&mut h.ui); "menu_close" }
                    (17, _) => { h.ui.input(Input::Leave); "leave" }
                    (_, Some(i)) => { h.ui.set_style(i, [Style::Normal, Style::Flat][r.below(2)]); "set_style" }
                };
                frames += 1;
                if h.frame() > 0 {
                    *failures.entry(op).or_default() += 1;
                }
                h.ui.semantics(v, "");
            }
        }));
        panics += run.is_err() as u32;
        text = Some(h.text);
    }
    say("fuzz_incremental_equals_full", failures.is_empty(), format!("frames={frames} mismatching ops={failures:?}").replace(',', ";"));
    say("fuzz_ui_operations_no_panic", panics == 0, format!("{seeds} seeds x 60 ops; panics={panics}"));
}
fn fuzz_layout() {
    let mut r = Rng(42);
    let (mut bad_sum, mut panics, mut over) = (0, 0, 0);
    let mut s = Stack::default();
    for _ in 0..200_000 {
        let n = r.below(12);
        let tracks: Vec<_> = (0..n).map(|_| {
            let min = r.range(0., 60.);
            let max = if r.below(3) == 0 { f32::INFINITY } else { min + r.range(0., 80.) };
            Track::new(min, max, r.below(4) as f32).unwrap()
        }).collect();
        let (w, gap) = (r.range(1., 900.), r.range(0., 9.));
        let Ok(rects) = catch_unwind(AssertUnwindSafe(|| s.arrange(Rect::new(3., 4., w, 20.), Axis::Horizontal, gap, &tracks).to_vec())) else { panics += 1; s = Stack::default(); continue };
        for (q, t) in rects.windows(2).zip(&tracks) {
            let _ = t;
            if (q[0].x + q[0].w + gap - q[1].x).abs() > 0.01 { bad_sum += 1 }
        }
        // Growable space must be used up when an uncapped weighted track exists.
        let total: f32 = rects.iter().map(|r| r.w).sum::<f32>() + gap * n.saturating_sub(1) as f32;
        let min: f32 = tracks.iter().map(|t| { let mut q = Stack::default(); q.arrange(Rect::new(0., 0., 1e-3, 1.), Axis::Horizontal, 0., &[*t])[0].w }).sum::<f32>() + gap * n.saturating_sub(1) as f32;
        if total > w.max(min) + 0.05 { over += 1 }
    }
    say("fuzz_stack_contiguous", bad_sum == 0, format!("200000 cases; gaps wrong={bad_sum}"));
    say("fuzz_stack_no_unforced_overflow", over == 0, format!("cases over extent={over}"));
    say("fuzz_stack_no_panic", panics == 0, panics);
    let odd = [0., -1., f32::NAN, f32::INFINITY, f32::NEG_INFINITY, f32::MAX, f32::MIN_POSITIVE, 1e30, 5.];
    let mut panics = 0;
    let mut n = 0u32;
    for x in odd { for w in odd { for g in odd { for c in [0u32, 1, u32::MAX] {
        n += 1;
        panics += catch_unwind(|| {
            let b = Rect::new(x, 0., w, w);
            Grid::new(b, c, c, g).map(|q| (q.cell(0), q.cell(u64::MAX)));
            Flow::default().arrange(b, w, g, &[Track::FLEX; 3]);
            visible_rows(c as usize, w as f64, x as f64, g as f64, usize::MAX);
            let mut s = Scene::new(16, 16, 0);
            s.fill_clipped(b, g, [1, 2, 3, 200], Rect::new(g, x, w, 9.));
            s.fill(Rect::new(x, g, w, 3.), w, rgb(1));
            s.paint(&mut [0; 256], Rect::new(g, g, w, w)).unwrap();
        }).is_err() as u32;
    }}}}
    say("fuzz_extreme_geometry_no_panic", panics == 0, format!("{n} cases; panics={panics}"));
}
fn fuzz_text() {
    let pool: Vec<char> = "abcWi .\t\u{200d}\u{200f}\u{202e}\u{301}İığşمرحباעברית東京한국어👩💻🇹🇷ไทยहिन्दी\u{feff}\u{0}\u{7f}ﬁ\u{ad}\u{2028}".chars().collect();
    let mut t = Text::default();
    let mut r = Rng(7);
    let (mut panics, mut wide, mut wide_normal) = (0, 0, 0);
    for _ in 0..4000 {
        let s: String = (0..r.below(24)).map(|_| pool[r.below(pool.len())]).collect();
        let (size, width) = (r.range(0.5, 60.), r.range(0., 300.));
        let marks = [(r.below(20) as u32, r.below(40) as u32)];
        let res = catch_unwind(AssertUnwindSafe(|| {
            let e = t.elided_label(&s, size, rgb(0), width);
            let f = t.fitted_label(&s, size, rgb(0), width);
            t.spans(&s, size, &marks);
            t.line_geometry(&s, size, 0, 0..s.len(), Some(width));
            [e, f].into_iter().flatten().any(|i| i.size().0 as f32 > width.max(1.) + 1.)
        }));
        match res { Ok(w) => { wide += w as u32; wide_normal += (w && width > size * 3.) as u32 } Err(_) => { panics += 1; t = Text::default() } }
    }
    say("fuzz_text_no_panic", panics == 0, format!("4000 strings; panics={panics}"));
    say("fuzz_text_respects_width", wide == 0, format!("labels wider than their cell={wide}; of these in cells wider than 3 em={wide_normal}"));
}
fn editing() {
    let mut ui = Ui::default();
    let f = ui.text_input("").unwrap();
    ui.set_bounds(f, Rect::new(0., 0., 200., 30.));
    ui.input(Input::Focus(f));
    let ok = ui.edit(Edit::Insert("two\nlines"), false);
    say("paste_with_newline", ok, format!("insert accepted={ok}; field={:?}", ui.text(f).unwrap()));
    let ok = ui.edit(Edit::Insert(&"x".repeat(600)), false);
    say("paste_over_512_bytes", ok, format!("insert accepted={ok}; field length={}", ui.text(f).unwrap().len()));
    let mut t = Text::default();
    // Rows with ink in a label that is much too narrow for its text.
    let mut l = Ui::default();
    let id = l.label("A fairly ordinary sentence in a narrow label", 14., Align::Start);
    l.set_bounds(id, Rect::new(0., 0., 80., 40.));
    let v = Viewport::new(80, 40, 1.).unwrap();
    let mut px = vec![0; 80 * 40];
    let scene = l.scene(v, &mut t);
    scene.paint(&mut px, scene.bounds()).unwrap();
    let ink = px.chunks(80).filter(|row| row.iter().any(|&p| p != px[0])).count();
    say("default_label_keeps_readable_size", ink >= 10, format!("text in an 80 px wide label has ink on {ink} rows"));
    for scale in [1.0f32, 1.5, 2.] {
        let limit = (1..=512).find(|&n| t.measure(&"m".repeat(n), 18. * scale).unwrap().0 > 4096.);
        let prose = "the quick brown fox jumps over ".repeat(17);
        let limit2 = (1..=512).find(|&n| t.measure(&prose[..n], 18. * scale).unwrap().0 > 4096.);
        println!("INFO,editor_chars_until_atlas_width_limit,scale={scale} worst_case_m={limit:?} prose={limit2:?}");
    }
    let mut u = Ui::default();
    let a = u.button("A", Style::Normal);
    u.set_bounds(a, Rect::new(0., 0., 9., 9.));
    let v = Viewport::new(9, 9, 1.).unwrap();
    u.take_damage(v);
    u.take_semantics_change();
    u.set_name(a, "New name");
    let told = u.take_semantics_change();
    say("accessible_name_change_is_announced", told, format!("reported without a frame={told}"));
    let mut m = Menu::default();
    let items: Vec<_> = (0..40).map(|i| MenuItem::new(format!("{i}"))).collect();
    let mut u = Ui::default();
    m.open(&mut u, &items, (0., 0.), 100., Rect::new(0., 0., 200., 300.));
    let mut seen = std::collections::HashSet::new();
    for _ in 0..80 { m.step(&mut u, false); seen.insert(u.focused()); }
    say("menu_taller_than_window_is_reachable", seen.len() >= 40, format!("{} of 40 items reachable by keyboard", seen.len()));
}
fn main() {
    std::panic::set_hook(Box::new(|i| eprintln!("{i}")));
    println!("result,probe,detail");
    stale_hover_on_modal();
    editing();
    fuzz_layout();
    fuzz_text();
    fuzz_damage(std::env::args().nth(1).and_then(|s| s.parse().ok()).unwrap_or(400));
}
