use super::*;

fn ask(answers: &str) -> (Choice, String) {
    let mut output = Vec::new();
    let choice = overwrite(
        Path::new("custom/synth/envelope.lua"),
        "attack = 5\n",
        "attack = 15\n",
        false,
        &mut answers.as_bytes(),
        &mut output,
    )
    .unwrap();
    (choice, String::from_utf8(output).unwrap())
}

#[test]
fn y_overwrites_and_n_keeps() {
    assert_eq!(ask("y\n").0, Choice::Overwrite);
    assert_eq!(ask("YES\n").0, Choice::Overwrite);
    assert_eq!(ask("n\n").0, Choice::Keep);
}

#[test]
fn d_shows_the_difference_then_asks_again() {
    let (choice, output) = ask("d\ny\n");
    assert_eq!(choice, Choice::Overwrite);
    assert!(output.contains("- attack = 5\n+ attack = 15\n"), "{output}");
    assert_eq!(output.matches("(y/n/d)").count(), 2, "{output}");
}

#[test]
fn an_unknown_answer_asks_again() {
    let (choice, output) = ask("maybe\nn\n");
    assert_eq!(choice, Choice::Keep);
    assert!(output.contains("answer y to overwrite"), "{output}");
}

#[test]
fn no_answer_keeps_the_copy() {
    assert_eq!(ask("").0, Choice::Keep);
}

fn confirmed(answers: &str) -> (bool, String) {
    let mut output = Vec::new();
    let yes = confirm(REBUILD, false, &mut answers.as_bytes(), &mut output).unwrap();
    (yes, String::from_utf8(output).unwrap())
}

#[test]
fn confirm_takes_y_or_n() {
    assert!(confirmed("y\n").0);
    assert!(confirmed("Yes\n").0);
    assert!(!confirmed("n\n").0);
    assert!(!confirmed("\n").0);
}

#[test]
fn confirm_asks_again_then_the_end_of_input_is_no() {
    let (yes, output) = confirmed("maybe\n");
    assert!(!yes);
    assert_eq!(output.matches(REBUILD).count(), 2, "{output}");
    assert!(output.starts_with(
        "Prior values will be kept, formatting and comments will be lost. Continue? [y/N] "
    ));
}

#[test]
fn luarc_names_the_folder() {
    assert_eq!(
        luarc(Path::new("/d/synth/meta")),
        ".luarc.json here doesn't load synth's definitions; add /d/synth/meta to it? [y/N]"
    );
}

#[test]
fn purge_names_each_folder() {
    let question = purge(&[Path::new("/c/synth"), Path::new("/d/synth")]);
    assert_eq!(
        question,
        "  /c/synth\n  /d/synth\nRemove these folders and everything in them? [y/N]"
    );
}

fn uninstalled(answers: &str) -> (Uninstall, String) {
    let mut output = Vec::new();
    let what = uninstall(
        &[Path::new("/d/synth")],
        &mut answers.as_bytes(),
        &mut output,
    )
    .unwrap();
    (what, String::from_utf8(output).unwrap())
}

#[test]
fn uninstall_purges_on_yes() {
    let (what, output) = uninstalled("y\n");
    assert_eq!(what, Uninstall::Purge);
    assert!(!output.contains(KEEP_FOLDERS), "{output}");
}

#[test]
fn uninstall_declined_then_yes_or_enter_removes_the_binary_alone() {
    for answers in ["n\ny\n", "n\n\n", "\n\n"] {
        let (what, output) = uninstalled(answers);
        assert_eq!(what, Uninstall::Binary, "{answers:?}");
        assert!(
            output.contains("Custom files will not be purged.\nContinue to remove binary? [Y/n] "),
            "{output}"
        );
    }
}

#[test]
fn uninstall_declined_twice_removes_nothing() {
    for answers in ["n\nn\n", "n\n"] {
        assert_eq!(uninstalled(answers).0, Uninstall::Nothing, "{answers:?}");
    }
}
