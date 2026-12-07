//! Read only the public columns of the build's embedded FMT-LOCK-1 snapshot.
use fpline_envelope::JsonValue;
use fpline_registry::{hash, profile::{self, Value}};
use std::collections::BTreeMap;

const SOURCE: &str = include_str!("../../../franken-stack.lock");
const COLUMNS: [&str; 8] = [
    "id", "name", "pin", "posture", "admission_gate", "drift_gate", "last_verified", "first_needed",
];

pub struct StackSnapshot {
    rows: BTreeMap<String, JsonValue>,
    digest: String,
}

impl StackSnapshot {
    pub fn embedded() -> Result<Self, &'static str> {
        let mut doc = profile::parse(SOURCE).map_err(|_| "invalid embedded stack lock")?;
        if doc.get("schema") != Some(&Value::Int(1)) {
            return Err("unsupported embedded stack-lock schema");
        }
        let Some(Value::Array(items)) = doc.remove("foundation") else {
            return Err("missing foundation rows");
        };
        let mut rows = BTreeMap::new();
        for item in items {
            let Value::Table(row) = item else { return Err("invalid foundation row"); };
            let mut published = BTreeMap::new();
            for column in COLUMNS {
                let Some(Value::Str(value)) = row.get(column) else {
                    return Err("missing public foundation column");
                };
                published.insert(column.to_owned(), JsonValue::string(value));
            }
            let Some(Value::Str(id)) = row.get("id") else { return Err("missing foundation ID"); };
            if id.is_empty() || rows.insert(id.clone(), JsonValue::Object(published)).is_some() {
                return Err("empty or duplicate foundation ID");
            }
        }
        if rows.is_empty() { return Err("empty embedded stack lock"); }
        Ok(Self { rows, digest: hash(SOURCE.as_bytes()).to_string() })
    }

    pub fn ids(&self) -> Vec<String> { self.rows.keys().cloned().collect() }

    pub fn digest(&self) -> &str { &self.digest }

    pub fn show(&self, row: Option<&str>) -> Option<BTreeMap<String, JsonValue>> {
        let selected = match row {
            Some(id) => vec![self.rows.get(id)?.clone()],
            None => self.rows.values().cloned().collect(),
        };
        Some(BTreeMap::from([
            ("rows".into(), JsonValue::Array(selected)),
            ("source".into(), JsonValue::string("franken-stack.lock")),
            ("snapshot_blake3".into(), JsonValue::string(&self.digest)),
            ("stale".into(), JsonValue::Bool(true)),
            ("access_record_written".into(), JsonValue::Bool(false)),
        ]))
    }
}
