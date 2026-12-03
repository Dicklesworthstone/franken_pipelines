//! Test-only loader for the shared core, authz and verbs WorldId corpus.
#[allow(dead_code)]
#[path = "../../../xtask/src/toml_lite.rs"]
pub(crate) mod toml_lite;

pub const PATH: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../data/fixtures/bd-012/world_id_corpus.toml"
);

#[derive(Debug)]
pub struct Corpus {
    pub valid: Vec<String>,
    pub malformed: Vec<(String, String)>,
}

pub fn load() -> Result<Corpus, String> {
    let source = std::fs::read_to_string(PATH).map_err(|error| format!("{PATH}: {error}"))?;
    parse(&source)
}

pub fn parse(source: &str) -> Result<Corpus, String> {
    let document = toml_lite::parse(source)?;
    if document
        .root
        .get("schema")
        .and_then(toml_lite::Value::as_int)
        != Some(1)
    {
        return Err("expected WorldId corpus schema 1".into());
    }
    let rows = |section: &str| {
        document
            .root
            .get(section)
            .and_then(toml_lite::Value::as_array)
            .filter(|rows| !rows.is_empty())
            .ok_or_else(|| format!("expected nonempty WorldId {section} rows"))
    };
    let valid = rows("valid")?
        .iter()
        .enumerate()
        .map(|(index, row)| required_string(row, "valid", index, "raw"))
        .collect::<Result<_, _>>()?;
    let malformed = rows("malformed")?
        .iter()
        .enumerate()
        .map(|(index, row)| {
            Ok((
                required_string(row, "malformed", index, "raw")?,
                required_string(row, "malformed", index, "expected_error")?,
            ))
        })
        .collect::<Result<_, String>>()?;
    Ok(Corpus { valid, malformed })
}

fn required_string(
    row: &toml_lite::Value,
    section: &str,
    index: usize,
    key: &str,
) -> Result<String, String> {
    row.as_table()
        .and_then(|fields| fields.get(key))
        .and_then(toml_lite::Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| {
            format!(
                "WorldId {section} row {} is missing string field {key}",
                index + 1
            )
        })
}
