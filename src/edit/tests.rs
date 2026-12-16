use super::*;

#[test]
fn opening_the_editor_is_news_and_the_rest_warn() {
    use tracing::Level;
    let opening = Event::Opening {
        editor: "true".to_string(),
        reason: "VISUAL",
    };
    assert_eq!(opening.level(), Level::INFO);
    for event in [
        Event::Outdated,
        Event::SettingsKept,
        Event::FileKept {
            path: "waves/triangle.lua".to_string(),
        },
        Event::Dropped {
            file: "settings.lua".to_string(),
            paths: Vec::new(),
        },
    ] {
        assert_eq!(event.level(), Level::WARN, "{event:?}");
    }
}
