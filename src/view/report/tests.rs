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
    let (pretty, json, toml) = formats(&Version { version: "1.2.3" });
    assert_eq!(pretty, "synth 1.2.3\n");
    assert_eq!(json, serde_json::json!({"version": "1.2.3"}));
    assert_eq!(toml["version"].as_str(), Some("1.2.3"));
}

#[test]
fn update_outcomes() {
    use crate::update::Outcome;
    let path = PathBuf::from("/bin/synth");
    let cases = [
        (
            Outcome::Current {
                version: "1.0.0".into(),
            },
            "synth 1.0.0 is current\n",
            "current",
        ),
        (
            Outcome::Installed {
                from: "1.0.0".into(),
                to: "1.1.0".into(),
                path: path.clone(),
            },
            "synth 1.0.0 -> 1.1.0\n",
            "installed",
        ),
        (
            Outcome::Checked {
                to: "1.1.0".into(),
                path,
            },
            "synth 1.1.0 verified; would replace /bin/synth\n",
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
fn custom_lists_what_changed() {
    let copy = |name, outcome, asked| BuiltinCopy {
        name,
        outcome,
        asked,
    };
    let custom = Custom {
        path: "/c".into(),
        starters: vec!["lick.lua".into()],
        devices: vec!["devices/keys.lua".into()],
        luarc: Some(Luarc::Wrote {
            path: "/c/.luarc.json".into(),
        }),
        builtins: vec![
            copy("synth.wave", CopyOutcome::Written, false),
            copy("synth.osc", CopyOutcome::Refreshed, false),
            copy("synth", CopyOutcome::Current, false),
            copy("synth.lfo", CopyOutcome::Kept, false),
            copy("synth.slope", CopyOutcome::Behind, false),
            copy("synth.input", CopyOutcome::Behind, true),
            copy("synth.output", CopyOutcome::Overwritten, true),
            copy("synth.scene", CopyOutcome::Kept, true),
        ],
    };
    let (pretty, json, toml) = formats(&custom);
    assert_eq!(
        pretty,
        "wrote lick.lua\n\
         added devices/keys.lua\n\
         wrote /c/.luarc.json\n\
         wrote synth.wave\n\
         refreshed synth.osc to the current built-in\n\
         kept synth.lfo: edited\n\
         kept synth.slope: edited, and the built-in has changed since; \
         run synth custom in a terminal to choose\n\
         overwrote synth.output with the new default\n\
         kept synth.scene\n"
    );
    assert_eq!(json["luarc"]["action"], "wrote");
    assert_eq!(json["builtins"][4]["outcome"], "behind");
    assert!(json["builtins"][4].get("asked").is_none());
    assert_eq!(toml["builtins"].as_array().unwrap().len(), 8);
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
        "to load synth's definitions, add to /c/.luarc.json:\n  \"/defs\"\n"
    );
    assert_eq!(json["action"], "by_hand");
}

#[test]
fn uninstall_says_what_went() {
    let (pretty, json, _) = formats(&crate::install::UninstallReport::default());
    assert_eq!(pretty, "nothing removed\n");
    assert_eq!(json["binary"], serde_json::Value::Null);

    let removed = crate::install::UninstallReport {
        binary: Some("/b/synth".into()),
        unpath: Some(crate::install::Unpath {
            dir: "/h/.local/bin".into(),
            profile: "~/.zshenv".into(),
            location: "~/.local/bin".into(),
        }),
        folders: vec!["/h/.config/synth".into()],
        not_removed: vec![],
    };
    let (pretty, json, toml) = formats(&removed);
    assert_eq!(
        pretty,
        "removed /b/synth\n\
         removed ~/.local/bin from $PATH in ~/.zshenv\n\
         removed /h/.config/synth\n"
    );
    assert_eq!(json["unpath"]["profile"], "~/.zshenv");
    assert!(json["unpath"].get("location").is_none());
    assert_eq!(toml["folders"].as_array().unwrap().len(), 1);
}

#[test]
fn config_names_follow_config_lua() {
    let config = crate::script::config_defaults();
    let report = ConfigReport::new(None, &config);
    let (pretty, json, toml) = formats(&report);
    assert!(pretty.starts_with("config\n"), "{pretty}");
    assert!(pretty.contains("no XDG_CONFIG_HOME or HOME (defaults)"));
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
        config: ConfigReport::new(
            Some(Path::new("/c/config.lua")),
            &crate::script::config_defaults(),
        ),
        builtins: vec![Builtin {
            name: "synth.wave",
            state: BuiltinState::Edited,
            path: Some("/c/wave.lua".into()),
        }],
    };
    assert_eq!(doctor.environment.warnings().len(), 2);
    let (pretty, json, toml) = formats(&doctor);
    for section in ["environment\n", "\nconfig\n", "\nbuilt-in copies\n"] {
        assert!(pretty.contains(section), "{section}: {pretty}");
    }
    assert!(pretty.contains("/c/config.lua (none; defaults)"));
    assert!(pretty.contains("edited: /c/wave.lua"));
    assert_eq!(json["environment"]["gating"], "fixed");
    assert_eq!(json["builtins"][0]["state"], "edited");
    assert_eq!(toml["config"]["file_exists"].as_bool(), Some(false));
}
