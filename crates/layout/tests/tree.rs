//! Fixed examples and seeded random trees. A failure names its seed.
use nativyra_core::Rect;
use nativyra_layout::*;

struct Rng(u64);
impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 32) % n as u64) as usize
    }
    fn pick<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.below(all.len())]
    }
}

/// Text-like content of `tag` units: 10 high lines that wrap.
fn text(tag: u64, limit: Option<f32>) -> (f32, f32) {
    let w = (tag % 1000) as f32;
    match limit {
        Some(l) if l < w => {
            let l = l.max(20f32.min(w));
            (l, (w / l).ceil() * 10.)
        }
        _ => (w, 10.),
    }
}
struct Page {
    tree: LayoutTree,
    root: LayoutId,
}
impl Page {
    fn new(root: Layout) -> Self {
        let mut tree = LayoutTree::default();
        let root = tree.insert(root, 0).unwrap();
        Self { tree, root }
    }
    fn add(&mut self, parent: LayoutId, children: Vec<Layout>) -> Vec<LayoutId> {
        let tree = &mut self.tree;
        let ids = children.into_iter().map(|s| tree.insert(s, 0).unwrap());
        let ids: Vec<_> = ids.collect();
        assert!(tree.set_children(parent, &ids));
        ids
    }
    fn run(&mut self, w: f32, h: f32) {
        self.tree
            .compute(self.root, Rect::new(0., 0., w, h), 1., false, text);
    }
    fn rects(&self, ids: &[LayoutId]) -> Vec<[f32; 4]> {
        let rects = ids.iter().map(|&id| self.tree.rect(id).unwrap());
        rects.map(|r| [r.x, r.y, r.w, r.h]).collect()
    }
}
fn sized(w: f32, h: f32) -> Layout {
    Layout {
        width: w.into(),
        height: h.into(),
        ..Default::default()
    }
}

#[test]
fn rows_grow_shrink_wrap_and_align() {
    let mut p = Page::new(Layout {
        padding: Edges::xy(10., 5.),
        ..Layout::row(10.)
    });
    let ids = p.add(
        p.root,
        vec![
            sized(50., 20.),
            Layout {
                max_width: Some(60.),
                ..Layout::grow()
            },
            Layout {
                align_self: Some(Place::Stretch),
                ..Layout::grow()
            },
        ],
    );
    p.run(250., 50.);
    assert_eq!(
        p.rects(&ids),
        [
            [10., 15., 50., 20.],
            [70., 25., 60., 0.],
            [140., 5., 100., 40.]
        ]
    );
    // Missing space is taken by size, but nothing gets below its minimum.
    let ids = p.add(
        p.root,
        vec![
            Layout {
                min_width: Some(0.),
                ..sized(100., 10.)
            },
            Layout {
                min_width: Some(150.),
                ..sized(200., 10.)
            },
            Layout {
                shrink: 0.,
                ..sized(30., 10.)
            },
        ],
    );
    p.run(250., 50.);
    let widths = |r: Vec<[f32; 4]>| r.iter().map(|r| r[2]).collect::<Vec<_>>();
    assert_eq!(widths(p.rects(&ids)), [30., 150., 30.]);

    let mut p = Page::new(Layout {
        wrap: true,
        justify: Justify::End,
        align: Place::End,
        ..Layout::row(10.)
    });
    let ids = p.add(
        p.root,
        vec![sized(40., 10.), sized(40., 20.), sized(40., 10.)],
    );
    p.run(100., 200.);
    assert_eq!(
        p.rects(&ids),
        [
            [10., 10., 40., 10.],
            [60., 0., 40., 20.],
            [60., 30., 40., 10.]
        ]
    );
    p.tree.set_style(
        p.root,
        Layout {
            wrap: true,
            ..Layout::column(10.)
        },
    );
    p.run(100., 50.);
    assert_eq!(
        p.rects(&ids),
        [[0., 0., 40., 10.], [0., 20., 40., 20.], [50., 0., 40., 10.]]
    );
}

#[test]
fn free_space_is_justified() {
    for (justify, x) in [
        (Justify::Start, [0., 10.]),
        (Justify::Center, [40., 50.]),
        (Justify::End, [80., 90.]),
        (Justify::Between, [0., 90.]),
        (Justify::Around, [20., 70.]),
        (Justify::Evenly, [27., 63.]),
    ] {
        let mut p = Page::new(Layout {
            justify,
            ..Layout::row(0.)
        });
        let ids = p.add(p.root, vec![sized(10., 10.); 2]);
        p.run(100., 10.);
        let rects = p.rects(&ids);
        assert_eq!([rects[0][0], rects[1][0]], x, "{justify:?}");
    }
}

#[test]
fn heights_follow_widths_of_wrapped_text() {
    let mut p = Page::new(Layout::column(4.));
    let row = p.add(p.root, vec![Layout::row(0.), sized(5., 5.)]);
    let text = p.tree.insert(Layout::default(), 95).unwrap();
    p.tree.set_measured(text, true);
    let icon = p.tree.insert(sized(20., 20.), 0).unwrap();
    p.tree.set_children(row[0], &[icon, text]);
    p.run(120., 100.);
    assert_eq!(p.rects(&[text]), [[20., 5., 95., 10.]]);
    p.run(50., 100.);
    // Both shrink, but the icon has nothing inside that would stop it.
    let icon_style = Layout {
        shrink: 0.,
        ..sized(20., 20.)
    };
    p.tree.set_style(icon, icon_style);
    p.run(50., 100.);
    assert_eq!(
        p.rects(&[text, row[1]]),
        [[20., 0., 30., 40.], [0., 44., 5., 5.]]
    );
    p.run(20., 100.);
    assert_eq!(p.rects(&[text]), [[20., 0., 20., 50.]], "least width");
}

#[test]
fn grids_size_tracks_and_span() {
    use GridTrack::*;
    let mut p = Page::new(Layout {
        rows: vec![Fixed(10.)],
        ..Layout::grid([Auto, Fraction(1.), Fraction(2.)], 5.)
    });
    let ids = p.add(
        p.root,
        vec![
            sized(30., 10.),
            Layout::default(),
            Layout::default(),
            Layout {
                span: (2, 1),
                height: 20f32.into(),
                ..Default::default()
            },
            // Does not fit beside the previous one.
            Layout {
                span: (2, 2),
                align_self: Some(Place::Center),
                justify_self: Place::End,
                ..sized(50., 60.)
            },
            sized(1., 1.),
        ],
    );
    p.run(130., 500.);
    assert_eq!(
        p.rects(&ids),
        [
            [0., 0., 30., 10.],
            [35., 0., 30., 10.],
            [70., 0., 60., 10.],
            [0., 15., 65., 20.],
            [15., 40., 50., 60.],
            [70., 40., 1., 1.],
        ]
    );
    // Content that needs more than its fraction gets it.
    p.tree.set_style(ids[1], sized(60., 1.));
    p.tree.set_style(ids[4], sized(1., 1.));
    p.run(130., 500.);
    assert_eq!(
        p.rects(&ids[1..3]),
        [[35., 0., 60., 1.], [100., 0., 30., 10.]]
    );
}

#[test]
fn stacks_absolute_children_and_aspect() {
    let mut p = Page::new(Layout {
        padding: Edges::all(10.),
        ..Layout::stack()
    });
    let absolute = |start, top, end, bottom| {
        Some(Insets {
            start,
            top,
            end,
            bottom,
        })
    };
    let ids = p.add(
        p.root,
        vec![
            Layout::default(),
            Layout {
                align_self: Some(Place::Center),
                justify_self: Place::Center,
                ..sized(20., 10.)
            },
            Layout {
                absolute: absolute(Some(5.), Some(6.), Some(7.), Some(8.)),
                ..Default::default()
            },
            Layout {
                absolute: absolute(None, None, Some(0.), Some(0.)),
                ..sized(10., 10.)
            },
            Layout {
                width: Length::Part(0.5),
                aspect: Some(2.),
                align_self: Some(Place::Start),
                justify_self: Place::Start,
                ..Default::default()
            },
        ],
    );
    p.run(100., 60.);
    assert_eq!(
        p.rects(&ids),
        [
            [10., 10., 80., 40.],
            [40., 25., 20., 10.],
            [5., 6., 88., 46.],
            [90., 50., 10., 10.],
            [10., 10., 40., 20.],
        ]
    );
}

#[test]
fn mirrored_layouts_are_reflections() {
    let mut p = Page::new(Layout {
        padding: Edges {
            start: 30.,
            ..Default::default()
        },
        ..Layout::row(5.)
    });
    let ids = p.add(p.root, vec![sized(10., 10.), Layout::row(0.)]);
    let inner = p.add(ids[1], vec![sized(10., 10.), sized(20., 10.)]);
    let area = Rect::new(7., 0., 200., 10.);
    p.tree.compute(p.root, area, 1., true, text);
    assert_eq!(p.rects(&ids), [[167., 0., 10., 10.], [132., 0., 30., 10.]]);
    assert_eq!(
        p.rects(&inner),
        [[152., 0., 10., 10.], [132., 0., 20., 10.]]
    );
}

#[test]
fn scrolling_moves_children_within_limits() {
    let mut p = Page::new(Layout {
        scroll: true,
        padding: Edges::all(5.),
        ..Layout::column(0.)
    });
    let ids = p.add(p.root, vec![sized(10., 40.); 5]);
    p.run(100., 100.);
    assert_eq!(p.tree.content_height(p.root), Some(210.));
    assert_eq!(p.rects(&ids[4..]), [[5., 165., 10., 40.]], "not squeezed");
    assert!(p.tree.set_offset(p.root, 60.));
    p.run(100., 100.);
    assert_eq!(p.rects(&ids[..1]), [[5., -55., 10., 40.]]);
    assert!(p.tree.set_offset(p.root, 1e9) && !p.tree.set_offset(p.root, 1e9));
    assert_eq!(p.tree.offset(p.root), Some(110.));
    assert!(!p.tree.set_offset(p.root, f64::NAN));
    // The window grows, so less is hidden.
    p.run(100., 150.);
    assert_eq!(p.tree.offset(p.root), Some(60.));
    assert_eq!(p.rects(&ids[4..]), [[5., 105., 10., 40.]]);
}

#[test]
fn nothing_dirty_measures_and_changes_nothing() {
    let mut p = Page::new(Layout::column(1.));
    let rows = p.add(p.root, vec![Layout::row(1.); 50]);
    let mut leaves = Vec::new();
    for &row in &rows {
        let children = p.add(row, vec![Layout::default(); 4]);
        for &c in &children {
            p.tree.set_measured(c, true);
        }
        leaves.extend(children);
    }
    let area = Rect::new(0., 0., 300., 2000.);
    let run = |p: &mut Page, area| {
        let mut calls = 0;
        let count = |tag, limit| {
            calls += 1;
            text(tag + 30, limit)
        };
        let changed = p.tree.compute(p.root, area, 1., false, count).len();
        (changed, calls)
    };
    assert!(run(&mut p, area).1 >= 400);
    assert_eq!(run(&mut p, area), (0, 0));
    p.tree.remeasure(leaves[7]);
    assert_eq!(run(&mut p, area), (0, 2), "same size");
    // A wider window moves nothing here, and only rows get wider.
    let (changed, calls) = run(&mut p, Rect::new(0., 0., 310., 2000.));
    assert_eq!((changed, calls), (51, 0));
    p.tree.set_style(leaves[0], sized(35., 10.));
    assert_eq!(run(&mut p, Rect::new(0., 0., 310., 2000.)), (4, 0));
}

#[test]
fn invalid_input_is_rejected() {
    let mut tree = LayoutTree::default();
    let bad: [fn(&mut Layout); 12] = [
        |l| l.gap.0 = f32::NAN,
        |l| l.gap.1 = -1.,
        |l| l.padding.end = f32::INFINITY,
        |l| l.width = Length::Px(f32::NAN),
        |l| l.height = Length::Part(-0.1),
        |l| l.max_height = Some(2e9),
        |l| l.aspect = Some(0.),
        |l| l.grow = f32::NAN,
        |l| l.columns = vec![GridTrack::Fraction(0.)],
        |l| l.span = (0, 1),
        |l| l.cell = Some((9999, 0)),
        |l| {
            l.absolute = Some(Insets {
                top: Some(f32::NAN),
                ..Default::default()
            })
        },
    ];
    let good = tree.insert(Layout::default(), 0).unwrap();
    for change in bad {
        let mut style = Layout::default();
        change(&mut style);
        assert!(!style.valid());
        assert_eq!(tree.insert(style.clone(), 0), None);
        assert!(!tree.set_style(good, style));
    }
    assert_eq!(tree.style(good), Some(&Layout::default()));
    for area in [f32::NAN, f32::INFINITY] {
        let area = Rect::new(0., 0., area, 10.);
        assert!(tree.compute(good, area, 1., false, text).is_empty());
    }
    let area = Rect::new(0., 0., 10., 10.);
    assert!(tree.compute(good, area, f32::NAN, false, text).is_empty());
    tree.set_measured(good, true);
    tree.compute(good, area, 1., false, |_, _| (f32::NAN, f32::INFINITY));
    assert_eq!(tree.rect(good), Some(area));

    // Identities and shape.
    let child = tree.insert(Layout::default(), 0).unwrap();
    assert!(tree.set_children(good, &[child]));
    assert!(!tree.set_children(child, &[good]) && !tree.set_children(good, &[good]));
    assert!(!tree.set_children(good, &[child, child]));
    assert_eq!(tree.parent(child), Some(good));
    assert!(tree.remove(good) && !tree.remove(good));
    assert_eq!((tree.parent(child), tree.len()), (None, 1));
    let reused = tree.insert(Layout::default(), 0).unwrap();
    assert!(reused != good && tree.rect(good).is_none());
}

#[test]
fn deep_trees_need_no_stack() {
    let small = std::thread::Builder::new().stack_size(256 * 1024);
    let run = || {
        let mut p = Page::new(Layout::column(0.));
        let mut at = p.root;
        for i in 0..100_000 {
            let style = if i % 2 == 0 {
                Layout::row(1.)
            } else {
                Layout::grid([], 1.)
            };
            at = p.add(at, vec![style])[0];
        }
        p.tree.set_measured(at, true);
        p.run(300., 300.);
        assert_eq!(p.tree.rect(at).unwrap().w, 0.);
        p.tree.set_style(at, sized(30., 7.));
        p.run(300., 300.);
        assert_eq!(p.tree.rect(at).unwrap().h, 7.);
    };
    small.spawn(run).unwrap().join().unwrap();
}

/// `calm` leaves out what may make content larger than its parent.
fn random_style(r: &mut Rng, calm: bool) -> Layout {
    let place = [Place::Stretch, Place::Start, Place::Center, Place::End];
    let length = |r: &mut Rng| match r.below(8) {
        0 => Length::Px(r.pick(&[0., 10.3, 60., 200.])),
        1 if !calm => Length::Part(r.pick(&[0., 0.3, 1., 1.5])),
        _ => Length::Auto,
    };
    let limit = |r: &mut Rng| (r.below(8) == 0).then(|| r.pick(&[0., 13.7, 80.]));
    let track = |r: &mut Rng| match r.below(3) {
        0 => GridTrack::Auto,
        1 => GridTrack::Fixed(33.3),
        _ => GridTrack::Fraction(r.pick(&[1., 2.5])),
    };
    let mut s = Layout {
        display: r.pick(&[Display::Row, Display::Column, Display::Grid, Display::Stack]),
        wrap: !calm && r.below(4) == 0,
        gap: (r.pick(&[0., 1.7]), r.pick(&[0., 3.])),
        justify: r.pick(&[
            Justify::Start,
            Justify::Center,
            Justify::End,
            Justify::Between,
            Justify::Around,
            Justify::Evenly,
        ]),
        align: r.pick(&place),
        columns: (0..r.below(4)).map(|_| track(r)).collect(),
        rows: (0..r.below(3)).map(|_| track(r)).collect(),
        width: length(r),
        height: length(r),
        grow: r.pick(&[0., 0., 1., 2.3]),
        shrink: r.pick(&[0., 1., 1.]),
        align_self: (r.below(3) == 0).then(|| r.pick(&place)),
        justify_self: r.pick(&place),
        ..Default::default()
    };
    s.padding.start = r.pick(&[0., 4.4]);
    s.padding.bottom = r.pick(&[0., 2.]);
    if r.below(3) == 0 && !calm {
        s.span = (r.pick(&[1, 2, 3]), r.pick(&[1, 2]));
    }
    if !calm {
        (s.min_width, s.max_width) = (limit(r), limit(r));
        (s.min_height, s.max_height) = (limit(r), limit(r));
        s.scroll = r.below(6) == 0;
        s.basis = length(r);
        s.aspect = (r.below(8) == 0).then(|| r.pick(&[0.5, 1.6]));
        s.cell = (r.below(9) == 0).then(|| (r.below(4) as u16, r.below(3) as u16));
        s.absolute = (r.below(9) == 0).then(|| Insets {
            start: limit(r),
            top: limit(r),
            end: limit(r),
            bottom: limit(r),
        });
    }
    s
}

/// Owner's description from which a tree can be built again.
#[derive(Clone)]
struct Model {
    id: LayoutId,
    style: Layout,
    parent: Option<usize>,
    text: u64,
    offset: f64,
}

#[test]
fn incremental_layout_equals_a_new_one() {
    for seed in 1..=400 {
        let mut r = Rng::new(seed);
        let mut tree = LayoutTree::default();
        let mut models: Vec<Model> = Vec::new();
        let add = |tree: &mut LayoutTree, r: &mut Rng, models: &mut Vec<Model>| {
            let mut style = random_style(r, false);
            let index = models.len();
            let parent = (index > 0).then(|| r.below(index));
            if index == 0 {
                style.absolute = None;
            }
            // The tag leads to the text, which may change.
            let id = tree.insert(style.clone(), index as u64).unwrap();
            tree.set_measured(id, true);
            models.push(Model {
                id,
                style,
                parent,
                text: r.below(150) as u64,
                offset: 0.,
            });
            if let Some(parent) = parent {
                adopt(tree, models, parent);
            }
        };
        for _ in 0..r.below(30) + 2 {
            add(&mut tree, &mut r, &mut models);
        }
        let mut area = Rect::new(3.3, 0., 300., 200.);
        let (mut scale, mut mirrored) = (1.25, false);
        for step in 0..25 {
            for _ in 0..r.below(3) {
                let i = r.below(models.len());
                match r.below(9) {
                    0 => area.w = r.pick(&[0., 80., 300., 333.3]),
                    1 => area.h = r.pick(&[50., 200.]),
                    2 if r.below(4) == 0 => scale = r.pick(&[1., 1.25, 1.5]),
                    3 if r.below(4) == 0 => mirrored = !mirrored,
                    4 => add(&mut tree, &mut r, &mut models),
                    5 | 6 => {
                        models[i].text = r.below(150) as u64;
                        tree.remeasure(models[i].id);
                    }
                    7 => {
                        models[i].offset = r.pick(&[0., 17.3, 90.]);
                        tree.set_offset(models[i].id, models[i].offset);
                    }
                    _ => {
                        let mut style = random_style(&mut r, false);
                        if i == 0 {
                            style.absolute = None;
                        }
                        assert!(tree.set_style(models[i].id, style.clone()));
                        models[i].style = style;
                    }
                }
            }
            let measure = |tag: u64, limit| text(models[tag as usize].text, limit);
            tree.compute(models[0].id, area, scale, mirrored, measure);
            // The offset that is in effect belongs to the state as well.
            for m in &mut models {
                m.offset = tree.offset(m.id).unwrap().into();
            }
            let models = &models;
            let mut fresh = LayoutTree::default();
            let ids: Vec<_> = (models.iter().enumerate())
                .map(|(i, m)| {
                    let id = fresh.insert(m.style.clone(), i as u64).unwrap();
                    fresh.set_measured(id, true);
                    id
                })
                .collect();
            for i in 0..models.len() {
                let children = |c: &usize| models[*c].parent == Some(i);
                let children: Vec<_> = (0..models.len()).filter(children).collect();
                let children: Vec<_> = children.iter().map(|&c| ids[c]).collect();
                assert!(fresh.set_children(ids[i], &children));
            }
            let measure = |tag: u64, limit| text(models[tag as usize].text, limit);
            fresh.compute(ids[0], area, scale, mirrored, measure);
            for (m, &id) in models.iter().zip(&ids) {
                fresh.set_offset(id, m.offset);
            }
            fresh.compute(ids[0], area, scale, mirrored, measure);
            for (i, m) in models.iter().enumerate() {
                let (a, b) = (tree.rect(m.id).unwrap(), fresh.rect(ids[i]).unwrap());
                assert_eq!(a, b, "node {i}, seed {seed}, step {step}");
                let all = [a.x, a.y, a.w, a.h];
                assert!(all.iter().all(|v| v.is_finite()) && a.w >= 0. && a.h >= 0.);
            }
        }
    }
}
fn adopt(tree: &mut LayoutTree, models: &[Model], parent: usize) {
    let children = models.iter().filter(|m| m.parent == Some(parent));
    let children: Vec<_> = children.map(|m| m.id).collect();
    assert!(tree.set_children(models[parent].id, &children));
}

#[test]
fn children_stay_inside_and_siblings_touch() {
    let mut checked = 0;
    for seed in 1..=3000 {
        let mut r = Rng::new(seed);
        let mut tree = LayoutTree::default();
        let mut nodes: Vec<(LayoutId, Layout, Option<usize>)> = Vec::new();
        for i in 0..r.below(25) + 2 {
            let mut style = random_style(&mut r, true);
            if i == 0 {
                style.width = Length::Auto;
                style.height = Length::Auto;
            }
            let id = tree.insert(style.clone(), r.below(200) as u64).unwrap();
            tree.set_measured(id, true);
            nodes.push((id, style, (i > 0).then(|| r.below(i))));
        }
        for i in 0..nodes.len() {
            let children = nodes.iter().filter(|n| n.2 == Some(i));
            let children: Vec<_> = children.map(|n| n.0).collect();
            tree.set_children(nodes[i].0, &children);
        }
        let scale = r.pick(&[1., 1.25, 1.5, 1.7]);
        let area = Rect::new(0.3, 0.7, 3e4, 3e4);
        tree.compute(nodes[0].0, area, scale, r.below(2) == 0, text);
        for (i, (id, _, parent)) in nodes.iter().enumerate() {
            let rect = tree.rect(*id).unwrap();
            for edge in [rect.x, rect.y, rect.x + rect.w, rect.y + rect.h] {
                let px = edge * scale;
                assert!((px - px.round()).abs() < 0.02, "whole pixels");
            }
            // A size of its own may be too small for the content, and fixed
            // tracks as well.
            let mut above = *parent;
            let mut fits = true;
            while let Some(p) = above {
                let s = &nodes[p].1;
                let fixed = |t: &GridTrack| matches!(t, GridTrack::Fixed(_));
                fits &= s.width == Length::Auto && s.height == Length::Auto;
                let grid = s.display == Display::Grid;
                fits &= !(grid && s.columns.iter().chain(&s.rows).any(fixed));
                above = nodes[p].2;
            }
            let Some(p) = parent.filter(|_| fits) else {
                continue;
            };
            checked += 1;
            let outer = tree.rect(nodes[p].0).unwrap();
            let slack = 0.02;
            assert!(
                rect.x >= outer.x - slack
                    && rect.y >= outer.y - slack
                    && rect.x + rect.w <= outer.x + outer.w + slack
                    && rect.y + rect.h <= outer.y + outer.h + slack,
                "node {i} {rect:?} in {outer:?}, seed {seed}"
            );
        }
        for (i, (_, style, _)) in nodes.iter().enumerate() {
            let gapless = style.display == Display::Column
                && style.gap.1 == 0.
                && matches!(style.justify, Justify::Start | Justify::Center);
            let children = nodes.iter().filter(|n| n.2 == Some(i) && gapless);
            let children: Vec<_> = children.map(|n| tree.rect(n.0).unwrap()).collect();
            for pair in children.windows(2) {
                let gap = pair[1].y - (pair[0].y + pair[0].h);
                assert!(gap.abs() * scale < 0.02, "gap {gap}, seed {seed}");
            }
        }
    }
    assert!(checked > 5000, "{checked}");
}

/// `cargo test --release -p nativyra-layout -- --ignored --nocapture`
#[test]
#[ignore = "benchmark"]
fn benchmark() {
    use std::time::Instant;
    for count in [1_000usize, 10_000] {
        let mut p = Page::new(Layout {
            scroll: true,
            ..Layout::column(2.)
        });
        // Rows of a caption, a stretching field and two buttons.
        let rows = p.add(p.root, vec![Layout::row(4.); count / 5]);
        let (mut leaves, mut measured) = (Vec::new(), Vec::new());
        for &row in &rows {
            let styles = vec![
                sized(120., 20.),
                Layout::grow(),
                Layout::default(),
                Layout::default(),
            ];
            let children = p.add(row, styles);
            for &c in &children[1..] {
                p.tree.set_measured(c, true);
            }
            measured.extend(&children[1..]);
            leaves.push(children[2]);
        }
        let mut time = |name: &str, change: &mut dyn FnMut(&mut Page, usize) -> f32| {
            let mut times: Vec<_> = (0..101)
                .map(|i| {
                    let start = Instant::now();
                    let w = change(&mut p, i);
                    let area = Rect::new(0., 0., w, 900.);
                    let measure = |tag: u64, limit| text(tag + 60, limit);
                    let changed = p.tree.compute(p.root, area, 1.5, false, measure).len();
                    (start.elapsed(), changed)
                })
                .collect();
            times.sort();
            println!(
                "{count:>6} {name:<14} {:?}, {} moved",
                times[50].0, times[50].1
            );
        };
        time("everything", &mut |p, i| {
            for id in measured.iter().copied() {
                p.tree.remeasure(id);
            }
            800. + (i % 2) as f32
        });
        time("resize", &mut |_, i| 800. + (i % 2) as f32);
        time("one leaf", &mut |p, i| {
            let w = 50. + (i % 2) as f32;
            p.tree.set_style(leaves[i % leaves.len()], sized(w, 20.));
            800.
        });
        time("one height", &mut |p, i| {
            let h = 20. + (i % 2) as f32;
            p.tree.set_style(leaves[0], sized(50., h));
            800.
        });
        time("scroll", &mut |p, i| {
            p.tree.set_offset(p.root, (i % 7) as f64 * 40.);
            800.
        });
        time("nothing", &mut |_, _| 800.);
    }
}
