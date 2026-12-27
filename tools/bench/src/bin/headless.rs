//! CPU-only microbenchmarks. One group per argument, so groups can be run separately.
use nativyra_bench::*;
use nativyra_core::{Rect, Viewport};
use nativyra_layout::{Axis, Stack, Track};
use nativyra_render::{Image, Scene, Text, rgb};
use nativyra_ui::*;
use std::{hint::black_box, sync::Arc};

#[global_allocator]
static A: Counting = Counting;

/// Long unvirtualized page: 24 px rows, only the first rows intersect the viewport.
fn page(ui: &mut Ui, n: usize) -> Vec<Id> {
    (0..n)
        .map(|i| {
            let id = if i % 2 == 0 {
                ui.button(label(i), Style::Normal)
            } else {
                ui.label(label(i), 14., Align::Start)
            };
            ui.set_bounds(id, Rect::new(0., i as f32 * 24., 400., 22.));
            id
        })
        .collect()
}
/// Unique labels, all visible in a grid.
fn grid(ui: &mut Ui, n: usize, w: f32, h: f32, size: f32) {
    let cell = (size * 11., size * 1.5);
    let cols = (w / cell.0).max(1.) as usize;
    for i in 0..n {
        let id = ui.label(label(i), size, Align::Start);
        let y = (i / cols) as f32 * cell.1;
        ui.set_bounds(
            id,
            Rect::new((i % cols) as f32 * cell.0, y % h, cell.0, cell.1),
        );
    }
}
fn scale_tree() {
    let v = Viewport::new(1280, 720, 1.).unwrap();
    for n in [100, 1000, 10_000, 100_000] {
        let before = live();
        let mut ui = Ui::default();
        let ids = once("tree_build", n, || page(&mut ui, n));
        println!(
            "tree_bytes_per_control,{n},1,{0},{0},{0},{0},{0},{0},0,0",
            (live() - before) / n as u64
        );
        let mut text = Text::default();
        black_box(ui.scene(v, &mut text));
        bench("scene_warm_mostly_offscreen", n, 3, |_| {
            black_box(ui.scene(v, &mut text));
        });
        bench("pointer_move_hit", n, 3, |i| {
            black_box(ui.input(Input::Move(10., (i % 700) as f32)));
        });
        bench("pointer_move_miss", n, 3, |i| {
            black_box(ui.input(Input::Move(900., (i % 700) as f32)));
        });
        bench("tab_step", n, 3, |_| {
            black_box(ui.input(Input::Tab { reverse: false }));
        });
        bench("set_text_one", n, 3, |i| {
            black_box(ui.set_text(ids[1], if i % 2 == 0 { "a" } else { "b" }));
        });
        bench("set_bounds_all", n, 1, |i| {
            for (j, id) in ids.iter().enumerate() {
                ui.set_bounds(*id, Rect::new((i % 2) as f32, j as f32 * 24., 400., 22.));
            }
        });
        bench("semantics_full", n, 1, |_| {
            black_box(ui.semantics(v, "x"));
        });
        bench("remove_and_add_one", n, 1, |_| {
            let id = ui.label("x", 14., Align::Start);
            ui.remove(id);
        });
        if n <= 10_000 {
            once("remove_all_individually", n, || {
                for id in &ids {
                    ui.remove(*id);
                }
            });
        }
        let mut ui = Ui::default();
        let group = ui.group(Rect::new(0., 0., 1280., 720.));
        for id in page(&mut ui, n) {
            ui.set_parent(id, Some(group));
        }
        once("remove_group", n, || ui.remove(group));
    }
}
fn deep() {
    let v = Viewport::new(1280, 720, 1.).unwrap();
    for depth in [10, 100, 1000, 3000] {
        let mut ui = Ui::default();
        let mut text = Text::default();
        let mut parent = None;
        for i in 0..depth {
            let g = ui.group(Rect::new(0., 0., 1000., 700.));
            ui.set_parent(g, parent);
            let b = ui.button("x", Style::Normal);
            ui.set_bounds(b, Rect::new((i % 40) as f32 * 20., 0., 18., 20.));
            ui.set_parent(b, Some(g));
            parent = Some(g);
        }
        bench("deep_scene", depth, 2, |_| {
            black_box(ui.scene(v, &mut text));
        });
        bench("deep_pointer_move", depth, 2, |i| {
            black_box(ui.input(Input::Move((i % 700) as f32, 5.)));
        });
        bench("deep_semantics", depth, 2, |_| {
            black_box(ui.semantics(v, ""));
        });
    }
}
fn text() {
    let before = live();
    let mut t = once("font_system_load", 1, Text::default);
    println!(
        "font_system_live_bytes,1,1,{0},{0},{0},{0},{0},{0},0,0",
        live() - before
    );
    once("first_label", 1, || t.label("Hello", 14., rgb(0)));
    bench("label_cold_ascii", 14, 5, |i| {
        black_box(t.label(&label(i + 1_000_000), 14., rgb(0)));
    });
    bench("label_cold_arabic", 14, 5, |i| {
        black_box(t.label(&format!("مرحبا بالعالم {i}"), 14., rgb(0)));
    });
    bench("label_cold_cjk", 14, 5, |i| {
        black_box(t.label(&format!("東京都渋谷区 {i}"), 14., rgb(0)));
    });
    bench("label_hit", 14, 5, |_| {
        black_box(t.label("Hello", 14., rgb(0)));
    });
    let long = "The quick brown fox jumps over the lazy dog ".repeat(12)[..512].to_owned();
    for len in [16, 128, 512] {
        let mut ui = Ui::default();
        let f = ui.text_input(&long[..len]).unwrap();
        ui.set_bounds(f, Rect::new(0., 0., 400., 36.));
        ui.input(Input::Focus(f));
        let v = Viewport::new(1280, 720, 1.).unwrap();
        bench("editor_frame_unchanged", len, 5, |_| {
            black_box(ui.scene(v, &mut t));
        });
    }
    // Unique labels all visible. The bitmap cache holds 2048 entries or 8 MiB.
    for (scale, w, h) in [(1., 1920, 1080), (2., 3840, 2160)] {
        for n in [100, 200, 400, 800, 1600, 2000, 2100, 4000] {
            let mut ui = Ui::default();
            grid(&mut ui, n, w as f32 / scale, h as f32 / scale, 12.);
            let v = Viewport::new(w, h, scale).unwrap();
            let mut t = Text::default();
            black_box(ui.scene(v, &mut t));
            bench(&format!("scene_unique_labels_x{scale}"), n, 2, |_| {
                black_box(ui.scene(v, &mut t));
            });
        }
    }
    // Labels too wide for their cell. The rejected-width map holds 128 entries.
    for n in [64, 120, 140, 500] {
        for elide in [true, false] {
            let mut ui = Ui::default();
            for i in 0..n {
                let id = ui.label(
                    format!("{} a rather long cell text", label(i)),
                    13.,
                    Align::Start,
                );
                ui.set_font(id, 13., Align::Start, elide);
                ui.set_bounds(
                    id,
                    Rect::new((i % 10) as f32 * 90., (i / 10) as f32 * 20., 85., 20.),
                );
            }
            let v = Viewport::new(1280, 1080, 1.).unwrap();
            let mut t = Text::default();
            black_box(ui.scene(v, &mut t));
            bench(
                if elide {
                    "scene_elided"
                } else {
                    "scene_shrunk"
                },
                n,
                2,
                |_| {
                    black_box(ui.scene(v, &mut t));
                },
            );
        }
    }
}
fn paint() {
    for (w, h) in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)] {
        let mut px = vec![0u32; w * h];
        let scale = h as f32 / 1080.;
        let v = Viewport::new(w as u32, h as u32, scale.max(1.)).unwrap();
        let mut t = Text::default();
        let mut ui = Ui::default();
        page(&mut ui, 200);
        let s = ui.scene(v, &mut t);
        bench("cpu_paint_form", h, 3, |_| {
            s.paint(&mut px, s.bounds()).unwrap()
        });
        let mut ui = Ui::default();
        grid(&mut ui, 1000, v.bounds().w, v.bounds().h, 12.);
        let s = ui.scene(v, &mut t);
        bench("cpu_paint_1000_labels", h, 3, |_| {
            s.paint(&mut px, s.bounds()).unwrap()
        });
        let mut s = Scene::new(w as u32, h as u32, 0);
        s.fill(s.bounds(), 0., [255, 0, 0, 128]);
        bench("cpu_paint_translucent_fullscreen", h, 3, |_| {
            s.paint(&mut px, s.bounds()).unwrap()
        });
        let mut s = Scene::new(w as u32, h as u32, 0);
        s.blit(
            0.,
            0.,
            Arc::new(Image::new(w as u32, h as u32, vec![rgb(5); w * h]).unwrap()),
            s.bounds(),
        );
        bench("cpu_paint_image_fullscreen", h, 3, |_| {
            s.paint(&mut px, s.bounds()).unwrap()
        });
        let s = Scene::new(w as u32, h as u32, 0);
        bench("cpu_clear_only", h, 3, |_| {
            s.paint(&mut px, s.bounds()).unwrap()
        });
    }
}
fn table_rows(t: &mut Table, ui: &mut Ui) {
    t.draw(ui, |i, cells, row| {
        row.name = label(i);
        row.pieces = cells
            .iter()
            .enumerate()
            .map(|(c, r)| Piece::text(*r, format!("{} {}", c, i * (c + 3)), 13., Paint::TEXT))
            .collect();
    });
}
fn data() {
    let v = Viewport::new(1920, 1080, 1.).unwrap();
    let mut t = Text::default();
    for count in [100, 10_000, 1_000_000, 100_000_000] {
        let mut ui = Ui::default();
        let mut table = Table::new(&mut ui, None, 24.).unwrap();
        let cols = (0..8)
            .map(|c| Column::new(format!("C{c}"), Track::FLEX))
            .collect();
        table.set_columns(&mut ui, cols);
        table.set_count(count);
        table.layout(&mut ui, v.bounds());
        table_rows(&mut table, &mut ui);
        black_box(ui.scene(v, &mut t));
        bench("table_draw_unchanged", count, 3, |_| {
            table_rows(&mut table, &mut ui)
        });
        bench("table_scroll_1row_update", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 24. } else { -24. });
            table_rows(&mut table, &mut ui);
        });
        bench("table_scroll_1row_update_scene", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 24. } else { -24. });
            table_rows(&mut table, &mut ui);
            black_box(ui.scene(v, &mut t));
        });
    }
    // Virtual list cost must not depend on unrelated controls, but order.retain visits them.
    for others in [0, 1000, 10_000, 100_000] {
        let mut ui = Ui::default();
        page(&mut ui, others);
        let mut list = VirtualList::new(&mut ui, 24., 3).unwrap();
        bench("list_scroll_with_other_controls", others, 5, |i| {
            list.show(
                &mut ui,
                Rect::new(500., 0., 400., 720.),
                1_000_000,
                (i * 24) as f64,
                |i, s| {
                    use std::fmt::Write;
                    write!(s, "Row {i}").unwrap()
                },
            );
        });
    }
    for n in [100, 1000, 10_000] {
        let mut ui = Ui::default();
        let s = ui.text_signal("");
        for id in page(&mut ui, n) {
            ui.bind_text(id, s);
        }
        bench("signal_publish", n, 3, |i| {
            ui.publish([(s, if i % 2 == 0 { "one" } else { "two" })]);
        });
    }
    for n in [100, 1000, 10_000, 100_000] {
        let mut s = Stack::default();
        let tr = vec![Track::FLEX; n];
        bench("stack_arrange_changed", n, 3, |i| {
            black_box(s.arrange(
                Rect::new(0., 0., 500., 1e5 + (i % 2) as f32),
                Axis::Vertical,
                1.,
                &tr,
            ));
        });
        bench("stack_arrange_cached", n, 3, |_| {
            black_box(s.arrange(Rect::new(0., 0., 500., 1e5), Axis::Vertical, 1., &tr));
        });
    }
}
/// Rows with `Table::show`, 24 columns of which half are on screen.
fn table() {
    let v = Viewport::new(1920, 1080, 1.).unwrap();
    let mut t = Text::default();
    let mix = |i: usize| (i as u32).wrapping_mul(0x9E37_79B1) >> 8;
    for count in [100, 1000, 10_000, 100_000, 1_000_000] {
        let mut ui = Ui::default();
        let mut table = Table::new(&mut ui, None, 24.).unwrap();
        table.set_mode(&mut ui, SelectionMode::Multiple);
        let column = |c| {
            Column::new(format!("C{c}"), Track::new(160., 160., 0.).unwrap()).resizable(40. ..=400.)
        };
        table.set_columns(&mut ui, (0..24).map(column).collect());
        table.layout(&mut ui, v.bounds());
        let up: Vec<u32> = (0..count as u32).collect();
        let mut mixed = up.clone();
        mixed.sort_by_key(|&i| mix(i as usize));
        let before = live();
        table.set_rows(up.clone());
        fn fill(table: &mut Table, ui: &mut Ui) {
            table.show(ui, |row, c, cell| {
                cell.text(format!("{c} {}", row.key * (c as u64 + 3)))
            });
        }
        fill(&mut table, &mut ui);
        println!(
            "grid_bytes,{count},1,{0},{0},{0},{0},{0},{0},0,0",
            live() - before
        );
        black_box(ui.scene(v, &mut t));
        bench("grid_show_unchanged", count, 3, |_| {
            fill(&mut table, &mut ui)
        });
        bench("grid_scroll_row", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 24. } else { -24. });
            fill(&mut table, &mut ui);
        });
        bench("grid_scroll_row_scene", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 24. } else { -24. });
            fill(&mut table, &mut ui);
            black_box(ui.scene(v, &mut t));
        });
        bench("grid_scroll_pages", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 1032. } else { -1032. });
            fill(&mut table, &mut ui);
        });
        bench("grid_scroll_sideways", count, 3, |i| {
            table.scroll_sideways(&mut ui, if i % 40 < 20 { 24. } else { -24. });
            fill(&mut table, &mut ui);
        });
        bench("grid_resize_column", count, 3, |i| {
            table.set_width(&mut ui, 1, Some(100. + (i % 100) as f32));
            fill(&mut table, &mut ui);
        });
        table.select(Some(0));
        ui.input(Input::Focus(table.body()));
        bench("grid_move_selection", count, 3, |i| {
            let key = if i % 40 < 20 { Press::Down } else { Press::Up };
            table.key(&mut ui, key, Modifiers::default());
            fill(&mut table, &mut ui);
        });
        bench("grid_select_all", count, 1, |_| {
            table.select_all();
            fill(&mut table, &mut ui);
            table.clear_selection();
        });
        bench("grid_reorder_with_selection", count, 1, |i| {
            let order = if i % 2 == 0 { &mixed } else { &up };
            table.select_key(count as u64 / 2);
            table.set_rows(order.clone());
            fill(&mut table, &mut ui);
        });
        table.set_rows(mixed.clone());
        table.select(Some(0));
        let shift = Modifiers {
            shift: true,
            ..Default::default()
        };
        bench("grid_extend_over_all_sorted", count, 1, |i| {
            let key = if i % 2 == 0 { Press::End } else { Press::Home };
            table.key(&mut ui, key, shift);
            fill(&mut table, &mut ui);
        });
        table.set_heights((0..count as u64 / 10).map(|k| (k * 10, Some(40.))));
        bench("grid_scroll_row_own_heights", count, 3, |i| {
            table.scroll(if i % 40 < 20 { 24. } else { -24. });
            fill(&mut table, &mut ui);
        });
    }
}
fn main() {
    println!("{HEADER}");
    for g in std::env::args().skip(1) {
        match g.as_str() {
            "tree" => scale_tree(),
            "deep" => deep(),
            "text" => text(),
            "paint" => paint(),
            "data" => data(),
            "table" => table(),
            _ => panic!("unknown group"),
        }
    }
}
