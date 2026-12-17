//! Reproducible, headless microbenchmarks. Run with the release profile.
use nativyra::{Axis, Rect, Scene, Stack, Track};
use nativyra_layout::visible_rows;
use nativyra_render::rgb;
use std::{hint::black_box, time::Instant};

fn measure(name: &str, mut run: impl FnMut(usize)) {
    const N: usize = 500;
    for i in 0..50 {
        run(i)
    }
    let mut samples = [0u128; N];
    for (i, sample) in samples.iter_mut().enumerate() {
        let start = Instant::now();
        run(i);
        *sample = start.elapsed().as_nanos();
    }
    samples.sort_unstable();
    let percentile = |p: usize| samples[(p * N).div_ceil(100) - 1];
    println!(
        "{name},{},{},{}",
        percentile(50),
        percentile(95),
        percentile(99)
    );
}

fn main() {
    println!("scenario,p50_ns,p95_ns,p99_ns");
    for n in [1000, 10_000] {
        let mut stack = Stack::default();
        let tracks = vec![Track::FLEX; n];
        measure(&format!("stack_resize_{n}"), |i| {
            let rect = Rect::new(0., 0., 800., n as f32 * 24. + (i % 2) as f32);
            black_box(stack.arrange(rect, Axis::Vertical, 1., &tracks));
        });
    }
    measure("visible_ranges_1000_queries", |i| {
        for j in 0..1000 {
            black_box(visible_rows(
                1_000_000,
                24.,
                black_box((i * 1000 + j) as f64 * 32.),
                720.,
                3,
            ));
        }
    });
    let mut flow = nativyra::Flow::default();
    let tracks = [Track::new(96., 180., 1.).unwrap(); 1000];
    measure("wrap_1000", |i| {
        black_box(flow.arrange(
            Rect::new(0., 0., 800. + (i % 2) as f32, 720.),
            24.,
            4.,
            &tracks,
        ));
    });
    let line = "W".repeat(100);
    for eager in [true, false] {
        let mut text = nativyra::Text::default();
        if eager {
            black_box(text.label(&line, 80., rgb(0)).unwrap());
        }
        black_box(text.fitted_label(&line, 80., rgb(0), 600.).unwrap());
        eprintln!("bitmap cache bytes eager={eager}: {}", text.cached_bytes());
    }
    let mut ui = nativyra::Ui::default();
    let field = ui.text_input("Istanbul").unwrap();
    ui.set_bounds(field, Rect::new(0., 0., 200., 40.));
    ui.input(nativyra::Input::Focus(field));
    measure("grapheme_roundtrip", |_| {
        black_box(ui.edit(nativyra::Edit::Insert("👩‍💻"), false));
        black_box(ui.edit(nativyra::Edit::Backspace, false));
    });
    ui.remove(field);
    let bounds = Rect::new(0., 0., 100., 50.);
    let group = ui.group(bounds);
    let child = ui.button("Run", nativyra::Style::Normal);
    ui.set_bounds(child, bounds);
    ui.set_parent(child, Some(group));
    measure("activation_roundtrip", |_| {
        ui.route_activation(child, |_, event| {
            black_box(event);
            nativyra::Propagation::Continue
        });
    });
    ui.remove(group);
    let mut list = nativyra::VirtualList::new(&mut ui, 24., 3).unwrap();
    measure("scroll_one_row_of_million", |i| {
        use std::fmt::Write;
        black_box(
            list.show(
                &mut ui,
                Rect::new(0., 0., 480., 720.),
                1_000_000,
                ((i + 10) * 24) as f64,
                |index, out| write!(out, "Row {index}").unwrap(),
            )
            .unwrap(),
        );
    });
    let signal = ui.text_signal("");
    for i in 0..100 {
        let id = ui.label("", 16., nativyra::Align::Start);
        ui.set_bounds(id, Rect::new(0., 20. * i as f32, 100., 20.));
        ui.bind_text(id, signal);
    }
    measure("signal_100_labels", |i| {
        black_box(ui.publish([(signal, if i % 2 == 0 { "one" } else { "two" })]));
    });
    let mut scene = Scene::new(1280, 720, 0x102030);
    for i in 0..1000 {
        let x = (i % 40) as f32 * 32.;
        let y = (i / 40) as f32 * 28.;
        scene.fill(Rect::new(x, y, 28., 24.), 6., rgb(0x71dacb));
    }
    let mut pixels = vec![0; 1280 * 720];
    for (name, damage) in [
        ("cpu_full_1000_quads", scene.bounds()),
        ("cpu_dirty_32x28", Rect::new(0., 0., 32., 28.)),
    ] {
        measure(name, |_| {
            scene.paint(black_box(&mut pixels), damage).unwrap();
            black_box(&pixels);
        });
    }
}
