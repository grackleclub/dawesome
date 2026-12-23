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
            line.spans.first().is_some_and(|span| {
                !span.content.starts_with(' ') && span.style.add_modifier.contains(Modifier::BOLD)
            })
        })
        .map(Line::to_string)
        .collect();
    assert_eq!(heads, ["NAVIGATE", "VIEW", "DIAGNOSTICS", "INSTRUMENT"]);
}

#[test]
fn instrument_lists_play_stop_each_octave_then_the_notes() {
    let keymap = layout("qwerty");
    let rows = section(&lines(&keymap, &the_look()), "INSTRUMENT");
    let keys = |line: &String| line.split("   ").next().unwrap().trim().to_string();
    let ranked = |keys: &[Key]| {
        keys.iter()
            .map(|key| key.name())
            .collect::<Vec<_>>()
            .join("  ")
    };
    assert_eq!(keys(&rows[0]), ranked(&keymap.navigate.instrument));
    assert_eq!(keys(&rows[1]), ranked(&keymap.stop));
    assert_eq!(keys(&rows[2]), ranked(&keymap.octave_down));
    assert_eq!(keys(&rows[3]), ranked(&keymap.octave_up));
    assert_eq!(rows[4].trim(), "notes");
    let indented: Vec<String> = notes(&keymap)
        .into_iter()
        .map(|row| format!("  {row}"))
        .collect();
    assert_eq!(rows[5..], indented[..]);
}

#[test]
fn a_scene_with_no_keyboard_lists_no_notes() {
    let mut keymap = layout("qwerty");
    keymap.notes.clear();
    assert!(notes(&keymap).is_empty());
    let rows = section(&lines(&keymap, &the_look()), "INSTRUMENT");
    assert!(rows.iter().all(|row| row.trim() != "notes"), "{rows:?}");
}

#[test]
fn every_key_in_help_is_bold_in_the_key_color() {
    let look = the_look();
    let keyed: Vec<Style> = lines(&stock(), &look)
        .iter()
        .flat_map(|line| line.spans.clone())
        .filter(|span| span.style.fg == Some(look.color.popup_key))
        .map(|span| span.style)
        .collect();
    assert!(!keyed.is_empty());
    assert!(keyed
        .iter()
        .all(|style| style.add_modifier.contains(Modifier::BOLD)));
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
    over_from(height, 0)
}

fn over_from(height: u16, top: usize) -> (Buffer, Rect) {
    let mut placed = Rect::default();
    let buffer = drawn_buffer(80, height, |frame| {
        let area = frame.area();
        frame.render_widget(pane(), area);
        placed = overlay(frame, area, &stock(), &the_look(), top).0;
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
fn help_sits_inside_the_pane_and_shrinks_to_fit() {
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

/// The marks on the box's top and bottom borders, where more lies.
fn marks(buffer: &Buffer, placed: Rect) -> (bool, bool) {
    let x = placed.right() - 2;
    (
        buffer[(x, placed.y)].symbol() == "▴",
        buffer[(x, placed.bottom() - 1)].symbol() == "▾",
    )
}

#[test]
fn help_that_does_not_fit_shows_a_window_of_it_and_marks_more() {
    let all = lines(&stock(), &the_look());
    let packed: Vec<String> = all
        .iter()
        .filter(|line| line.width() > 0)
        .map(|line| line.to_string().trim_end().to_string())
        .collect();
    let (buffer, placed) = over_from(16, 0);
    let rows: Vec<String> = body(&buffer, placed)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(rows, packed[..rows.len()]);
    assert_eq!(marks(&buffer, placed), (false, true));

    let (buffer, placed) = over_from(16, 3);
    let rows: Vec<String> = body(&buffer, placed)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(rows, packed[3..3 + rows.len()]);
    assert_eq!(marks(&buffer, placed), (true, true));

    // past the end it shows the last page
    let (buffer, placed) = over_from(16, usize::MAX);
    let rows: Vec<String> = body(&buffer, placed)
        .into_iter()
        .map(|(text, _)| text)
        .collect();
    assert_eq!(rows, packed[packed.len() - rows.len()..]);
    assert_eq!(marks(&buffer, placed), (true, false));

    let (buffer, placed) = over(50);
    assert_eq!(marks(&buffer, placed), (false, false));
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
fn help_says_shift_tab_and_documents_no_click_or_scene_row() {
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
    assert!(navigate.iter().all(|line| {
        let line = line.trim_start();
        !line.starts_with(&format!("{up} {select} ")) && !line.starts_with("click")
    }));
}

#[test]
fn help_draws_its_keys_bold_and_their_words_plain() {
    let look = the_look();
    let (buffer, placed) = over(50);
    let keys: Vec<&ratatui::buffer::Cell> = (placed.y + 1..placed.bottom() - 1)
        .flat_map(|y| (placed.x + 1..placed.right() - 1).map(move |x| (x, y)))
        .map(|at| &buffer[at])
        .filter(|cell| cell.symbol() != " " && cell.fg == look.color.popup_key)
        .collect();
    assert!(!keys.is_empty());
    assert!(keys
        .iter()
        .all(|cell| cell.modifier.contains(Modifier::BOLD)));
    let (x, y) = cell_of(&buffer, "? or /  close");
    assert!(buffer[(x, y)].modifier.contains(Modifier::BOLD));
    let word = &buffer[(x + 8, y)];
    assert_eq!(word.symbol(), "c");
    assert!(!word.modifier.contains(Modifier::BOLD));
}
