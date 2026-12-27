use super::*;

fn draw(t: &mut Table, ui: &mut Ui) {
    t.draw(ui, |i, cells, row| {
        row.name = format!("Row {i}");
        row.pieces = vec![Piece::text(cells[0], row.name.as_str(), 13., Paint::TEXT)];
    });
}

#[test]
fn cells_and_sorting_are_announced() {
    use accesskit::{Role, SortDirection};
    let mut ui = Ui::default();
    let v = Viewport::new(214, 88, 2.).unwrap();
    let mut t = Table::new(&mut ui, None, 20.).unwrap();
    let track = Track::new(50., 50., 0.).unwrap();
    let columns = ["Name", "Size", "Type"].map(|c| Column::new(c, track));
    t.set_columns(&mut ui, columns.to_vec());
    t.layout(&mut ui, Rect::new(0., 0., 164., 88.));
    t.set_count(500);
    t.set_sort(&mut ui, Some((1, true)));
    assert!(t.scroll(200.));
    let fill = |t: &mut Table, ui: &mut Ui, size: &str| {
        t.draw(ui, |i, cells, row| {
            row.name = format!("File {i}");
            row.pieces = vec![
                Piece::text(cells[0], format!("File {i}"), 13., Paint::TEXT),
                Piece::text(cells[1], size, 13., Paint::TEXT).aligned(Align::End),
                Piece::fill(cells[2], 0., Paint::ACCENT),
            ];
            row.cells = vec![String::new(), String::new(), "Folder".into()];
        });
    };
    fill(&mut t, &mut ui, "1 KB");
    let tree = ui.semantics_update(v, "").unwrap();
    let nodes: HashMap<_, _> = tree.nodes.into_iter().collect();
    let table = &nodes[&t.group.node()];
    assert_eq!(table.role(), Role::Table);
    assert_eq!(
        (table.row_count(), table.column_count()),
        (Some(500), Some(3))
    );
    let heads: Vec<_> = t
        .heads
        .iter()
        .map(|h| &nodes[&h.unwrap().id.node()])
        .collect();
    assert!(heads.iter().all(|h| h.role() == Role::ColumnHeader));
    assert_eq!(heads[1].sort_direction(), Some(SortDirection::Descending));
    assert_eq!(
        (heads[0].sort_direction(), heads[0].label()),
        (None, Some("Name"))
    );

    let id = t.list.row(12).unwrap();
    let row = &nodes[&id.node()];
    assert_eq!((row.role(), row.row_index()), (Role::Row, Some(12)));
    let cells: Vec<_> = row.children().iter().map(|c| &nodes[c]).collect();
    let labels: Vec<_> = cells.iter().map(|c| c.label().unwrap()).collect();
    assert_eq!(labels, ["File 12", "1 KB", "Folder"]);
    assert_eq!(
        (cells[1].role(), cells[1].column_index()),
        (Role::Cell, Some(1))
    );
    let (r, bounds) = (ui.bounds(id).unwrap(), cells[1].bounds().unwrap());
    assert_eq!((bounds.x0, bounds.y0), (116., f64::from(r.y) * 2.));
    // Requests for a cell reach its row.
    let click = ui.access(row.children()[1], accesskit::Action::Click);
    assert_eq!(click.activated, Some(id));

    fill(&mut t, &mut ui, "1 KB");
    let update = ui.semantics_update(v, "").unwrap();
    assert!(update.nodes.is_empty(), "only the focus moved");
    fill(&mut t, &mut ui, "2 KB");
    let rows = t.list.rows().count();
    let update = ui.semantics_update(v, "").unwrap();
    assert_eq!(update.nodes.len(), rows * 4);
}
#[test]
fn selection_scrolling_and_header() {
    let mut ui = Ui::default();
    let mut t = Table::new(&mut ui, None, 20.).unwrap();
    let track = |w| Track::new(w, w, 0.).unwrap();
    let flexible = Track::new(50., f32::INFINITY, 1.).unwrap();
    t.set_columns(
        &mut ui,
        vec![
            Column::new("Name", flexible),
            Column::new("Size", track(80.)).aligned(Align::End),
            Column::new("Share", track(40.)).fixed_order(),
        ],
    );
    t.layout(&mut ui, Rect::new(0., 0., 334., 128.));
    t.set_count(5_000_000);
    t.set_sort(&mut ui, Some((1, true)));
    draw(&mut t, &mut ui);
    assert_eq!(
        t.cells().map(|c| c.w as i32).collect::<Vec<_>>(),
        [184, 64, 24]
    );

    // Header, first row, then the row under the pointer after scrolling.
    ui.input(Input::Move(250., 10.));
    ui.input(Input::Down);
    let id = ui.input(Input::Up).activated.unwrap();
    assert_eq!(t.event(id), Some(TableEvent::Header(1)));
    assert!(t.scroll(1000.));
    draw(&mut t, &mut ui);
    ui.input(Input::Move(20., 30.));
    ui.input(Input::Down);
    let id = ui.input(Input::Up).activated.unwrap();
    assert_eq!(t.event(id), Some(TableEvent::Row(50)));
    assert_eq!(ui.text(id), Some("Row 50"));
    assert_eq!(ui.focused(), None, "rows do not take keyboard focus");

    assert!(t.step(Step::Last));
    draw(&mut t, &mut ui);
    assert_eq!(t.selected(), Some(4_999_999));
    let id = t.list.row(4_999_999).unwrap();
    let r = ui.bounds(id).unwrap();
    assert_eq!((r.y, r.h), (108., 20.));
    t.step(Step::PageUp);
    assert_eq!(t.selected(), Some(4_999_995));
    t.step(Step::First);
    t.step(Step::Up);
    assert_eq!((t.selected(), t.offset), (Some(0), 0.));

    // Shrinking and emptying keeps everything in range.
    t.step(Step::Last);
    t.set_count(3);
    draw(&mut t, &mut ui);
    assert_eq!((t.selected(), t.offset), (None, 0.));
    t.set_count(0);
    draw(&mut t, &mut ui);
    assert!(!t.step(Step::Down));
    assert_eq!(t.list.rows().count(), 0);
}
