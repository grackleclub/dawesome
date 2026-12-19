use super::*;
use script::sync::Refusal;

fn error() -> script::Error {
    script::ErrorKind::MissingField.into()
}

#[test]
fn a_file_that_does_not_load_is_fixed_first() {
    assert_eq!(Fix::of(&Refusal::Invalid(error())), Fix::Repair);
}

#[test]
fn a_file_that_loads_but_cannot_be_rewritten_is_done_by_hand() {
    for refusal in [
        Refusal::Mismatch,
        Refusal::Incomplete,
        Refusal::Broken(error()),
        Refusal::Value {
            path: "editor".to_string(),
        },
    ] {
        assert_eq!(Fix::of(&refusal), Fix::ByHand, "{refusal:?}");
    }
}

#[test]
fn an_unwritable_file_is_made_writable() {
    assert_eq!(Fix::of(&Refusal::Unwritable), Fix::Writable);
}
