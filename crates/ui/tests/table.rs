//! Tables as a window drives them: pointer, keys, events and drawing.
use accesskit::{Action, NodeId, Role, Toggled};
use nativyra_layout::Track;
use nativyra_ui::*;
use std::collections::HashMap;

const HEADER: f32 = 28.;
const ROW: f32 = 20.;

/// A window with one table over numbered rows.
struct App {
    ui: Ui,
    text: Text,
    v: Viewport,
    table: Table,
    /// Edited cells.
    data: HashMap<(u64, usize), String>,
    /// Cells filled since the last look.
    filled: usize,
}
impl App {
    fn new(columns: Vec<Column>, rows: impl Into<RowKeys>) -> Self {
        let mut ui = Ui::default();
        let mut table = Table::new(&mut ui, None, ROW).unwrap();
        table.set_mode(&mut ui, SelectionMode::Multiple);
        table.set_columns(&mut ui, columns);
        table.layout(&mut ui, Rect::new(0., 0., 414., 228.));
        table.set_rows(rows);
        let mut app = Self {
            ui,
            text: Text::default(),
            v: Viewport::new(414, 228, 1.).unwrap(),
            table,
            data: HashMap::new(),
            filled: 0,
        };
        app.frame();
        app
    }
    fn cell(data: &HashMap<(u64, usize), String>, key: u64, column: usize) -> String {
        let made = || format!("r{key} c{column}");
        data.get(&(key, column)).cloned().unwrap_or_else(made)
    }
    fn frame(&mut self) {
        // The second pass delivers measured widths.
        for _ in 0..2 {
            let (data, filled) = (&self.data, &mut self.filled);
            self.table.show(&mut self.ui, |row, column, cell| {
                *filled += 1;
                cell.text(Self::cell(data, row.key, column));
            });
            self.ui.layout(&mut self.text, self.v);
            while let Some(event) = self.ui.next_event() {
                self.table.control(&mut self.ui, &event);
            }
        }
        self.ui.scene(self.v, &mut self.text);
    }
    fn send(&mut self, input: Input) -> bool {
        let response = self.ui.input(input);
        while let Some(event) = self.ui.next_event() {
            self.table.control(&mut self.ui, &event);
        }
        response.activated.is_some()
    }
    fn click(&mut self, x: f32, y: f32) {
        self.click_with(x, y, "", 1);
    }
    fn click_with(&mut self, x: f32, y: f32, held: &str, clicks: u32) {
        self.ui.set_modifiers(held_keys(held));
        self.ui.set_clicks(clicks);
        self.send(Input::Move(x, y));
        self.send(Input::Down);
        if let Some(id) = self.ui.pressed() {
            self.table.drag_to(&mut self.ui, id, x, y);
        }
        self.send(Input::Up);
        self.table.release();
        self.frame();
    }
    fn click_row(&mut self, row: usize, held: &str) {
        self.click_with(60., HEADER + ROW * (row as f32 + 0.5), held, 1);
    }
    fn drag(&mut self, from: (f32, f32), to: (f32, f32)) {
        self.send(Input::Move(from.0, from.1));
        self.send(Input::Down);
        let id = self.ui.pressed().unwrap();
        self.table.drag_to(&mut self.ui, id, from.0, from.1);
        assert_eq!(self.ui.pressed(), Some(id));
        for i in 1..=8 {
            let part = i as f32 / 8.;
            let x = from.0 + (to.0 - from.0) * part;
            let y = from.1 + (to.1 - from.1) * part;
            self.send(Input::Move(x, y));
            self.table.drag_to(&mut self.ui, id, x, y);
            // Windows only forward the pointer while this stays pressed.
            assert_eq!(self.ui.pressed(), Some(id));
            self.frame();
            assert_eq!(self.ui.pressed(), Some(id));
        }
        self.send(Input::Up);
        self.table.release();
        self.frame();
    }
    fn key(&mut self, key: Press, held: &str) -> bool {
        let used = self.table.key(&mut self.ui, key, held_keys(held));
        while let Some(event) = self.ui.next_event() {
            self.table.control(&mut self.ui, &event);
        }
        self.frame();
        used
    }
    fn focus(&mut self) {
        self.send(Input::Focus(self.table.body()));
    }
    fn selected(&self) -> Vec<u64> {
        self.table.selected_keys().collect()
    }
    fn changes(&mut self) -> Vec<TableChange> {
        std::iter::from_fn(|| self.table.next_change()).collect()
    }
    fn nodes(&self) -> HashMap<NodeId, accesskit::Node> {
        let all = self.ui.semantics(self.v, "");
        all.nodes.into_iter().collect()
    }
    fn rows(&self) -> Vec<accesskit::Node> {
        let nodes = self.nodes();
        let mut rows: Vec<_> = nodes
            .into_values()
            .filter(|n| n.role() == Role::Row)
            .collect();
        rows.sort_by_key(|n| n.row_index());
        rows
    }
}
fn held_keys(held: &str) -> Modifiers {
    Modifiers {
        shift: held.contains("shift"),
        command: held.contains("ctrl"),
        alt: false,
    }
}
fn fixed(widths: &[f32]) -> Vec<Column> {
    let column = |(i, &w): (usize, &f32)| {
        Column::new(format!("C{i}"), Track::new(w, w, 0.).unwrap()).resizable(30. ..=300.)
    };
    widths.iter().enumerate().map(column).collect()
}

#[test]
fn clicks_select_like_a_file_list() {
    let mut a = App::new(fixed(&[100., 100.]), vec![70u64, 10, 60, 20, 50, 30]);
    a.click_row(1, "");
    assert_eq!(
        (a.selected(), a.changes()),
        (vec![10], vec![TableChange::Selection])
    );
    a.click_row(1, "");
    assert_eq!(a.changes(), [], "nothing new");
    a.click_row(3, "shift");
    assert_eq!(a.selected(), [10, 20, 60], "rows 1 to 3");
    a.click_row(0, "shift");
    assert_eq!(a.selected(), [10, 70], "the anchor stays");
    a.click_row(4, "ctrl");
    a.click_row(0, "ctrl");
    assert_eq!(a.selected(), [10, 50]);
    a.click_row(2, "ctrl shift");
    assert_eq!(a.selected(), [10, 50, 60, 70], "adds rows 0 to 2");
    assert_eq!(a.table.current().unwrap().key, 60);
    a.table.select_key(20);
    assert_eq!(a.table.selected(), Some(3));
    a.changes();
    a.table.clear_selection();
    assert!(
        a.changes().is_empty(),
        "only the user's changes are reported"
    );

    a.table.set_mode(&mut a.ui, SelectionMode::Single);
    a.click_row(1, "");
    a.click_row(3, "ctrl shift");
    assert_eq!(a.selected(), [20]);
    a.table.set_mode(&mut a.ui, SelectionMode::None);
    a.table.clear_selection();
    a.click_row(2, "");
    assert_eq!((a.selected(), a.table.current().unwrap().key), (vec![], 60));
}

#[test]
fn keys_move_extend_and_toggle() {
    let mut a = App::new(fixed(&[100.]), 1000);
    assert!(!a.key(Press::Down, ""), "needs the focus");
    a.focus();
    assert!(a.key(Press::Down, "") && a.key(Press::Down, ""));
    a.key(Press::Down, "shift");
    a.key(Press::Down, "shift");
    assert_eq!(a.selected(), [1, 2, 3]);
    a.key(Press::Down, "ctrl");
    a.key(Press::Down, "ctrl");
    assert_eq!(
        (a.selected().len(), a.table.current().unwrap().index),
        (3, 5)
    );
    a.key(Press::Char(' '), "ctrl");
    assert_eq!(a.selected(), [1, 2, 3, 5]);
    a.key(Press::PageDown, "");
    // Nine whole rows fit, and one stays in view.
    assert_eq!(a.selected(), [14]);
    a.key(Press::PageUp, "");
    assert_eq!(a.selected(), [5]);
    a.key(Press::End, "shift");
    assert_eq!(a.table.selected_count(), 995);
    a.key(Press::Home, "");
    assert_eq!(a.selected(), [0]);
    a.key(Press::Char('a'), "ctrl");
    assert_eq!(a.table.selected_count(), 1000);
    a.changes();
    a.key(Press::Char('c'), "ctrl");
    a.key(Press::Enter, "");
    let open = TableChange::Open { key: 0 };
    assert_eq!(a.changes(), [TableChange::Copy, open]);
    assert!(!a.key(Press::Char('x'), "ctrl"));
}

#[test]
fn selection_follows_rows_through_sorting_filtering_and_deleting() {
    let mut a = App::new(fixed(&[100.]), (0..100u64).collect::<Vec<_>>());
    a.click_row(3, "");
    a.click_row(5, "ctrl");
    let body = a.table.body();
    let row = |a: &App, index: usize| {
        a.ui.children(body)
            .find(|&id| a.table.event(id) == Some(TableEvent::Row(index)))
    };
    let control = row(&a, 5);
    a.table
        .set_rows((0..100u64).map(|i| (i + 95) % 100).collect::<Vec<_>>());
    a.frame();
    assert_eq!(a.selected(), [3, 5]);
    assert_eq!(a.table.current().unwrap(), Row { index: 10, key: 5 });
    assert_eq!(row(&a, 10), control, "the control moved with its row");
    let marked = |a: &mut App| -> Vec<usize> {
        let selected = |r: &accesskit::Node| r.is_selected() == Some(true);
        let rows = a.rows().into_iter().filter(selected);
        rows.map(|r| r.row_index().unwrap()).collect()
    };
    assert_eq!(marked(&mut a), [8, 10]);
    // Filtering hides row 5 without deselecting it.
    a.table.set_rows(vec![1u64, 3, 7]);
    a.frame();
    assert_eq!((marked(&mut a), a.table.selected_count()), (vec![1], 2));
    assert_eq!(a.table.current(), None);
    a.table.set_rows((0..100u64).collect::<Vec<_>>());
    a.frame();
    assert_eq!(marked(&mut a), [3, 5]);
    // Deleting forgets it.
    a.table
        .set_rows((0..100u64).filter(|&k| k != 3).collect::<Vec<_>>());
    a.table.prune();
    assert_eq!(a.selected(), [5]);
}

#[test]
fn a_million_rows_cost_what_is_on_screen() {
    let mut a = App::new(fixed(&[100., 100.]), 1_000_000);
    a.focus();
    a.key(Press::Char('a'), "ctrl");
    assert_eq!(a.table.selected_count(), 1_000_000);
    a.click_with(60., 130., "ctrl", 1);
    assert_eq!(a.table.selected_count(), 999_999);
    assert!(a.ui.children(a.table.body()).count() <= 12);
    a.filled = 0;
    a.table.scroll(f64::from(ROW));
    a.frame();
    assert_eq!(a.filled, 2, "one new row with two cells");
    a.frame();
    assert_eq!(a.filled, 2, "nothing changed");
    a.table.refresh_row(30);
    a.table.refresh_row(3);
    a.frame();
    assert_eq!(a.filled, 4, "only the row on screen");
    a.key(Press::End, "");
    assert_eq!(a.table.visible().end, 1_000_000);
    assert!(a.filled < 40);
}

#[test]
fn columns_scroll_and_only_visible_ones_are_filled() {
    let widths = vec![100.; 200];
    let mut columns = fixed(&widths);
    columns[7] = columns[7].clone().pinned();
    let mut a = App::new(columns, 50);
    // One pinned and three others, on eleven rows with one spare.
    let rows = a.ui.children(a.table.body()).count();
    assert_eq!(a.filled, rows * 4);
    let heads = |a: &mut App| -> Vec<String> {
        let mut heads: Vec<_> = a
            .nodes()
            .into_values()
            .filter(|n| n.role() == Role::ColumnHeader)
            .map(|n| (n.bounds().unwrap().x0 as i64, n.label().unwrap().to_owned()))
            .collect();
        heads.sort();
        heads.into_iter().map(|h| h.1).collect()
    };
    assert_eq!(heads(&mut a)[0], "C7");
    assert!(heads(&mut a).len() <= 5);
    let names = a.rows()[0].label().unwrap().to_owned();
    assert!(names.contains("r0 c7") && names.contains("r0 c0"));
    assert!(a.table.scroll_sideways(&mut a.ui, 1000.));
    a.frame();
    assert_eq!(a.table.offset().1, 1000.);
    let shown = heads(&mut a);
    assert!(
        shown.contains(&"C7".into()) && shown.contains(&"C11".into()),
        "{shown:?}"
    );
    assert!(!shown.contains(&"C0".into()));
    // The header under the pointer is the one that is drawn there.
    a.click(150., 10.);
    let sorted = TableChange::Sort {
        column: 11,
        descending: false,
    };
    assert_eq!(a.changes(), [sorted]);
    a.click(50., 10.);
    assert_eq!(
        a.table.sort(),
        Some((7, false)),
        "pinned header stays on top"
    );
    assert_eq!(a.table.column_at(&a.ui, 150.), Some(11));
    // Dragging the bar to its end shows the last column.
    a.drag((110., 221.), (413., 221.));
    assert!(heads(&mut a).contains(&"C199".into()));
    assert!(!a.table.scroll_sideways(&mut a.ui, 10.), "at the end");
}

#[test]
fn dragging_and_double_clicking_a_border_resizes() {
    let mut a = App::new(fixed(&[100., 100.]), 50);
    a.send(Input::Move(99., 10.));
    assert_eq!(a.ui.resizing(), Some(nativyra_layout::Axis::Horizontal));
    a.drag((98., 10.), (148., 10.));
    assert_eq!(a.table.width(0), Some(150.));
    let resized = TableChange::Resized {
        column: 0,
        width: 150.,
    };
    assert_eq!(a.changes(), [resized]);
    a.drag((149., 10.), (2., 10.));
    assert_eq!(a.table.width(0), Some(30.), "the minimum");
    a.drag((29., 10.), (400., 10.));
    assert_eq!(a.table.width(0), Some(300.), "the maximum");
    assert_eq!(a.table.sort(), None, "a drag does not sort");
    a.data
        .insert((2, 0), "a much longer text than others".into());
    a.table.refresh();
    a.frame();
    a.click_with(299., 10., "", 2);
    let fitted = a.table.width(0).unwrap();
    assert!((100. ..280.).contains(&fitted), "{fitted}");
    // Fitted text is not cut and needs no more room.
    let texts = vec![("a much longer text than others".to_owned(), 13.)];
    let id = a.table.id();
    a.ui.measure_texts(id, texts);
    a.ui.layout(&mut a.text, a.v);
    let Some(Event::Measured { width, .. }) = a.ui.next_event() else {
        panic!("measured")
    };
    assert!(fitted >= width + 16. && fitted < width + 19.);
    assert!(a.table.set_width(&mut a.ui, 0, None));
    assert_eq!(a.table.width(0), Some(100.));
    assert!(!a.table.set_width(&mut a.ui, 0, None));
    assert!(!a.table.set_width(&mut a.ui, 9, Some(1.)));
}

#[test]
fn right_to_left_mirrors_columns_bars_and_drags() {
    let mut a = App::new(fixed(&[100.; 8]), 50);
    a.ui.set_direction(Direction::RightToLeft);
    a.table.layout(&mut a.ui, Rect::new(0., 0., 414., 228.));
    a.frame();
    assert_eq!(a.table.column_at(&a.ui, 410.), Some(0));
    a.drag((315., 10.), (265., 10.));
    assert_eq!(a.table.width(0), Some(150.));
    assert!(
        a.table.scroll_sideways(&mut a.ui, -200.),
        "later ones are left"
    );
    assert_eq!(a.table.offset().1, 200.);
}

#[test]
fn cells_are_edited_in_place() {
    let columns = fixed(&[100., 100.]).into_iter().map(Column::editable);
    let mut a = App::new(columns.collect(), 100);
    a.click_with(150., HEADER + ROW * 2.5, "", 2);
    let edit = TableChange::Edit { key: 2, column: 1 };
    assert_eq!(a.changes(), [TableChange::Selection, edit]);
    assert!(a.table.edit(&mut a.ui, 2, 1, "r2 c1"));
    a.frame();
    let (.., field) = a.table.editing().unwrap();
    assert_eq!(a.ui.focused(), Some(field));
    assert_eq!(a.ui.bounds(field), Some(Rect::new(100., 68., 100., 20.)));
    a.ui.edit(Edit::Insert("new"), false);
    // The editor follows its row, and waits while that is out of view.
    a.table.set_rows((0..100u64).rev().collect::<Vec<_>>());
    a.frame();
    assert_eq!(a.ui.bounds(field), Some(Rect::default()));
    assert_eq!(a.changes(), [], "hiding it does not end the edit");
    a.table.reveal(97);
    a.frame();
    assert!(a.ui.bounds(field).unwrap().valid());
    assert_eq!(a.ui.focused(), Some(field));
    assert!(a.key(Press::Enter, ""));
    let edited = TableChange::Edited {
        key: 2,
        column: 1,
        text: "new".into(),
    };
    assert_eq!(a.changes(), [edited, TableChange::Selection]);
    assert_eq!(a.table.current().unwrap().key, 1, "goes on below");
    assert_eq!(a.ui.focused(), Some(a.table.body()));
    // Escape gives up, leaving takes over.
    assert!(a.key(Press::F2, ""));
    a.table.edit(&mut a.ui, 1, 0, "x");
    a.frame();
    a.changes();
    assert!(a.key(Press::Escape, ""));
    assert_eq!((a.changes(), a.table.editing()), (vec![], None));
    a.table.edit(&mut a.ui, 1, 0, "x");
    a.frame();
    a.ui.edit(Edit::Insert("y"), false);
    a.click_row(2, "");
    let edited = TableChange::Edited {
        key: 1,
        column: 0,
        text: "y".into(),
    };
    assert_eq!(a.changes()[0], edited);
    assert!(!a.table.edit(&mut a.ui, 1000, 0, ""), "no such row");
}

#[test]
fn arrows_move_the_current_cell() {
    let columns = fixed(&[150.; 6]).into_iter().map(Column::editable);
    let mut a = App::new(columns.collect(), 100);
    a.focus();
    a.key(Press::Down, "");
    a.key(Press::Right, "");
    a.key(Press::Right, "");
    assert_eq!(a.table.current_column(), 2);
    assert_eq!(a.table.offset().1, 50., "scrolls just enough");
    a.key(Press::End, "");
    assert_eq!((a.table.current_column(), a.table.offset().1), (5, 500.));
    a.key(Press::Home, "");
    assert_eq!((a.table.current_column(), a.table.offset().1), (0, 0.));
    a.key(Press::End, "ctrl");
    assert_eq!(a.table.current().unwrap().index, 99);
}

#[test]
fn check_boxes_select_rows_and_everything() {
    let mut a = App::new(fixed(&[100.]), 30);
    a.table.set_checks(&mut a.ui, true);
    a.frame();
    a.click(16., HEADER + 10.);
    a.click(16., HEADER + 50.);
    assert_eq!(a.selected(), [0, 2]);
    let all = |a: &mut App| {
        let nodes = a.nodes();
        let all = nodes.values().find(|n| n.label() == Some("Select all"));
        all.unwrap().toggled()
    };
    assert_eq!(all(&mut a), Some(Toggled::Mixed));
    a.click(16., 14.);
    assert_eq!(
        (a.table.selected_count(), all(&mut a)),
        (30, Some(Toggled::True))
    );
    a.click(16., HEADER + 30.);
    assert_eq!(
        (a.table.selected_count(), all(&mut a)),
        (29, Some(Toggled::Mixed))
    );
    a.click(16., 14.);
    a.click(16., 14.);
    assert_eq!(
        (a.table.selected_count(), all(&mut a)),
        (0, Some(Toggled::False))
    );
    a.click(80., HEADER + 30.);
    a.click(80., HEADER + 50.);
    assert_eq!(a.selected(), [2], "beside the box a click selects one");
}

#[test]
fn rows_have_their_own_heights() {
    let mut a = App::new(fixed(&[100.]), 100);
    a.table.set_heights([(1, Some(60.)), (5, Some(35.5))]);
    a.frame();
    let body = a.table.body();
    let mut heights: Vec<_> =
        a.ui.children(body)
            .map(|id| a.ui.bounds(id).unwrap())
            .map(|r| (r.y - HEADER, r.h))
            .collect();
    heights.sort_by(|a, b| a.0.total_cmp(&b.0));
    let start = [
        (0., 20.),
        (20., 60.),
        (80., 20.),
        (100., 20.),
        (120., 20.),
        (140., 35.5),
    ];
    assert_eq!(heights[..6], start);
    a.click(60., HEADER + 70.);
    assert_eq!(a.selected(), [1]);
    // A row keeps its height wherever it goes.
    a.table.set_rows((0..100u64).rev().collect::<Vec<_>>());
    a.table.reveal(98);
    a.frame();
    a.click(60., HEADER + 150.);
    assert_eq!(a.selected(), [1]);
    a.table.set_height(1, None);
    a.table.set_height(5, None);
    a.table.scroll(1e9);
    assert_eq!(a.table.offset().0, 2000. - 200.);
}

#[test]
fn context_and_copying() {
    let mut columns = fixed(&[100., 100.]);
    columns[1] = columns[1].clone().pinned();
    let mut a = App::new(columns, 10);
    a.click_row(2, "");
    a.click_row(4, "ctrl");
    let body = a.table.body();
    let row = |a: &App, i| {
        let mut rows = a.ui.children(body);
        rows.find(|&id| a.table.event(id) == Some(TableEvent::Row(i)))
            .unwrap()
    };
    let id = row(&a, 4);
    assert_eq!(a.table.context(id), Some(Row { index: 4, key: 4 }));
    assert_eq!(a.selected(), [2, 4], "the menu is for both");
    let text = a.table.copy_text(|row, column| match column {
        0 => format!("say \"{}\"", row.key),
        _ => "x".into(),
    });
    assert_eq!(text, "x\t\"say \"\"2\"\"\"\nx\t\"say \"\"4\"\"\"");
    let id = row(&a, 7);
    a.table.context(id);
    assert_eq!(a.selected(), [7]);
}

#[test]
fn assistive_technology_gets_selection_focus_and_actions() {
    let mut a = App::new(fixed(&[100., 100.]), 500);
    a.focus();
    a.key(Press::Down, "");
    a.key(Press::Down, "shift");
    let nodes = a.nodes();
    let (id, body) = nodes
        .iter()
        .find(|n| n.1.is_multiselectable())
        .expect("several rows can be selected");
    assert!(body.supports_action(Action::Focus));
    let current = &nodes[&body.active_descendant().expect("a current row")];
    assert_eq!((current.role(), current.row_index()), (Role::Row, Some(1)));
    assert_eq!(current.label(), Some("r1 c0, r1 c1"));
    let update = a.ui.semantics(a.v, "");
    assert_eq!(update.focus, *id);
}

#[test]
fn hostile_arguments_are_harmless() {
    let mut a = App::new(Vec::new(), 0);
    a.focus();
    for key in [
        Press::Down,
        Press::End,
        Press::Right,
        Press::Enter,
        Press::F2,
        Press::Char(' '),
    ] {
        a.key(key, "");
        a.key(key, "ctrl shift");
    }
    a.table.select(Some(5));
    a.table.reveal(usize::MAX);
    a.table.set_heights([
        (0, Some(f32::NAN)),
        (1, Some(-5.)),
        (2, Some(f32::INFINITY)),
    ]);
    a.table.set_rows(vec![7u64; 50]);
    a.table.set_columns(&mut a.ui, fixed(&[0., 1e9]));
    a.frame();
    a.table.scroll(f64::NAN);
    a.table.scroll(f64::INFINITY);
    a.table.scroll_sideways(&mut a.ui, f64::NAN);
    a.table.layout(&mut a.ui, Rect::new(0., 0., 5., 5.));
    a.frame();
    a.table.set_count(usize::MAX);
    a.table.select_all();
    a.frame();
    a.table.layout(&mut a.ui, Rect::new(0., 0., 400., 200.));
    a.frame();
    a.click(60., 60.);
}
