//! A March transportation workpaper. Only the two money legs cross into FA.
//! Python constructs the same sum commitment independently and can open one leaf.
use super::{Result, V, operation};
use fpline_core::hash::hash;
use fpline_fa_bridge::{OutboxDocument, native::NativeRequest, parse_civil_date_strict};
use fpline_formats::testlog::{MAX_RECORD_BYTES, encode_sorted_json, parse_source_json};
use std::{collections::BTreeMap, fs::File, io::Read};

const DOMAIN: &str = "fpline.transport.v1";
pub(super) const KEY: &str = "fpline1:sim.w7kq2ma.00000000:fa.rev:RC:ENT-RC1.A:PM2026-03:g0";
const MARKER: &str = "fpline.synthetic.transport.v1/";

fn digest(tag: &str, fields: impl IntoIterator<Item = V>) -> Result<String> {
    let mut parts = vec![V::string(DOMAIN), V::string(tag)];
    parts.extend(fields);
    Ok(hash(&encode_sorted_json(&V::Array(parts))?).to_hex())
}

struct Node {
    length: u64,
    cents: u64,
    digest: String,
}

impl Node {
    fn wire(self) -> V {
        V::Array(vec![
            V::unsigned(self.length),
            V::unsigned(self.cents),
            V::string(self.digest),
        ])
    }
}

#[derive(Debug, PartialEq)]
pub(super) struct Summary {
    pub count: u64,
    pub cents: u64,
    pub root: String,
}

impl Summary {
    pub fn read(path: &str) -> Result<Self> {
        let mut raw = Vec::new();
        File::open(path)?
            .take(MAX_RECORD_BYTES as u64 + 1)
            .read_to_end(&mut raw)?;
        if raw.len() > MAX_RECORD_BYTES {
            return Err("oversize transportation file".into());
        }
        Self::parse(&raw)
    }

    fn parse(raw: &[u8]) -> Result<Self> {
        let V::Array(lines) = parse_source_json(raw)? else {
            return Err("expected a transportation array".into());
        };
        if !(1..=4096).contains(&lines.len()) {
            return Err("expected 1..4096 transportation lines".into());
        }
        let mut by_id = BTreeMap::new();
        for line in lines {
            if !matches!(&line, V::Object(fields) if fields.len() == 5) {
                return Err("wrong transportation fields".into());
            }
            let identifier = |name| {
                line.get(name)
                    .and_then(V::as_str)
                    .filter(|s| {
                        (1..=48).contains(&s.len())
                            && s.starts_with(|c: char| c.is_ascii_alphanumeric())
                            && s.bytes()
                                .all(|c| c.is_ascii_alphanumeric() || b"._-".contains(&c))
                    })
                    .ok_or("invalid transportation identifier")
            };
            let id = identifier("id")?.to_owned();
            identifier("point")?;
            identifier("contract")?;
            let day = line
                .get("gas_day")
                .and_then(V::as_str)
                .ok_or("missing gas day")?;
            if !day.starts_with("2026-03-") {
                return Err("expected a March 2026 gas day".into());
            }
            parse_civil_date_strict(day)?;
            let Some(V::Number(n)) = line.get("cents") else {
                return Err("expected integer cents".into());
            };
            let cents: u64 = n.parse()?;
            if !(1..=1_000_000_000_000).contains(&cents) || n != &cents.to_string() {
                return Err("invalid transportation amount".into());
            }
            if by_id.insert(id, (line, cents)).is_some() {
                return Err("duplicate transportation receipt id".into());
            }
        }
        // Equal-size adjacent peaks merge from left to right, as in binary addition.
        // The bounds above also bound the entire sum below 2^52.
        let count = by_id.len() as u64;
        let mut peaks: Vec<Node> = Vec::new();
        for (line, cents) in by_id.into_values() {
            let mut node = Node {
                length: 1,
                cents,
                digest: digest("line", [line])?,
            };
            while peaks.last().is_some_and(|p| p.length == node.length) {
                let left = peaks.pop().ok_or("missing peak")?;
                node = Node {
                    length: left.length + node.length,
                    cents: left.cents + node.cents,
                    digest: digest("branch", [left.wire(), node.wire()])?,
                };
            }
            peaks.push(node);
        }
        let cents = peaks.iter().map(|p| p.cents).sum();
        Ok(Self {
            count,
            cents,
            root: digest("peaks", peaks.into_iter().map(Node::wire))?,
        })
    }

    pub fn marker(&self) -> String {
        format!("{MARKER}{}", self.count)
    }

    pub fn commitment(&self) -> Result<V> {
        Ok(super::obj([
            ("count", V::unsigned(self.count)),
            ("cents", V::unsigned(self.cents)),
            ("root", V::string(&self.root)),
            ("debit", V::string(self.leg("131", "debit")?)),
            ("credit", V::string(self.leg("489.2", "credit")?)),
        ]))
    }

    fn leg(&self, account: &str, side: &str) -> Result<String> {
        digest(
            "leg",
            [
                V::string(KEY),
                V::string(account),
                V::string(side),
                V::unsigned(self.count),
                V::unsigned(self.cents),
                V::string(&self.root),
            ],
        )
    }
}

fn field<'a>(v: &'a mut V, key: &str) -> Result<&'a mut V> {
    if let V::Object(fields) = v {
        for (k, value) in fields {
            if k == key {
                return Ok(value);
            }
        }
    }
    Err("missing transport field".into())
}

/// Authenticate the marker on reload too. The ordinary compile path must not
/// silently regenerate ordinal digests for a source-backed month.
pub(super) fn bind(
    docs: &[OutboxDocument],
    requests: &mut [NativeRequest],
    summary: Option<&Summary>,
) -> Result<()> {
    let mut marked = docs
        .iter()
        .filter(|d| d.body.evidence_refs.iter().any(|s| s.starts_with(MARKER)));
    let first = marked.next();
    if first.is_none() && summary.is_none() {
        return Ok(());
    }
    let doc = first.ok_or("missing signed transport source")?;
    let s = summary.ok_or("transport source required for recompile")?;
    let body = &doc.body;
    if marked.next().is_some()
        || body.key.as_str() != KEY
        || body.effective_date != parse_civil_date_strict("2026-03-31")?
        || body.evidence_refs != [s.marker()]
        || body.workpaper.as_ref().map(|p| &p.workpaper_digest)
            != Some(&format!("blake3:{}", s.root))
        || body.entry
            != Some(operation(
                i128::from(s.cents),
                "131",
                "489.2",
                "Transportation receipts",
            ))
    {
        return Err("signed March source or gross amounts differ".into());
    }
    let req = requests
        .iter_mut()
        .find(|r| r.key == KEY && r.outbox_digest == doc.body_digest)
        .ok_or("no matching revenue dispatch")?;
    let V::Array(lines) = field(&mut req.detail, "rows")? else {
        return Err("missing FA source rows".into());
    };
    let [debit, credit] = lines.as_mut_slice() else {
        return Err("expected paired revenue legs".into());
    };
    *field(debit, "source_digest")? = V::string(s.leg("131", "debit")?);
    *field(credit, "source_digest")? = V::string(s.leg("489.2", "credit")?);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{PART201, destination, month, packet_with_source};
    use fpline_fa_bridge::ChartOfAccounts;

    fn row(id: &str, n: u64) -> String {
        format!(r#"{{"gas_day":"2026-03-31","id":"{id}","contract":"C","point":"P","cents":{n}}}"#)
    }

    #[test]
    fn monthly_source_matches_independent_blake3_vector() -> Result<()> {
        // README month, supplied out of order. The two-leaf peak precedes the singleton.
        let summary = Summary::parse(
            br#"[
            {"id":"T2","gas_day":"2026-03-01","contract":"K2","point":"P2","cents":40000000},
            {"id":"T3","gas_day":"2026-03-02","contract":"K1","point":"P1","cents":45000000},
            {"id":"T1","gas_day":"2026-03-01","contract":"K1","point":"P1","cents":40000000}
        ]"#,
        )?;
        assert_eq!(summary.count, 3);
        assert_eq!(summary.cents, 125_000_000);
        assert_eq!(
            summary.root,
            "809199572d0ecd109d7f7ac627464b5c61a54af30b2573c957d19f5604f48bfe"
        );
        Ok(())
    }

    #[test]
    fn net_identical_substitutions_change_the_signed_source() -> Result<()> {
        let parse =
            |lines: Vec<String>| Summary::parse(format!("[{}]", lines.join(",")).as_bytes());
        let a = parse(vec![row("B", 500), row("A", 250), row("C", 500)])?;
        let b = parse(vec![row("A", 249), row("B", 501), row("C", 500)])?;
        assert_eq!(a, parse(vec![row("C", 500), row("B", 500), row("A", 250)])?);
        assert_eq!(a.cents, 1250);
        assert_eq!(a.cents, b.cents);
        assert_ne!(a.root, b.root);
        assert_ne!(a.leg("131", "debit")?, a.leg("489.2", "credit")?);
        let docs = month(0, "test-only", None, Some(&a))?;
        let dest = destination(&"01".repeat(16), "RC", "operator")?;
        let chart = ChartOfAccounts::from_toml(PART201)?;
        let compile =
            |s: Option<&Summary>| packet_with_source(&docs, "test-only", &dest, &chart, s);
        assert!(compile(None).is_err());
        assert!(compile(Some(&b)).is_err());
        let compiled = compile(Some(&a))?;
        let Some(V::Array(rows)) = compiled.get("requests") else {
            return Err("no dispatches".into());
        };
        assert_eq!(rows.len(), 4);
        assert!(parse(vec![row("X", 1), row("X", 1)]).is_err());
        assert!(parse(vec![row("X", 0)]).is_err());
        assert!(parse(vec![row("X", 1).replace("03-31", "04-01")]).is_err());
        Ok(())
    }
}
