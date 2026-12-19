use super::*;
use crate::script::tests::TempDir;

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
    let dir = scratch("place");
    let to = dir.join(FILE);
    fs::write(&to, b"old").unwrap();
    place(b"new", &to).unwrap();
    assert_eq!(fs::read(&to).unwrap(), b"new");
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

/// A fresh folder standing in for `HOME`.
fn scratch(name: &str) -> TempDir {
    TempDir::new(name)
}

#[test]
fn fix_suits_each_shell() {
    let (dir, home) = (Path::new("/h/.local/bin"), Some(Path::new("/h")));
    let guard =
        r#"case ":$PATH:" in *":/h/.local/bin:"*) ;; *) export PATH="/h/.local/bin:$PATH" ;; esac"#;
    let profile = |shell, macos| fix(dir, shell, macos, home, None);
    for (shell, macos, name) in [
        (Shell::Zsh, false, "~/.zshenv"),
        (Shell::Bash, false, "~/.bashrc"),
        (Shell::Bash, true, "~/.bash_profile"),
    ] {
        let want = Fix {
            name: name.to_owned(),
            target: Target::Profile(PathBuf::from(name.replace('~', "/h"))),
            line: guard.to_owned(),
            command: format!("printf '%s\\n' '{guard}' >> {name}"),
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
        r#"printf '%s\n' 'case ":$PATH:" in *":/h/.local/bin:"*) ;; *) export PATH="/h/.local/bin:$PATH" ;; esac' >> ~/.profile"#
    );
}

#[test]
fn fix_without_home_cannot_add() {
    let fix = fix(Path::new("/x/bin"), Shell::Zsh, false, None, None);
    assert_eq!(fix.target, Target::Unknown);
    assert_eq!(
        fix.command,
        r#"printf '%s\n' 'case ":$PATH:" in *":/x/bin:"*) ;; *) export PATH="/x/bin:$PATH" ;; esac' >> ~/.zshenv"#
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

    let rc = home.join(".zshenv");
    fs::write(&rc, "alias l=ls").unwrap();
    append(&rc, "export X=1").unwrap();
    assert_eq!(fs::read_to_string(&rc).unwrap(), "alias l=ls\nexport X=1");
}

/// `tell`'s output in a fake `home`, and the `.zshenv` it leaves.
fn told(home: &Path, shell: Shell, on_path: bool, modify: bool) -> (String, String) {
    let dir = home.join(".local/bin");
    let fix = fix(&dir, shell, false, Some(home), None);
    let off = (!on_path).then_some(&fix);
    let report = tell(&dir.join(BIN), "~/.local/bin", on_path, off, modify).unwrap();
    let profile = fs::read_to_string(home.join(".zshenv")).unwrap_or_default();
    (crate::view::format::Pretty::pretty(&report, false), profile)
}

/// The `.zshenv` line for the bin folder under `home`.
fn export(home: &Path) -> String {
    let dir = sh_double(&home.join(".local/bin").display().to_string());
    format!(r#"case ":$PATH:" in *":{dir}:"*) ;; *) export PATH="{dir}:$PATH" ;; esac"#)
}

#[test]
fn tell_on_path_says_where_and_how_to_play() {
    let home = scratch("tell-on-path");
    let (output, profile) = told(&home, Shell::Zsh, true, true);
    assert_eq!(
        output,
        "dawesome installed to ~/.local/bin\nTo launch into play, run:\n  dawesome tui\n"
    );
    assert_eq!(profile, "");
}

#[test]
fn tell_adds_to_the_profile_once() {
    let home = scratch("tell-add");
    let (output, profile) = told(&home, Shell::Zsh, false, true);
    assert_eq!(
        output,
        "dawesome installed to ~/.local/bin\n\
         added ~/.local/bin to $PATH in ~/.zshenv; open a new terminal to use it\n\
         To launch into play, run:\n  ~/.local/bin/dawesome tui\n"
    );
    assert_eq!(profile, format!("{}\n", export(&home)));

    let (_, profile) = told(&home, Shell::Zsh, false, true);
    assert_eq!(profile, format!("{}\n", export(&home)), "never added twice");
}

#[test]
fn tell_without_modify_says_how() {
    let home = scratch("tell-no-modify");
    let (output, profile) = told(&home, Shell::Zsh, false, false);
    assert_eq!(
        output,
        format!(
            "dawesome installed to ~/.local/bin\n\
             ~/.local/bin not in $PATH. To fix, run:\n  \
             printf '%s\\n' '{}' >> ~/.zshenv\n\
             To launch into play, run:\n  ~/.local/bin/dawesome tui\n",
            export(&home)
        )
    );
    assert_eq!(profile, "");
}

#[test]
fn tell_for_an_unknown_shell_says_how() {
    let home = scratch("tell-unknown");
    let (output, _) = told(&home, Shell::Other, false, true);
    assert!(
        output.contains(&format!(
            "~/.local/bin not in $PATH. To fix, run:\n  printf '%s\\n' '{}' >> ~/.profile\n",
            export(&home)
        )),
        "{output}"
    );
    assert!(!home.join(".profile").exists());
}

#[test]
fn without_takes_only_the_exact_line() {
    let text = "# export X=1\nexport X=1 # mine\nexport X=1\nalias l=ls\n";
    assert_eq!(
        without(text, "export X=1").as_deref(),
        Some("# export X=1\nexport X=1 # mine\nalias l=ls\n")
    );
    assert_eq!(
        without("alias l=ls\nexport X=1", "export X=1").as_deref(),
        Some("alias l=ls")
    );
    assert_eq!(without("export X=1", "export X=1").as_deref(), Some(""));
    assert_eq!(without("  export X=1\n", "export X=1"), None);
    assert_eq!(without("", "export X=1"), None);
}

/// A Zsh install's fix for the bin folder under `home`.
fn zsh(home: &Path) -> Fix {
    fix(
        &home.join(".local/bin"),
        Shell::Zsh,
        false,
        Some(home),
        None,
    )
}

#[test]
fn install_then_restore_leaves_the_profile_as_it_was() {
    let home = scratch("restore");
    let fix = zsh(&home);
    let rc = home.join(".zshenv");
    for before in ["alias l=ls\n", "alias l=ls", ""] {
        fs::write(&rc, before).unwrap();
        tell(&home.join(BIN), "~/.local/bin", false, Some(&fix), true).unwrap();
        assert_ne!(fs::read_to_string(&rc).unwrap(), before);
        let dir = home.join(".local/bin").display().to_string();
        assert!(
            matches!(restore(&fix, &dir), Restore::Removed),
            "{before:?}"
        );
        assert_eq!(fs::read_to_string(&rc).unwrap(), before, "{before:?}");
    }
}

#[test]
fn restore_without_the_line_changes_nothing() {
    let home = scratch("restore-absent");
    let fix = zsh(&home);
    let dir = home.join(".local/bin").display().to_string();
    assert!(matches!(restore(&fix, &dir), Restore::Absent), "no profile");

    let rc = home.join(".zshenv");
    fs::write(&rc, "alias l=ls\n").unwrap();
    assert!(
        matches!(restore(&fix, &dir), Restore::Absent),
        "never added"
    );

    let mine = format!("export PATH=\"$PATH:{dir}\"\n");
    fs::write(&rc, &mine).unwrap();
    let Restore::Kept(reason) = restore(&fix, &dir) else {
        panic!("a line naming the folder that dawesome did not write");
    };
    assert!(
        matches!(&reason, Kept::NotWritten { file, dir: named } if file == "~/.zshenv" && *named == dir),
        "{reason:?}"
    );
    assert_eq!(fs::read_to_string(&rc).unwrap(), mine);
}

#[test]
fn restore_warns_when_it_cannot_try() {
    let home = scratch("restore-warn");
    let dir = home.join(".local/bin");
    let other = fix(&dir, Shell::Other, false, Some(&home), None);
    let shown = dir.display().to_string();
    assert!(
        matches!(restore(&other, &shown), Restore::Kept(Kept::NoProfile)),
        "unknown shell"
    );

    fs::create_dir_all(home.join(".zshenv")).unwrap();
    let Restore::Kept(reason) = restore(&zsh(&home), &shown) else {
        panic!("a profile that cannot be read");
    };
    assert!(
        matches!(&reason, Kept::Read { file, .. } if file == "~/.zshenv"),
        "{reason:?}"
    );
}

#[test]
fn a_folder_with_special_characters_is_quoted() {
    let dir = Path::new(r#"/h/a b/"c"/$x/it's"#);
    let sh = fix(dir, Shell::Bash, false, Some(Path::new("/h")), None);
    assert_eq!(
        sh.line,
        r#"case ":$PATH:" in *":/h/a b/\"c\"/\$x/it's:"*) ;; *) export PATH="/h/a b/\"c\"/\$x/it's:$PATH" ;; esac"#
    );
    assert!(sh.command.contains(r#"/it'\''s:"#), "{}", sh.command);
    let fish = fix(dir, Shell::Fish, false, Some(Path::new("/h")), None);
    assert_eq!(fish.line, r#"fish_add_path '/h/a b/"c"/$x/it\'s'"#);
    let windows = fix(Path::new(r"C:\it's"), Shell::Windows, false, None, None);
    assert!(
        windows.command.contains(r"';C:\it''s'"),
        "{}",
        windows.command
    );
}

/// The guard line adds the folder once, in each sh-family shell found.
#[cfg(unix)]
#[test]
fn the_guard_line_runs_in_each_shell() {
    use std::process::Command;
    let dir = r#"/h/a b/"c"/$x/it's"#;
    let line = fix(
        Path::new(dir),
        Shell::Bash,
        false,
        Some(Path::new("/h")),
        None,
    )
    .line;
    let mut ran = 0;
    for shell in ["sh", "dash", "bash", "zsh"] {
        let Ok(found) = Command::new(shell).args(["-c", "exit 0"]).status() else {
            continue;
        };
        assert!(found.success(), "{shell}");
        ran += 1;
        for (path, want) in [
            ("/usr/bin:/bin".to_owned(), format!("{dir}:/usr/bin:/bin")),
            (
                format!("/usr/bin:{dir}:/bin"),
                format!("/usr/bin:{dir}:/bin"),
            ),
        ] {
            // -f keeps zsh from reading the real ~/.zshenv
            let flags: &[&str] = if shell == "zsh" {
                &["-f", "-c"]
            } else {
                &["-c"]
            };
            let out = Command::new(shell)
                .args(flags)
                .arg(format!("{line}\nprintf %s \"$PATH\""))
                .env_clear()
                .env(crate::env::PATH, &path)
                .output()
                .unwrap();
            assert!(
                out.status.success(),
                "{shell}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                want,
                "{shell} with {path}"
            );
        }
    }
    assert!(ran > 0, "no sh-family shell to run the line");
}

/// The printed command appends exactly the line install would.
#[cfg(unix)]
#[test]
fn the_printed_command_appends_the_line() {
    let home = scratch("printed");
    let dir = home.join(r#"a b/"c"/$x/it's"#);
    let fix = fix(&dir, Shell::Zsh, false, Some(&home), None);
    let out = std::process::Command::new("sh")
        .args(["-c", &fix.command])
        .env_clear()
        .env(crate::env::HOME, &*home)
        .env(crate::env::PATH, "/usr/bin:/bin")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let written = fs::read_to_string(home.join(".zshenv")).unwrap();
    assert_eq!(written, format!("{}\n", fix.line));
}

#[test]
fn purge_removes_each_folder_and_skips_a_missing_one() {
    let root = scratch("purge");
    let (config, missing, data) = (root.join("config"), root.join("gone"), root.join("data"));
    fs::create_dir_all(data.join("custom")).unwrap();
    fs::create_dir_all(&config).unwrap();
    fs::write(config.join("config.lua"), "return {}").unwrap();
    fs::write(data.join("custom").join("mine.lua"), "return {}").unwrap();

    let (removed, failed) = remove_folders(&[config.clone(), missing, data.clone()]);
    assert_eq!(removed, [config.clone(), data.clone()]);
    assert!(failed.is_empty());
    assert!(!config.exists() && !data.exists());
}

/// A machine in `root`: a binary in `src/`, an empty `bin/`, and a home
/// folder whose `.zshenv` holds `before`.
fn machine(root: &Path, before: &str) -> Env {
    let (src, bin, home) = (root.join("src"), root.join("bin"), root.join("home"));
    fs::create_dir_all(&src).unwrap();
    fs::create_dir_all(&home).unwrap();
    fs::write(src.join(FILE), b"binary").unwrap();
    fs::write(home.join(".zshenv"), before).unwrap();
    Env::zsh(src.join(FILE).canonicalize().unwrap(), bin, home)
}

#[test]
fn install_copies_the_binary_and_adds_its_folder_to_the_profile() {
    let temp = scratch("install");
    let before = "alias l=ls\n";
    let env = machine(&temp, before);
    let bin = env.bin.clone().unwrap();
    let installed = install(&env).unwrap();
    let to = bin.join(FILE);
    assert!(matches!(&installed, Installed::Copied(path) if *path == to));
    assert_eq!(fs::read(&to).unwrap(), b"binary");
    let report = report(&installed, true, &env).unwrap();
    assert_eq!(
        report,
        InstallReport {
            path: to.clone(),
            on_path: false,
            added_to: Some("~/.zshenv".to_string()),
            fix: None,
            launch: format!("{}/{BIN} tui", env.tilde(&bin)),
            location: env.tilde(&bin),
        }
    );
    let profile = fs::read_to_string(temp.join("home/.zshenv")).unwrap();
    assert!(profile.starts_with(before) && profile.len() > before.len());
}

#[test]
fn the_installed_copy_installs_nothing_more() {
    let temp = scratch("installed");
    let env = machine(&temp, "");
    install(&env).unwrap();
    let to = env.bin.clone().unwrap().join(FILE);
    let installed = Env {
        exe: to.canonicalize().unwrap(),
        ..env
    };
    let again = install(&installed).unwrap();
    assert!(matches!(&again, Installed::Already(path) if *path == to));
    let report = report(&again, true, &installed).unwrap();
    assert_eq!((report.added_to, report.fix), (None, None));
}

#[test]
fn uninstall_removes_the_binary_and_only_the_line_install_added() {
    let temp = scratch("uninstall");
    let before = "alias l=ls\n";
    let env = machine(&temp, before);
    let installed = install(&env).unwrap();
    report(&installed, true, &env).unwrap();
    let to = env.bin.clone().unwrap().join(FILE);
    let copy = Env {
        exe: to.canonicalize().unwrap(),
        ..env.clone()
    };
    let removed = uninstall(&[], &copy).unwrap();
    assert_eq!(removed.binary, Some(copy.exe.clone()));
    assert_eq!(
        removed.unpath.map(|unpath| unpath.profile),
        Some("~/.zshenv".to_string())
    );
    assert_eq!(
        fs::read_to_string(temp.join("home/.zshenv")).unwrap(),
        before
    );
    assert!(!to.exists());
    assert!(env.exe.exists(), "only the binary it runs as");
}

#[test]
fn uninstall_removes_each_folder_it_is_given_and_skips_a_missing_one() {
    let temp = scratch("purge");
    let env = machine(&temp, "");
    let folders: Vec<PathBuf> = ["data", "state", "music"]
        .iter()
        .map(|name| temp.join(name).join("dawesome"))
        .collect();
    for folder in &folders[..2] {
        fs::create_dir_all(folder.join("custom")).unwrap();
        fs::write(folder.join("custom/mine.lua"), "return {}").unwrap();
    }
    let removed = uninstall(&folders, &env).unwrap();
    assert_eq!(removed.folders, folders[..2]);
    assert_eq!(removed.not_removed, Vec::<PathBuf>::new());
    assert!(folders.iter().all(|folder| !folder.exists()));
}
