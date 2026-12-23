use super::mode::{launched, press, press_key, DEFAULT_SCENE};
use super::*;

/// The default scene with help open, drawn showing `rows` of `lines`.
fn helped(rows: usize, lines: usize) -> Model {
    let mut model = launched(DEFAULT_SCENE);
    press(&mut model, '?');
    assert_eq!(model.ui.overlay, Overlay::Help);
    send(&mut model, Msg::HelpRows { rows, lines });
    model
}

#[test]
fn help_scrolls_by_line_page_and_end() {
    let mut model = helped(5, 20);
    let keymap = model.keyboard.keymap().clone();
    let down = keymap.navigate.down.clone();
    let up = keymap.navigate.up.clone();
    for key in down.iter() {
        let before = model.ui.help.top;
        press_key(&mut model, *key);
        assert_eq!(model.ui.help.top, before + 1, "{key:?}");
    }
    for key in up.iter() {
        let before = model.ui.help.top;
        press_key(&mut model, *key);
        assert_eq!(model.ui.help.top, before - 1, "{key:?}");
    }
    press_key(&mut model, keymap.page_down[0]);
    assert_eq!(model.ui.help.top, 5);
    press_key(&mut model, keymap.scroll_end[0]);
    assert_eq!(model.ui.help.top, 15);
    press_key(&mut model, keymap.navigate.down[0]);
    assert_eq!(model.ui.help.top, 15, "no further than the last page");
    press_key(&mut model, keymap.page_up[0]);
    assert_eq!(model.ui.help.top, 10);
    press_key(&mut model, keymap.scroll_top[0]);
    assert_eq!(model.ui.help.top, 0);
    assert_eq!(model.ui.overlay, Overlay::Help);
}

#[test]
fn the_wheel_scrolls_help_and_nothing_under_it() {
    let mut model = helped(5, 20);
    let log = model.ui.scroll;
    send(&mut model, Msg::Scroll(Target::Help, -3));
    assert_eq!(model.ui.help.top, 3);
    send(&mut model, Msg::Scroll(Target::Help, 1));
    assert_eq!(model.ui.help.top, 2);
    send(&mut model, Msg::Scroll(Target::Help, 9));
    assert_eq!(model.ui.help.top, 0);
    // beside the box it scrolls neither help nor what lies under it
    send(&mut model, Msg::Scroll(Target::Off, -3));
    assert_eq!(model.ui.help.top, 0);
    assert_eq!(model.ui.scroll, log);
}

#[test]
fn scrolling_help_moves_no_focus() {
    let mut model = helped(5, 20);
    let (node, focus, mode) = (model.ui.node, model.ui.focus, model.ui.mode);
    let keymap = model.keyboard.keymap().clone();
    for key in [keymap.navigate.down[0], keymap.scroll_end[0]] {
        assert!(press_key(&mut model, key).is_empty());
    }
    assert_eq!(
        (model.ui.node, model.ui.focus, model.ui.mode),
        (node, focus, mode)
    );
}

#[test]
fn help_reopens_at_its_top_and_a_shorter_draw_pulls_it_back() {
    let mut model = helped(5, 20);
    let end = model.keyboard.keymap().scroll_end[0];
    press_key(&mut model, end);
    send(
        &mut model,
        Msg::HelpRows {
            rows: 10,
            lines: 20,
        },
    );
    assert_eq!(model.ui.help.top, 10);
    press(&mut model, '?');
    press(&mut model, '?');
    assert_eq!(model.ui.help.top, 0);
}

#[test]
fn q_or_a_quit_key_in_help_opens_the_quit_prompt() {
    let quit = launched(DEFAULT_SCENE).keyboard.keymap().quit.clone();
    assert_eq!(quit, [Key::Ctrl('q')]);
    for ctrl in [false, true] {
        let mut model = helped(5, 20);
        assert!(!quits(&mut model, key('q', ctrl)));
        assert_eq!(model.ui.overlay, Overlay::Asking, "{ctrl}");
    }
}

#[test]
fn a_click_on_helps_quit_hint_opens_the_quit_prompt() {
    let mut model = helped(5, 20);
    assert!(!quits(&mut model, Msg::Click(Target::Quit, read())));
    assert_eq!(model.ui.overlay, Overlay::Asking);
}
