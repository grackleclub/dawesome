use super::*;

#[derive(Serialize)]
struct Sample {
    name: String,
    count: usize,
}

impl Pretty for Sample {
    fn pretty(&self, _color: bool) -> String {
        format!("{} × {}\n", self.name, self.count)
    }
}

fn sample() -> Sample {
    Sample {
        name: "lick".into(),
        count: 3,
    }
}

#[test]
fn each_format_renders_the_same_fields() {
    let pretty = render(&sample(), Format::Pretty, false).unwrap();
    assert_eq!(pretty, "lick × 3\n");
    let json: serde_json::Value =
        serde_json::from_str(&render(&sample(), Format::Json, false).unwrap()).unwrap();
    assert_eq!(json, serde_json::json!({"name": "lick", "count": 3}));
    let toml: toml::Table = render(&sample(), Format::Toml, false)
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(toml["name"].as_str(), Some("lick"));
    assert_eq!(toml["count"].as_integer(), Some(3));
}
