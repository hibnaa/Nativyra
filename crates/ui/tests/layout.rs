//! Controls arranged by layout: sizes from text, scrolling, hiding and
//! mirroring, next to controls with bounds of their own.
use accesskit::{Action, NodeId, Role};
use nativyra_ui::*;

fn page(ui: &mut Ui, layout: Layout) -> Id {
    let id = ui.group(Rect::default());
    assert!(ui.set_layout(id, Some(layout)));
    id
}
fn put(ui: &mut Ui, id: Id, parent: Id, layout: Layout) -> Id {
    assert!(ui.set_parent(id, Some(parent)) && ui.set_layout(id, Some(layout)));
    id
}
fn view(w: u32, h: u32, scale: f32) -> Viewport {
    Viewport::new(w, h, scale).unwrap()
}
fn y(ui: &Ui, id: Id) -> f32 {
    ui.bounds(id).unwrap().y
}

#[test]
fn sizes_come_from_text_and_follow_it() {
    let (mut ui, mut text, v) = (Ui::default(), Text::default(), view(600, 450, 1.5));
    let by_hand = ui.button("Old", Style::Normal);
    let place = Rect::new(3., 4., 50., 20.);
    ui.set_bounds(by_hand, place);
    let row = page(
        &mut ui,
        Layout {
            align_self: Some(Place::Start),
            ..Layout::row(10.)
        },
    );
    let label = ui.label("Name", 14., Align::Start);
    let field = ui.text_input("").unwrap();
    let button = ui.button("OK", Style::Normal);
    put(&mut ui, label, row, Layout::default());
    put(&mut ui, field, row, Layout::grow());
    put(&mut ui, button, row, Layout::default());
    assert!(ui.layout(&mut text, v) && !ui.layout(&mut text, v));
    let r = |ui: &Ui, id| ui.bounds(id).unwrap();
    let (a, b, c) = (r(&ui, label), r(&ui, field), r(&ui, button));
    assert!(a.w > 20. && a.w < 60. && c.w > 24.);
    let near = |a: f32, b: f32| (a - b).abs() < 0.7;
    assert!(near(b.x, a.x + a.w + 10.) && near(c.x, b.x + b.w + 10.));
    assert!(near(c.x + c.w, 400.));
    assert_eq!(ui.bounds(by_hand), Some(place));
    // A natural size shows the text in full, one pixel less does not.
    let mut shown = |ui: &Ui| ui.scene(v, &mut text);
    let full = shown(&ui);
    ui.set_overflow(label, Overflow::Fit { minimum: 14. });
    let mut pixels = [vec![0; 600 * 450], vec![0; 600 * 450]];
    full.paint(&mut pixels[0], full.bounds()).unwrap();
    shown(&ui).paint(&mut pixels[1], full.bounds()).unwrap();
    assert!(pixels[0] == pixels[1]);
    ui.set_overflow(label, Overflow::Elide);

    ui.set_text(label, "A longer name");
    assert!(ui.layout(&mut text, v));
    assert!(r(&ui, label).w > a.w && near(r(&ui, button).x, c.x));
    ui.set_font(label, 28., Align::Start, true);
    ui.layout(&mut text, v);
    assert!(near(r(&ui, label).h, 39.3));
    // Another text of the same size moves nothing.
    ui.set_text(label, "A longer name.");
    ui.set_text(label, "A longer name");
    assert!(!ui.layout(&mut text, v));

    // Without a layout the last bounds stay and can be set again.
    assert!(ui.set_layout(button, None) && ui.layout_of(button).is_none());
    ui.set_bounds(button, place);
    ui.layout(&mut text, v);
    assert_eq!(ui.bounds(button), Some(place));
    let nan = Layout {
        grow: f32::NAN,
        ..Default::default()
    };
    assert!(!ui.set_layout(label, Some(nan)));
    assert!(ui.adjust(label, |l| l.width = Length::Px(77.)));
    ui.layout(&mut text, v);
    assert!(near(r(&ui, label).w, 77.));
}

#[test]
fn hidden_removed_and_moved_controls_leave_no_gap() {
    let (mut ui, mut text, v) = (Ui::default(), Text::default(), view(300, 300, 1.));
    let column = page(&mut ui, Layout::column(0.));
    let fixed = || Layout {
        height: Length::Px(20.),
        ..Default::default()
    };
    let ids = [(); 4].map(|_| {
        let id = ui.button("x", Style::Normal);
        put(&mut ui, id, column, fixed())
    });
    ui.layout(&mut text, v);
    assert_eq!(ids.map(|id| y(&ui, id)), [0., 20., 40., 60.]);
    assert!(ui.set_hidden(ids[1], true) && ui.hidden(ids[1]));
    ui.layout(&mut text, v);
    assert_eq!([y(&ui, ids[2]), y(&ui, ids[3])], [20., 40.]);
    ui.input(Input::Focus(ids[1]));
    assert_eq!(ui.focused(), None);
    ui.set_hidden(ids[1], false);
    ui.layout(&mut text, v);
    assert_eq!(y(&ui, ids[1]), 20.);
    ui.remove(ids[0]);
    ui.layout(&mut text, v);
    assert_eq!(y(&ui, ids[3]), 40.);

    // A group between them without a layout starts an area of its own, also
    // when it moves.
    let island = ui.group(Rect::new(50., 100., 100., 50.));
    let inner = page(&mut ui, Layout::column(0.));
    ui.set_parent(inner, Some(island));
    ui.set_parent(ids[3], Some(inner));
    ui.layout(&mut text, v);
    assert_eq!(ui.bounds(ids[3]), Some(Rect::new(50., 100., 100., 20.)));
    ui.set_bounds(island, Rect::new(60., 110., 90., 50.));
    ui.layout(&mut text, v);
    assert_eq!(ui.bounds(ids[3]), Some(Rect::new(60., 110., 90., 20.)));
    // Exchange parent and child.
    let (a, b) = (
        page(&mut ui, Layout::stack()),
        page(&mut ui, Layout::stack()),
    );
    ui.set_parent(b, Some(a));
    ui.layout(&mut text, v);
    assert!(ui.set_parent(b, None) && ui.set_parent(a, Some(b)));
    ui.layout(&mut text, v);
    assert_eq!(ui.bounds(a), Some(v.bounds()));
    assert!(ui.remove(b) && !ui.layout(&mut text, v));
}

#[test]
fn scroll_areas_clip_wheel_drag_and_reveal() {
    let (mut ui, mut text, v) = (Ui::default(), Text::default(), view(200, 100, 1.));
    let area = page(
        &mut ui,
        Layout {
            scroll: true,
            ..Layout::column(0.)
        },
    );
    assert_eq!(ui.layout_of(area).unwrap().padding.end, 0.);
    let rows: Vec<Id> = (0..20)
        .map(|i| {
            let id = ui.button(format!("Row {i}"), Style::Normal);
            let height = Length::Px(20.);
            put(
                &mut ui,
                id,
                area,
                Layout {
                    height,
                    ..Default::default()
                },
            )
        })
        .collect();
    ui.layout(&mut text, v);
    assert_eq!(ui.bounds(rows[0]), Some(Rect::new(0., 0., 188., 20.)));
    assert!(!ui.wheel(10.), "no pointer");
    ui.input(Input::Move(20., 30.));
    assert_eq!(ui.hovered(), Some(rows[1]));
    assert!(!ui.wheel(-10.) && ui.wheel(40.));
    ui.layout(&mut text, v);
    assert_eq!((y(&ui, rows[0]), ui.scroll_offset(area)), (-40., Some(40.)));
    assert_eq!(ui.hovered(), Some(rows[3]), "what is there now");
    assert!(ui.wheel(1e6) && !ui.wheel(1.));
    ui.layout(&mut text, v);
    assert_eq!(y(&ui, rows[19]), 80.);

    // The bar drags, and a press on it takes no focus.
    ui.input(Input::Move(195., 99.));
    ui.input(Input::Down);
    assert!(ui.input(Input::Move(195., -50.)).changed);
    ui.input(Input::Up);
    ui.layout(&mut text, v);
    assert_eq!((ui.scroll_offset(area), ui.focused()), (Some(0.), None));

    // Tab reaches rows out of view and shows them.
    for row in &rows {
        ui.input(Input::Tab { reverse: false });
        ui.layout(&mut text, v);
        assert_eq!(ui.focused(), Some(*row));
        let r = ui.bounds(*row).unwrap();
        assert!(r.y >= 0. && r.y + r.h <= 100., "{r:?}");
    }
    // So does assistive technology, which knows the real positions.
    let tree = ui.semantics(v, "");
    let find = |id: Id| &tree.nodes.iter().find(|n| n.0.0 == id.raw()).unwrap().1;
    assert!(!find(rows[0]).is_hidden() && find(rows[0]).bounds().unwrap().y0 < -200.);
    assert!(find(rows[0]).supports_action(Action::ScrollIntoView));
    assert_eq!(find(area).role(), Role::ScrollView);
    assert_eq!(find(area).scroll_y_max(), Some(300.));
    let consumer = accesskit_consumer::Tree::new(tree.clone(), true);
    assert!(consumer.state().root().children().count() == 1);
    let row = NodeId(rows[0].raw());
    assert!(ui.access(row, Action::ScrollIntoView).changed);
    ui.layout(&mut text, v);
    assert_eq!(y(&ui, rows[0]), 0.);
    assert_eq!(
        ui.access(NodeId(rows[19].raw()), Action::Click).activated,
        Some(rows[19])
    );
    ui.layout(&mut text, v);
    assert!(y(&ui, rows[19]) <= 80.);

    // No bar and no offset once everything fits.
    for &row in &rows[3..] {
        ui.remove(row);
    }
    ui.layout(&mut text, v);
    assert_eq!((ui.scroll_offset(area), y(&ui, rows[0])), (Some(0.), 0.));
}

#[test]
fn nested_areas_scroll_from_the_inside_out() {
    let (mut ui, mut text, v) = (Ui::default(), Text::default(), view(200, 100, 1.));
    let scroll = |height: Option<f32>| Layout {
        scroll: true,
        height: height.map_or(Length::Auto, Length::Px),
        shrink: 0.,
        ..Layout::column(0.)
    };
    let outer = page(&mut ui, scroll(None));
    let inner = ui.group(Rect::default());
    put(&mut ui, inner, outer, scroll(Some(60.)));
    let block = |ui: &mut Ui, parent| {
        let id = ui.button("x", Style::Normal);
        let height = Length::Px(90.);
        put(
            ui,
            id,
            parent,
            Layout {
                height,
                shrink: 0.,
                ..Default::default()
            },
        )
    };
    let (_, last) = (block(&mut ui, inner), block(&mut ui, outer));
    let deep = block(&mut ui, inner);
    ui.layout(&mut text, v);
    ui.input(Input::Move(10., 10.));
    for expected in [(100., 0.), (120., 0.), (120., 50.)] {
        assert!(ui.wheel(100.));
        ui.layout(&mut text, v);
        let offsets = (ui.scroll_offset(inner), ui.scroll_offset(outer));
        assert_eq!(offsets, (Some(expected.0), Some(expected.1)));
    }
    assert!(!ui.wheel(100.));
    ui.scroll_to(inner, 0.);
    ui.layout(&mut text, v);
    ui.focus(deep);
    ui.layout(&mut text, v);
    assert!(ui.focused() == Some(deep) && (0. ..60.).contains(&y(&ui, deep)));
    assert!(y(&ui, last) > 0.);
}

#[test]
fn right_to_left_mirrors_layout_and_alignment() {
    let (mut ui, mut text, v) = (Ui::default(), Text::default(), view(200, 40, 1.));
    let row = page(&mut ui, Layout::row(0.));
    let size = |w| Layout {
        width: Length::Px(w),
        height: Length::Px(40.),
        ..Default::default()
    };
    let label = ui.label("Hi", 20., Align::Start);
    put(&mut ui, label, row, size(120.));
    let field = ui.text_input("ab").unwrap();
    put(&mut ui, field, row, size(80.));
    ui.layout(&mut text, v);
    // Text is white on dark, so the first bright column tells its place.
    let ink = |ui: &Ui, text: &mut Text, from: usize, to: usize| {
        let mut pixels = vec![0; 200 * 40];
        ui.scene(v, text).paint(&mut pixels, v.bounds()).unwrap();
        let bright = |x: &usize| (0..40).any(|y| pixels[y * 200 + x] & 0xff > 0xd0);
        let columns: Vec<usize> = (from..to).filter(bright).collect();
        (columns[0], columns[columns.len() - 1])
    };
    assert!(ink(&ui, &mut text, 0, 120).1 < 40);
    assert!(ink(&ui, &mut text, 125, 195).1 < 160);
    ui.set_direction(Direction::RightToLeft);
    assert!(ui.layout(&mut text, v));
    assert_eq!(ui.bounds(label).unwrap().x, 80.);
    assert!(ink(&ui, &mut text, 80, 200).0 > 160);
    assert!(ink(&ui, &mut text, 5, 75).0 > 40);
    // Clicks find the characters where they are drawn.
    ui.input(Input::Focus(field));
    ui.click_at(&mut text, v, 74., 1, false);
    ui.edit(Edit::Insert("c"), false);
    assert_eq!(ui.text(field), Some("abc"));
}

/// `cargo test --release -p nativyra-ui --test layout -- --ignored --nocapture`
#[test]
#[ignore = "measures time"]
fn benchmark() {
    for rows in [250, 2500] {
        let (mut ui, mut text) = (Ui::default(), Text::default());
        let page = ui.group(Rect::default());
        let mut names = Vec::new();
        ui.build(page, |b| {
            b.scroll(|b| {
                for i in 0..rows {
                    b.row(|b| {
                        names.push(b.label(format!("Row {i}")).grow().id());
                        b.checkbox("On", i % 2 == 0);
                        b.button("Open");
                    });
                }
            });
        });
        let mut measure = |what: &str, change: &mut dyn FnMut(&mut Ui, usize) -> Viewport| {
            let mut times: Vec<_> = (0..20)
                .map(|n| {
                    let v = change(&mut ui, n);
                    let start = std::time::Instant::now();
                    ui.layout(&mut text, v);
                    start.elapsed()
                })
                .collect();
            times.sort();
            println!("{} controls, {what}: {:?}", rows * 4, times[10]);
        };
        let v = view(1200, 800, 1.);
        measure("nothing", &mut |_, _| v);
        measure("one text", &mut |ui, n| {
            ui.set_text(names[rows / 2], &format!("Changed {n}"));
            v
        });
        measure("resize", &mut |_, n| view(1200 - n as u32, 800, 1.));
        measure("measure all", &mut |ui, _| {
            ui.remeasure();
            v
        });
    }
}
