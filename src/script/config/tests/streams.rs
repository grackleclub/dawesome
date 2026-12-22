use super::*;

#[test]
fn the_source_stream_and_channel_settings_are_gone() {
    for old in ["stream = daw.output.audio", "channel = 1"] {
        let error = user(&current(&format!("tui = {{ source = {{ {old} }} }}"))).unwrap_err();
        let field = old.split(' ').next().unwrap();
        assert!(
            matches!(error.kind(), ErrorKind::UnknownField { field: got, .. } if got == field),
            "{old}: {:?}",
            error.kind()
        );
    }
}

#[test]
fn an_old_file_that_still_fails_says_it_is_out_of_date() {
    let error = user("return { tui = { source = { stream = 'nope' } } }").unwrap_err();
    let ErrorKind::ConfigOutdated { name, source } = error.kind() else {
        panic!("{:?}", error.kind());
    };
    assert_eq!(name, "test");
    assert!(
        matches!(source.kind(), ErrorKind::UnknownField { field, .. } if field == "stream"),
        "{:?}",
        source.kind()
    );
}
