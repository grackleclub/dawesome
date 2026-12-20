use std::path::PathBuf;

use super::*;
use crate::view::format::{render, Format};

/// `result` in every format: JSON and TOML parse, and pretty is returned.
fn formats<T: Serialize + Pretty>(result: &T) -> (String, serde_json::Value, toml::Table) {
    let json = render(result, Format::Json, false).unwrap();
    let toml = render(result, Format::Toml, false).unwrap();
    (
        render(result, Format::Pretty, false).unwrap(),
        serde_json::from_str(&json).unwrap_or_else(|e| panic!("{e}: {json}")),
        toml.parse().unwrap_or_else(|e| panic!("{e}: {toml}")),
    )
}

#[test]
fn version_names_the_release() {
    let (pretty, json, toml) = formats(&Version {
        version: "1.2.3".to_string(),
    });
    assert_eq!(pretty, "dawesome 1.2.3\n");
    assert_eq!(json, serde_json::json!({"version": "1.2.3"}));
    assert_eq!(toml["version"].as_str(), Some("1.2.3"));
}

#[test]
fn update_outcomes() {
    use crate::update::Outcome;
    let path = PathBuf::from("/bin/dawesome");
    let cases = [
        (
            Outcome::Current {
                version: "1.0.0".into(),
            },
            "dawesome 1.0.0 is current\n",
            "current",
        ),
        (
            Outcome::Installed {
                from: "1.0.0".into(),
                to: "1.1.0".into(),
                path: path.clone(),
            },
            "dawesome 1.0.0 -> 1.1.0\n",
            "installed",
        ),
        (
            Outcome::Checked {
                from: "1.0.0".into(),
                to: "1.1.0".into(),
                path: path.clone(),
            },
            "dawesome 1.0.0 -> 1.1.0 (dry run: downloaded and verified)\n",
            "verified",
        ),
        (
            Outcome::Checked {
                from: "1.1.0".into(),
                to: "1.1.0".into(),
                path: path.clone(),
            },
            "dawesome 1.1.0 is current (dry run: 1.1.0 downloaded and verified)\n",
            "verified",
        ),
    ];
    for (outcome, said, name) in cases {
        let (pretty, json, toml) = formats(&outcome);
        assert_eq!(pretty, said);
        assert_eq!(json["outcome"], name);
        assert_eq!(toml["outcome"].as_str(), Some(name));
    }
}

#[test]
fn a_dry_run_keeps_its_versions_and_path_in_data() {
    let checked = crate::update::Outcome::Checked {
        from: "1.0.0".into(),
        to: "1.1.0".into(),
        path: PathBuf::from("/bin/dawesome"),
    };
    let (_, json, toml) = formats(&checked);
    for (from, to, path) in [
        (
            json["from"].as_str(),
            json["to"].as_str(),
            json["path"].as_str(),
        ),
        (
            toml["from"].as_str(),
            toml["to"].as_str(),
            toml["path"].as_str(),
        ),
    ] {
        assert_eq!(from, Some("1.0.0"));
        assert_eq!(to, Some("1.1.0"));
        assert_eq!(path, Some("/bin/dawesome"));
    }
}

#[test]
fn custom_lists_each_file_under_the_folder() {
    let files = vec![
        FileChange::added("scene/lick.lua".into()),
        FileChange::added("wave/sine.lua".into()),
        FileChange::updated("settings.lua".into()),
        FileChange::replaced("tuning/equal.lua".into()),
        FileChange::removed("tuning/a440_12tet.lua".into()),
    ];
    let custom = Custom {
        path: "/h/.local/share/dawesome".into(),
        location: "~/.local/share/dawesome".into(),
        files,
        luarc: Some(Luarc::Added {
            path: "/h/.local/share/dawesome/.luarc.json".into(),
            folder: ".meta.lua".into(),
        }),
        settings: None,
    };
    let (pretty, json, toml) = formats(&custom);
    assert_eq!(
        pretty,
        "~/.local/share/dawesome\n\
         \x20 added     scene/lick.lua\n\
         \x20 added     wave/sine.lua\n\
         \x20 updated   settings.lua\n\
         \x20 replaced  tuning/equal.lua\n\
         \x20 removed   tuning/a440_12tet.lua\n\
         \x20 updated   .luarc.json\n"
    );
    assert_eq!(json["files"][1]["path"], "wave/sine.lua");
    assert_eq!(json["files"][2]["action"], "updated");
    assert_eq!(json["files"][3]["action"], "replaced");
    assert_eq!(json["files"][4]["action"], "removed");
    assert_eq!(json["luarc"]["action"], "added");
    assert_eq!(toml["files"].as_array().unwrap().len(), 5);
}

#[test]
fn luarc_by_hand_gives_the_line() {
    let luarc = Luarc::ByHand {
        path: "/c/.luarc.json".into(),
        line: "\"/defs\"".into(),
    };
    let (pretty, json, _) = formats(&luarc);
    assert_eq!(
        pretty,
        "to load dawesome's definitions, add to /c/.luarc.json:\n  \"/defs\"\n"
    );
    assert_eq!(json["action"], "by_hand");
}

#[test]
fn install_says_where_and_how_to_play() {
    use crate::install::InstallReport;
    let report = |on_path, added_to: Option<&str>, fix: Option<&str>, launch: &str| InstallReport {
        path: "/h/.local/bin/dawesome".into(),
        on_path,
        added_to: added_to.map(str::to_string),
        fix: fix.map(str::to_string),
        launch: launch.into(),
        location: "~/.local/bin".into(),
    };

    let added = report(false, Some("~/.zshenv"), None, "~/.local/bin/dawesome tui");
    let (pretty, json, toml) = formats(&added);
    assert_eq!(
        pretty,
        "dawesome installed to ~/.local/bin\n\
         added ~/.local/bin to $PATH in ~/.zshenv; open a new terminal to use it\n\
         To launch into play, run:\n  ~/.local/bin/dawesome tui\n"
    );
    assert_eq!(json["path"], "/h/.local/bin/dawesome");
    assert_eq!(json["on_path"], false);
    assert_eq!(json["added_to"], "~/.zshenv");
    assert_eq!(json["fix"], serde_json::Value::Null);
    assert!(json.get("location").is_none());
    assert_eq!(toml["launch"].as_str(), Some("~/.local/bin/dawesome tui"));
    assert!(toml.get("fix").is_none(), "TOML leaves out a null");

    let off = report(false, None, Some("fix it"), "~/.local/bin/dawesome tui");
    let (pretty, json, _) = formats(&off);
    assert!(
        pretty.contains("~/.local/bin not in $PATH. To fix, run:\n  fix it\n"),
        "{pretty}"
    );
    assert_eq!(json["fix"], "fix it");

    let (pretty, json, toml) = formats(&report(true, None, None, "dawesome tui"));
    assert_eq!(
        pretty,
        "dawesome installed to ~/.local/bin\nTo launch into play, run:\n  dawesome tui\n"
    );
    assert_eq!(json["on_path"], true);
    assert_eq!(toml["on_path"].as_bool(), Some(true));
}

#[test]
fn uninstall_says_what_went() {
    let (pretty, json, _) = formats(&crate::install::UninstallReport::default());
    assert_eq!(pretty, "nothing removed\n");
    assert_eq!(json["binary"], serde_json::Value::Null);

    let removed = crate::install::UninstallReport {
        binary: Some("/b/dawesome".into()),
        unpath: Some(crate::install::Unpath {
            dir: "/h/.local/bin".into(),
            profile: "~/.zshenv".into(),
            location: "~/.local/bin".into(),
        }),
        folders: vec!["/h/.config/dawesome".into()],
        not_removed: vec![],
    };
    let (pretty, json, toml) = formats(&removed);
    assert_eq!(
        pretty,
        "removed /b/dawesome\n\
         removed ~/.local/bin from $PATH in ~/.zshenv\n\
         removed /h/.config/dawesome\n"
    );
    assert_eq!(json["unpath"]["profile"], "~/.zshenv");
    assert!(json["unpath"].get("location").is_none());
    assert_eq!(toml["folders"].as_array().unwrap().len(), 1);
}

#[test]
fn config_names_follow_settings_lua() {
    let config = crate::script::config_defaults();
    let report = ConfigReport::new(None, &config);
    let (pretty, json, toml) = formats(&report);
    assert!(pretty.starts_with("settings\n"), "{pretty}");
    assert!(pretty.contains("no DAWESOME_HOME, XDG_DATA_HOME, or HOME (defaults)"));
    assert_eq!(json["editor"], "");
    assert_eq!(json["tui"]["meter_latency"]["input"]["warn"], 1.0);
    assert_eq!(json["file"], serde_json::Value::Null);
    assert!(toml["log"]["size_kb"].as_integer().is_some());
    assert!(toml["log"]["level"].as_str().is_some());
}

#[test]
fn doctor_holds_each_section() {
    let doctor = Doctor {
        environment: Environment {
            terminal: "xterm".into(),
            tmux: true,
            key_release: false,
            gating: GatingName::Fixed,
        },
        midi: Midi::new(Ok(vec![
            "Midi Through:Midi Through Port-0 14:0".to_string(),
            "KeyStep:KeyStep MIDI 1 20:0".to_string(),
        ])),
        config: ConfigReport::new(
            Some(Path::new("/c/settings.lua")),
            &crate::script::config_defaults(),
        ),
        missing: vec![MissingStock::new("wave/triangle.lua")],
    };
    assert_eq!(doctor.environment.warnings().len(), 2);
    let (pretty, json, toml) = formats(&doctor);
    for section in [
        "environment\n",
        "\nmidi\n",
        "\nsettings\n",
        "\nmissing stock files\n",
    ] {
        assert!(pretty.contains(section), "{section}: {pretty}");
    }
    assert!(pretty.contains("/c/settings.lua (none; defaults)"));
    assert!(pretty.contains(crate::script::SYNC), "{pretty}");
    assert_eq!(json["missing"][0]["path"], "wave/triangle.lua");
    assert_eq!(
        toml["missing"][0]["restore"].as_str(),
        Some(crate::script::SYNC)
    );
    assert_eq!(json["environment"]["gating"], "fixed");
    assert_eq!(json["midi"]["ports"][0]["pass_through"], true);
    assert_eq!(json["midi"]["ports"][0]["auto"], false);
    assert_eq!(json["midi"]["ports"][1]["auto"], true);
    assert_eq!(
        toml["midi"]["ports"][1]["name"].as_str(),
        Some("KeyStep:KeyStep MIDI 1 20:0")
    );
    assert_eq!(toml["config"]["file_exists"].as_bool(), Some(false));
}

#[test]
fn doctor_midi_says_why_it_lists_no_ports() {
    let (pretty, json, _) = formats(&Midi::new(Err("no ALSA".to_string())));
    assert!(pretty.contains("no ALSA"), "{pretty}");
    assert_eq!(json["error"], "no ALSA");
    let (pretty, ..) = formats(&Midi::new(Ok(Vec::new())));
    assert!(pretty.contains("none"), "{pretty}");
}

#[test]
fn an_update_lists_the_files_its_sync_changed() {
    let updated = crate::update::Updated {
        outcome: crate::update::Outcome::Installed {
            from: "1.0.0".into(),
            to: "1.1.0".into(),
            path: PathBuf::from("/bin/dawesome"),
        },
        sync: Some(crate::update::Sync::Synced {
            files: vec![
                FileChange::added("wave/saw.lua".into()),
                FileChange::replaced("tuning/equal.lua".into()),
                FileChange::removed("tuning/a440_12tet.lua".into()),
            ],
        }),
    };
    let (pretty, json, _) = formats(&updated);
    assert_eq!(
        pretty,
        "dawesome 1.0.0 -> 1.1.0\n\
         \x20 added     wave/saw.lua\n\
         \x20 replaced  tuning/equal.lua\n\
         \x20 removed   tuning/a440_12tet.lua\n"
    );
    assert_eq!(json["sync"]["result"], "synced");
    assert_eq!(json["sync"]["files"][2]["action"], "removed");
}

#[test]
fn a_sync_report_is_read_back_from_its_json() {
    let custom = Custom {
        path: "/h/dawesome".into(),
        location: "~/dawesome".into(),
        files: vec![FileChange::removed("tuning/a440_12tet.lua".into())],
        luarc: None,
        settings: None,
    };
    let json = serde_json::to_string(&custom).unwrap();
    assert_eq!(
        crate::update::synced_files(&json),
        [FileChange::removed("tuning/a440_12tet.lua".into())]
    );
    assert_eq!(crate::update::synced_files("not json"), []);
}
