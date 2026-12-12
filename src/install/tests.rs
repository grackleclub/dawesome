use super::*;

/// `path`, a Unix-style absolute path, made absolute on the test host:
/// Windows needs a drive, so `/h` becomes `C:/h` there.
fn abs(path: &str) -> PathBuf {
    match cfg!(windows) {
        true => PathBuf::from(format!("C:{path}")),
        false => PathBuf::from(path),
    }
}

/// An environment value: absolute ones go through [`abs`], relative
/// ones are passed as written.
fn var(value: &str) -> OsString {
    match value.starts_with('/') {
        true => abs(value).into_os_string(),
        false => OsString::from(value),
    }
}

fn dir(xdg: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    bin_dir(xdg.map(var), home.map(var), None, false)
}

#[test]
fn windows_falls_back_to_userprofile() {
    let profile = Some(var("/users/me"));
    assert_eq!(
        bin_dir(None, None, profile.clone(), true),
        Some(abs("/users/me/.local/bin"))
    );
    assert_eq!(
        bin_dir(None, Some(var("/h")), profile.clone(), true),
        Some(abs("/h/.local/bin")),
        "HOME still wins when set"
    );
    assert_eq!(bin_dir(None, None, profile, false), None, "Unix ignores it");
}

#[test]
fn place_replaces_an_existing_binary() {
    let dir = std::env::temp_dir().join(format!("synth-place-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let to = dir.join(FILE);
    fs::write(&to, b"old").unwrap();
    place(b"new", &to).unwrap();
    assert_eq!(fs::read(&to).unwrap(), b"new");
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn bin_dir_prefers_xdg() {
    assert_eq!(dir(Some("/x/bin"), Some("/h")), Some(abs("/x/bin")));
    assert_eq!(dir(None, Some("/h")), Some(abs("/h/.local/bin")));
}

#[test]
fn bin_dir_ignores_relative_paths() {
    assert_eq!(dir(Some("bin"), Some("/h")), Some(abs("/h/.local/bin")));
    assert_eq!(dir(Some(""), Some("/h")), Some(abs("/h/.local/bin")));
    assert_eq!(dir(None, Some("h")), None);
    assert_eq!(dir(None, None), None);
}

#[test]
fn shell_comes_from_the_last_part_of_shell() {
    let unix = |var: Option<&str>| shell(var.map(OsStr::new), false);
    assert_eq!(unix(Some("/bin/zsh")), Shell::Zsh);
    assert_eq!(unix(Some("/usr/local/bin/bash")), Shell::Bash);
    assert_eq!(unix(Some("/opt/homebrew/bin/fish")), Shell::Fish);
    assert_eq!(unix(Some("/bin/dash")), Shell::Other);
    assert_eq!(unix(None), Shell::Other);
    assert_eq!(shell(Some(OsStr::new("/bin/zsh")), true), Shell::Windows);
}

#[test]
fn location_shortens_home_on_unix() {
    let home = Some(Path::new("/h"));
    assert_eq!(
        location(Path::new("/h/.local/bin"), home, false),
        "~/.local/bin"
    );
    assert_eq!(location(Path::new("/h"), home, false), "~");
    assert_eq!(location(Path::new("/hx/bin"), home, false), "/hx/bin");
    assert_eq!(location(Path::new("/x/bin"), None, false), "/x/bin");
    assert_eq!(
        location(Path::new("/h/.local/bin"), home, true),
        "/h/.local/bin"
    );
}

/// A fresh folder under the system temp folder, standing in for `HOME`.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("synth-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn fix_suits_each_shell() {
    let (dir, home) = (Path::new("/h/.local/bin"), Some(Path::new("/h")));
    let export = r#"export PATH="/h/.local/bin:$PATH""#;
    let profile = |shell, macos| fix(dir, shell, macos, home, None);
    for (shell, macos, name) in [
        (Shell::Zsh, false, "~/.zshrc"),
        (Shell::Bash, false, "~/.bashrc"),
        (Shell::Bash, true, "~/.bash_profile"),
    ] {
        let want = Fix {
            name: name.to_owned(),
            target: Target::Profile(PathBuf::from(name.replace('~', "/h"))),
            line: export.to_owned(),
            command: format!("echo '{export}' >> {name}"),
        };
        assert_eq!(profile(shell, macos), want, "{shell:?} macos={macos}");
    }
    let fish = Fix {
        name: "~/.config/fish/config.fish".to_owned(),
        target: Target::Profile(PathBuf::from("/h/.config/fish/config.fish")),
        line: "fish_add_path /h/.local/bin".to_owned(),
        command: "fish_add_path /h/.local/bin".to_owned(),
    };
    assert_eq!(profile(Shell::Fish, false), fish);
}

#[test]
fn fish_honors_xdg_config_home() {
    let (dir, home) = (abs("/h/.local/bin"), abs("/h"));
    let at = |config| fix(&dir, Shell::Fish, false, Some(&home), config).target;
    let xdg = Target::Profile(abs("/x/fish/config.fish"));
    let config = abs("/x");
    assert_eq!(at(Some(&config)), xdg);
    let home = Target::Profile(abs("/h/.config/fish/config.fish"));
    assert_eq!(at(Some(Path::new("x"))), home, "relative is ignored");
}

#[test]
fn an_unknown_shell_is_not_edited() {
    let fix = fix(
        Path::new("/h/.local/bin"),
        Shell::Other,
        false,
        Some(Path::new("/h")),
        None,
    );
    assert_eq!(fix.target, Target::Unknown);
    assert_eq!(
        fix.command,
        r#"echo 'export PATH="/h/.local/bin:$PATH"' >> ~/.profile"#
    );
}

#[test]
fn fix_without_home_cannot_add() {
    let fix = fix(Path::new("/x/bin"), Shell::Zsh, false, None, None);
    assert_eq!(fix.target, Target::Unknown);
    assert_eq!(
        fix.command,
        r#"echo 'export PATH="/x/bin:$PATH"' >> ~/.zshrc"#
    );
}

#[test]
fn windows_sets_the_user_path() {
    let fix = fix(Path::new(r"C:\me\bin"), Shell::Windows, false, None, None);
    assert_eq!(fix.name, "your user PATH");
    assert_eq!(fix.target, Target::UserPath);
    assert_eq!(
        fix.command,
        "[Environment]::SetEnvironmentVariable('Path', \
         [Environment]::GetEnvironmentVariable('Path','User') + ';C:\\me\\bin', 'User')"
    );
    assert_eq!(fix.line, r"C:\me\bin", "the entry, as PATH holds it");
}

#[test]
fn append_adds_a_line_once() {
    let home = scratch("append");
    let profile = home.join(".config/fish/config.fish");
    append(&profile, "fish_add_path /b").unwrap();
    append(&profile, "fish_add_path /b").unwrap();
    assert_eq!(fs::read_to_string(&profile).unwrap(), "fish_add_path /b\n");

    let rc = home.join(".zshrc");
    fs::write(&rc, "alias l=ls").unwrap();
    append(&rc, "export X=1").unwrap();
    assert_eq!(fs::read_to_string(&rc).unwrap(), "alias l=ls\nexport X=1");
    let _ = fs::remove_dir_all(&home);
}

/// What `tell` prints for a `shell` user whose fake home is `home`,
/// and the `.zshrc` it leaves.
fn told(home: &Path, shell: Shell, on_path: bool, modify: bool) -> (String, String) {
    let dir = home.join(".local/bin");
    let fix = fix(&dir, shell, false, Some(home), None);
    let mut output = Vec::new();
    let off = (!on_path).then_some(&fix);
    tell("~/.local/bin", on_path, off, modify, &mut output).unwrap();
    let profile = fs::read_to_string(home.join(".zshrc")).unwrap_or_default();
    (String::from_utf8(output).unwrap(), profile)
}

/// The line `.zshrc` gets for the bin folder under `home`.
fn export(home: &Path) -> String {
    format!(
        r#"export PATH="{}:$PATH""#,
        home.join(".local/bin").display()
    )
}

#[test]
fn tell_on_path_says_where_and_how_to_play() {
    let home = scratch("tell-on-path");
    let (output, profile) = told(&home, Shell::Zsh, true, true);
    assert_eq!(
        output,
        "synth installed to ~/.local/bin\nTo launch into play, run:\n  synth tui\n"
    );
    assert_eq!(profile, "");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn tell_adds_to_the_profile_once() {
    let home = scratch("tell-add");
    let (output, profile) = told(&home, Shell::Zsh, false, true);
    assert_eq!(
        output,
        "synth installed to ~/.local/bin\n\
         added ~/.local/bin to $PATH in ~/.zshrc; open a new terminal to use it\n\
         To launch into play, run:\n  ~/.local/bin/synth tui\n"
    );
    assert_eq!(profile, format!("{}\n", export(&home)));

    let (_, profile) = told(&home, Shell::Zsh, false, true);
    assert_eq!(profile, format!("{}\n", export(&home)), "never added twice");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn tell_without_modify_says_how() {
    let home = scratch("tell-no-modify");
    let (output, profile) = told(&home, Shell::Zsh, false, false);
    assert_eq!(
        output,
        format!(
            "synth installed to ~/.local/bin\n\
             ~/.local/bin not in $PATH. To fix, run:\n  \
             echo '{}' >> ~/.zshrc\n\
             To launch into play, run:\n  ~/.local/bin/synth tui\n",
            export(&home)
        )
    );
    assert_eq!(profile, "");
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn tell_for_an_unknown_shell_says_how() {
    let home = scratch("tell-unknown");
    let (output, _) = told(&home, Shell::Other, false, true);
    assert!(
        output.contains(&format!(
            "~/.local/bin not in $PATH. To fix, run:\n  echo '{}' >> ~/.profile\n",
            export(&home)
        )),
        "{output}"
    );
    assert!(!home.join(".profile").exists());
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn remove_line_takes_only_the_exact_line() {
    let home = scratch("remove-line");
    let rc = home.join(".zshrc");
    let text = "# export X=1\nexport X=1 # mine\nexport X=1\nalias l=ls\n";
    fs::write(&rc, text).unwrap();
    assert!(remove_line(&rc, "export X=1").unwrap());
    assert_eq!(
        fs::read_to_string(&rc).unwrap(),
        "# export X=1\nexport X=1 # mine\nalias l=ls\n"
    );
    assert!(
        !remove_line(&rc, "export X=1").unwrap(),
        "nothing left to remove"
    );
    assert!(!remove_line(&home.join("none"), "export X=1").unwrap());
    let _ = fs::remove_dir_all(&home);
}

/// Installs to PATH for every shell `uninstall` checks, then uninstalls,
/// in the fake `home`; returns what uninstall printed.
fn round_trip(home: &Path) -> String {
    let dir = home.join(".local/bin");
    for shell in [Shell::Zsh, Shell::Bash, Shell::Fish] {
        let fix = fix(&dir, shell, false, Some(home), None);
        tell("~/.local/bin", false, Some(&fix), true, &mut Vec::new()).unwrap();
    }
    let mut output = Vec::new();
    unpath(
        "~/.local/bin",
        &fixes(&dir, false, Some(home), None),
        &mut output,
    )
    .unwrap();
    String::from_utf8(output).unwrap()
}

#[test]
fn uninstall_leaves_profiles_as_they_were() {
    let home = scratch("round-trip");
    let fish = home.join(".config/fish/config.fish");
    fs::create_dir_all(fish.parent().unwrap()).unwrap();
    let before = [
        (home.join(".zshrc"), "alias l=ls\n# no newline at the end"),
        (home.join(".bashrc"), "export EDITOR=vi\n"),
        (fish, ""),
    ];
    for (path, text) in &before {
        fs::write(path, text).unwrap();
    }
    let output = round_trip(&home);
    for (path, text) in &before {
        assert_eq!(
            &fs::read_to_string(path).unwrap(),
            text,
            "{}",
            path.display()
        );
    }
    assert_eq!(
        output,
        "removed ~/.local/bin from $PATH in ~/.zshrc\n\
         removed ~/.local/bin from $PATH in ~/.bashrc\n\
         removed ~/.local/bin from $PATH in ~/.config/fish/config.fish\n"
    );
    let _ = fs::remove_dir_all(&home);
}

#[test]
fn uninstall_with_nothing_on_path_says_nothing() {
    let home = scratch("unpath-none");
    fs::write(home.join(".zshrc"), "alias l=ls\n").unwrap();
    let mut output = Vec::new();
    let dir = home.join(".local/bin");
    unpath(
        "~/.local/bin",
        &fixes(&dir, false, Some(&home), None),
        &mut output,
    )
    .unwrap();
    assert_eq!(output, b"");
    assert_eq!(
        fs::read_to_string(home.join(".zshrc")).unwrap(),
        "alias l=ls\n"
    );
    let _ = fs::remove_dir_all(&home);
}
