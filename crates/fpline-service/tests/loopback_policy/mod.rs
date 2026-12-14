use fpline_envelope::{JsonValue, json};
use std::{collections::BTreeMap, fs, path::Path};

pub fn install(root: &Path, reviewed: i64, allow: &[(&str, &str, &str)]) {
    let dir = root.join("harvester");
    fs::create_dir_all(&dir).unwrap();
    let routes = allow
        .iter()
        .map(|&(key, feed, endpoint)| {
            JsonValue::Object(BTreeMap::from([
                ("source_key".into(), JsonValue::string(key)),
                ("feed".into(), JsonValue::string(feed)),
                ("endpoint".into(), JsonValue::string(endpoint)),
                ("decision".into(), JsonValue::string("allow")),
            ]))
        })
        .collect();
    let doc = JsonValue::Object(BTreeMap::from([
        ("world".into(), JsonValue::string("sho.deplocal.1")),
        (
            "reviewed_at_unix".into(),
            JsonValue::Number(reviewed.to_string()),
        ),
        ("routes".into(), JsonValue::Array(routes)),
    ]));
    fs::write(
        dir.join("loopback-authority.json"),
        json::encode(&doc).unwrap(),
    )
    .unwrap();
}
