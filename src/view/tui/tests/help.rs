use super::*;
use crate::view::tui::help::{lines, notes, overlay};

fn layout(name: &str) -> Keymap {
    crate::script::tests::with_keyboard(&format!(
        "daw.input.keyboard({{ layout = daw.keyboard.{name} }})"
    ))
    .unwrap()
    .keymap
}

fn section(lines: &[Line], head: &str) -> Vec<String> {
    lines
        .iter()
        .map(Line::to_string)
        .skip_while(|line| line != head)
        .skip(1)
        .take_while(|line| !line.is_empty())
        .collect()
}

#[test]
fn help_heads_its_sections_in_order_in_bold() {
    let look = the_look();
    let heads: Vec<String> = lines(&stock(), &look)
        .iter()
        .filter(|line| {
            line.spans
                .iter()
                .any(|span| span.style.add_modifier.contains(Modifier::BOLD))
        })
        .map(Line::to_string)
        .collect();
    assert_eq!(
        heads,
        ["NAVIGATE", "INSTRUMENT", "VIEW", "DIAGNOSTICS", "NOTES"]
    );
}

#[test]
fn help_lists_one_monitor_per_line_by_its_own_key() {
    for name in ["qwerty", "azerty"] {
        let mut keymap = layout(name);
        keymap.navigate.gain = vec![Key::Char('x')];
        let view = section(&lines(&keymap, &the_look()), "VIEW");
        let n = &keymap.navigate;
        let keys: Vec<String> = view
            .iter()
            .map(|line| line.split_whitespace().next().unwrap().to_string())
            .collect();
        let bound =
            [&n.oscilloscope, &n.spectrograph, &n.gain, &n.tuner].map(|keys| keys[0].name());
        assert_eq!(keys, bound, "{name}");
    }
}

#[test]
fn help_lists_each_moves_keys_by_rank() {
    let navigate = section(&lines(&stock(), &the_look()), "NAVIGATE");
    assert!(
        navigate[0].starts_with("  h j k l  ← ↓ ↑ →  "),
        "{navigate:?}"
    );
}

#[test]
fn the_notes_block_draws_the_layouts_rows_staggered() {
    assert_eq!(
        notes(&layout("qwerty")),
        [
            "  1 2 3 4 5 6 7 8 9 0",
            "   q w e r t y u i o p",
            "    a s d f g h j k l ;",
            "     z x c v b n m , .",
        ]
    );
    assert_eq!(
        notes(&layout("dvorak")),
        [
            "  1 2 3 4 5 6 7 8 9 0",
            "   ' , . p y f g c r l",
            "    a o e u i d h t n s",
            "     ; q j k x b m w v",
        ]
    );
}

#[test]
fn the_notes_block_leaves_a_gap_for_a_key_that_does_not_play() {
    let mut keymap = layout("qwerty");
    keymap.notes.remove(&'w');
    keymap.notes.remove(&'.');
    assert_eq!(notes(&keymap)[1], "   q   e r t y u i o p");
    assert_eq!(notes(&keymap)[3], "     z x c v b n m ,");
}

#[test]
fn written_notes_list_in_pitch_order() {
    let mut keymap = keymap();
    keymap.notes = [('b', 62), ('a', 60)].into();
    assert_eq!(notes(&keymap), ["  a b"]);
}

fn over(height: u16) -> (Buffer, Rect) {
    let mut placed = Rect::default();
    let buffer = drawn_buffer(80, height, |frame| {
        let area = frame.area();
        frame.render_widget(pane(), area);
        placed = overlay(frame, area, &stock(), &the_look()).0;
    });
    (buffer, placed)
}

#[test]
fn help_dims_everything_under_it() {
    let look = the_look();
    let (buffer, placed) = over(50);
    let corner = &buffer[(0, 0)];
    assert_eq!(corner.fg, look.color.popup_under);
    assert!(corner.modifier.contains(Modifier::DIM));
    let inside = &buffer[(placed.x + 1, placed.y + 1)];
    assert!(!inside.modifier.contains(Modifier::DIM));
    assert_eq!(inside.bg, look.color.popup_background);
}

#[test]
fn help_sits_inside_the_pane_and_cuts_what_does_not_fit() {
    for height in [50, 16] {
        let (buffer, placed) = over(height);
        let pane = Rect::new(0, 0, 80, height).inner(ratatui::layout::Margin::new(1, 1));
        assert_eq!(placed.intersection(pane), placed, "{height}");
        let (_, y) = cell_of(&buffer, " close");
        assert_eq!(y, placed.bottom() - 2, "{height}");
    }
    let (_, tall) = over(50);
    let (_, short) = over(16);
    assert!(short.height < tall.height);
}

#[test]
fn the_closing_row_names_the_help_and_quit_keys() {
    let (buffer, _) = over(50);
    let (x, y) = cell_of(&buffer, "? or /  close");
    assert_eq!(buffer[(x, y)].fg, the_look().color.shortcut);
    cell_of(&buffer, "ctrl-q  quit");
}

#[test]
fn the_main_pane_offers_help_on_its_top_border() {
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |_| {});
    let top = cells(&buffer, 0, 0, buffer.area.width);
    assert!(top.ends_with(" ? help ┐"), "{top}");
    let x = buffer.area.width - 8;
    assert_eq!(buffer[(x, 0)].symbol(), "?");
    assert_eq!(buffer[(x, 0)].fg, shortcut());
    assert_eq!(hits.target(x, 0), crate::session::Target::Help);
    assert_eq!(hits.target(x + 3, 0), crate::session::Target::Help);
}

/// The lines between the box's title and its closing row.
fn body(buffer: &Buffer, placed: Rect) -> Vec<(String, Style)> {
    (placed.y + 1..placed.bottom() - 2)
        .map(|y| {
            let text = cells(buffer, y, placed.x + 2, placed.right() - 2);
            let x = placed.x + 2 + u16::try_from(text.len() - text.trim_start().len()).unwrap();
            (text.trim_end().to_string(), buffer[(x, y)].style())
        })
        .collect()
}

#[test]
fn help_drops_its_spacers_first_when_short() {
    let all = lines(&stock(), &the_look());
    let filled = all.iter().filter(|line| line.width() > 0).count();
    // the pane's borders, the box's, and the closing row
    let height = u16::try_from(filled + 5).unwrap();
    let (buffer, placed) = over(height);
    let rows = body(&buffer, placed);
    assert_eq!(rows.len(), filled);
    assert!(rows.iter().all(|(text, _)| !text.is_empty()));
}

#[test]
fn cut_help_keeps_each_heading_with_a_row_and_ends_on_more() {
    for height in [24, 16, 9] {
        let (buffer, placed) = over(height);
        let rows = body(&buffer, placed);
        let (last, style) = rows.last().unwrap();
        assert_eq!(last, "… more", "{height}");
        assert!(style.add_modifier.contains(Modifier::DIM), "{height}");
        for pair in rows.windows(2) {
            let heading = pair[0].1.add_modifier.contains(Modifier::BOLD);
            let next_is_row = pair[1].0.starts_with("  ");
            assert!(!heading || next_is_row, "{height}: {pair:?}");
        }
        assert!(rows.iter().all(|(text, _)| !text.is_empty()), "{height}");
    }
    let (buffer, placed) = over(50);
    assert!(body(&buffer, placed)
        .iter()
        .all(|(text, _)| text != "… more"));
}

#[test]
fn under_help_a_click_closes_on_its_hints_or_off_its_box() {
    use crate::session::Target;
    let (buffer, hits, _) = screen_hits(DEFAULT_SCENE, false, |model| {
        model.ui.overlay = crate::session::Overlay::Help;
    });
    let (x, y) = cell_of(&buffer, "? or /  close");
    assert_eq!(hits.target(x, y), Target::Help);
    assert_eq!(hits.target(x + 9, y), Target::Help);
    let (x, y) = cell_of(&buffer, "ctrl-q  quit");
    assert_eq!(hits.target(x, y), Target::Blank);
    let (x, y) = cell_of(&buffer, "NAVIGATE");
    assert_eq!(hits.target(x, y), Target::Blank);
    let top = buffer.area.width - 8;
    assert_eq!(hits.target(top, 0), Target::Help);
    assert_eq!(hits.target(1, 3), Target::Off);
}

#[test]
fn help_says_shift_tab_and_how_to_reach_the_scenes_and_the_mouse() {
    let navigate = section(&lines(&stock(), &the_look()), "NAVIGATE");
    let keys: Vec<&str> = navigate
        .iter()
        .flat_map(|line| line.split_whitespace())
        .collect();
    assert!(keys.contains(&"shift-tab"), "{navigate:?}");
    assert!(!keys.contains(&"backtab"), "{navigate:?}");
    let keymap = stock();
    let up = keymap.navigate.up[0].name();
    let select = keymap.navigate.select[0].name();
    let scenes = navigate
        .iter()
        .find(|line| line.trim_start().starts_with(&format!("{up} {select} ")));
    assert!(scenes.is_some(), "{navigate:?}");
    assert!(navigate
        .iter()
        .any(|line| line.trim_start().starts_with("click")));
}
