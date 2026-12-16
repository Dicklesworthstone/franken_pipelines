//! Reconstruct a BD-314 review from the reader's checked capture set.
//! No caller paths, raw prose, legal classifications, or outcome inputs.
use super::*;
use crate::harvest_store::{
    CaptureError, CapturedBytes, RetainedSourceInput, VerifiedSourceInput, decode_source_input,
    encode_source_input, retain_source_input,
};
use fpline_claim::{SourceRights, SourceSha256};
use fpline_harvest::{SourceCatalog, response::RawMetadata};
use fpline_prover::{ClauseReview, TariffBasis};
use fpline_ratebase::census::CensusKey;

const MAX_EXPORTS: usize = 1024;
const SCHEMA: &str = "fpline.fuel-sources/1";
type Capture<T> = std::result::Result<T, CaptureError>;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Sources {
    review: RetainedSourceInput,
    tolerances: RetainedSourceInput,
    exports: Vec<RetainedSourceInput>,
}

impl Sources {
    pub(crate) fn capture(
        review: &CapturedBytes,
        tolerances: &CapturedBytes,
        exports: &[&CapturedBytes],
    ) -> Capture<Self> {
        if exports.len() > MAX_EXPORTS {
            return Err(CaptureError::Invalid("too many eTariff exports"));
        }
        Ok(Self {
            review: retain_source_input(review)?,
            tolerances: retain_source_input(tolerances)?,
            exports: exports
                .iter()
                .copied()
                .map(retain_source_input)
                .collect::<Capture<_>>()?,
        })
    }

    pub(crate) fn inputs(&self) -> impl Iterator<Item = &RetainedSourceInput> {
        [&self.review, &self.tolerances]
            .into_iter()
            .chain(&self.exports)
    }

    pub(crate) fn handles(&self) -> Capture<Value> {
        Ok(object([
            ("schema", text(SCHEMA)),
            ("review", encode_source_input(&self.review)?),
            ("tolerances", encode_source_input(&self.tolerances)?),
            (
                "exports",
                Value::Array(
                    self.exports
                        .iter()
                        .map(encode_source_input)
                        .collect::<Capture<_>>()?,
                ),
            ),
        ]))
    }

    pub(crate) fn decode(value: &Value) -> Capture<Self> {
        let invalid = || CaptureError::Invalid("invalid fuel manifest capture handles");
        fields(value, &["schema", "review", "tolerances", "exports"]).map_err(|_| invalid())?;
        if value.get("schema").and_then(Value::as_str) != Some(SCHEMA) {
            return Err(invalid());
        }
        let at = |key| value.get(key).ok_or_else(invalid);
        let exports = array(at("exports")?, MAX_EXPORTS).map_err(|_| invalid())?;
        Ok(Self {
            review: decode_source_input(at("review")?)?,
            tolerances: decode_source_input(at("tolerances")?)?,
            exports: exports
                .iter()
                .map(decode_source_input)
                .collect::<Capture<_>>()?,
        })
    }

    /// Called only after both disclosure guards, the anchor checks and
    /// project_source_inputs for every capture in inputs() order.
    pub(crate) fn resolve(
        &self,
        cas: &CasStore,
        roster: &[u8],
        verified: &[VerifiedSourceInput],
    ) -> Option<Review> {
        let [review, tolerance, exports @ ..] = verified else {
            return None;
        };
        if exports.len() != self.exports.len() {
            return None;
        }
        let read = |input: &RetainedSourceInput, checked: &VerifiedSourceInput, limit: usize| {
            if checked.metadata.size > limit as u64
                || checked.metadata.source_sha256 != input.raw.source_sha256
            {
                return None;
            }
            let (_, bytes) = cas.get_verified(input.raw.cas_root).ok()?;
            (hash(&bytes) == input.raw.content_digest).then_some(bytes)
        };
        let bytes = read(&self.review, review, MAX_MANIFEST_BYTES)?;
        let registry =
            tolerance_registry(&read(&self.tolerances, tolerance, json::MAX_BYTES)?).ok()?;
        let inventory = Inventory::read(roster).ok()?;
        let mut replay = Replay::read(&bytes, &inventory).ok()?;
        // A selector cannot cause access to any other object in the daemon CAS.
        if replay.origins.len() != exports.len() {
            return None;
        }
        let intake = clause::Intake::new(cas, inventory.cut).ok()?;
        for (input, actual) in self.exports.iter().zip(exports) {
            let (url, timestamp) = replay.origins.get(&input.raw.cas_root)?;
            let retrieved = clause::retrieved(timestamp).ok()?;
            let metadata = &actual.metadata;
            if metadata.source_sha256 != input.raw.source_sha256 || metadata.status != 200 {
                return None;
            }
            if actual.source_key == clause::SOURCE {
                if !direct_export(
                    intake.catalog(),
                    metadata,
                    actual.restrictions.rights.sources(),
                    url,
                    retrieved,
                ) {
                    return None;
                }
            } else if !inventory.synthetic_replay
                || actual.source_key != review.source_key
                || actual.source_key != tolerance.source_key
                || retrieved > metadata.retrieved_at
                || actual.source_key.starts_with("ebb.")
                || actual.source_key.starts_with("ferc.")
                || intake.catalog().source(&actual.source_key).is_some()
            {
                // Only explicitly synthetic panels can replay copies packaged
                // under the same non-catalogue authority as the test review.
                return None;
            }
        }
        let intake = intake.governed(replay.origins);
        let declaration = declare(&inventory, &replay.plan, &registry, intake).ok()?;
        if declaration.bytes != bytes {
            return None;
        }
        let Value::Object(ref mut plan) = replay.plan else {
            return None;
        };
        let Value::Array(rows) = plan.remove("rows")? else {
            return None;
        };
        // The canonical declaration comparison above pins order as well as
        // cardinality. Do not coalesce distinct systems into a new basis.
        Some(Review {
            digest: self.review.raw.source_sha256,
            tolerance: self.tolerances.raw.source_sha256.to_hex(),
            systems: inventory.systems,
            rows: rows
                .into_iter()
                .map(|row| {
                    let key = (
                        field(&row, "cid").ok()?.to_owned(),
                        i32_value(row.get("year")?).ok()?,
                    );
                    Some((key, row))
                })
                .collect::<Option<_>>()?,
        })
    }
}

/// Bind the public export to its own terms version. A different grant on
/// the same bytes (or the same terms on a different object) is insufficient.
fn direct_export(
    catalog: &SourceCatalog,
    metadata: &RawMetadata,
    rights: &BTreeSet<SourceRights>,
    url: &str,
    retrieved: Instant,
) -> bool {
    metadata.request_method == "GET"
        && metadata.endpoint == url
        && metadata.retrieved_at == retrieved
        && catalog.terms_digest(clause::SOURCE).is_some_and(|terms| {
            rights.contains(&SourceRights {
                source: Digest::from_bytes(*metadata.source_sha256.as_bytes()),
                terms,
            })
        })
}

struct Replay {
    plan: Value,
    origins: BTreeMap<Digest, (String, String)>,
}

impl Replay {
    fn read(bytes: &[u8], inventory: &Inventory) -> Result<Self> {
        let invalid = || Error::Invalid("invalid fuel declaration");
        let mut lines = bytes
            .strip_suffix(b"\n")
            .ok_or_else(invalid)?
            .split(|b| *b == b'\n')
            .map(|line| json::parse(line).map_err(|_| invalid()));
        let header = lines.next().ok_or_else(invalid)??;
        let start = i32_value(get(&header, "window_start")?)?;
        let Value::Object(mut plan) = inventory.template(start)? else {
            return Err(invalid());
        };
        for key in ["policy_digest", "open_after_unix_secs", "tolerance_id"] {
            plan.insert(key.into(), get(&header, key)?.clone());
        }
        let mut origins = BTreeMap::new();
        let mut selector = |record: &Value| -> Result<Value> {
            let value = get(record, "selector")?;
            let root = digest(get(value, "root")?)?;
            let origin = (
                field(record, "canonical_url")?.to_owned(),
                field(record, "retrieval_time")?.to_owned(),
            );
            if origins
                .insert(root, origin.clone())
                .is_some_and(|old| old != origin)
            {
                return Err(Error::Refusal(108));
            }
            Ok(value.clone())
        };
        let mut rows = Vec::new();
        for line in lines {
            if rows.len() >= inventory.systems.len() {
                return Err(invalid());
            }
            let row = line?;
            let clauses = array(get(&row, "clauses")?, 128)?
                .iter()
                .map(&mut selector)
                .collect::<Result<_>>()?;
            let mut cash = BTreeMap::new();
            for key in CASH {
                let record = get(get(&row, "cash")?, key)?;
                cash.insert(
                    key.to_owned(),
                    if record == &Value::Null {
                        Value::Null
                    } else {
                        selector(record)?
                    },
                );
            }
            rows.push(object([
                ("cid", get(&row, "cid")?.clone()),
                ("year", get(&row, "year")?.clone()),
                ("disposition", get(&row, "disposition")?.clone()),
                ("clauses", Value::Array(clauses)),
                ("cash", Value::Object(cash)),
            ]));
        }
        plan.insert("rows".into(), Value::Array(rows));
        Ok(Self {
            plan: Value::Object(plan),
            origins,
        })
    }
}

pub(crate) struct Review {
    digest: SourceSha256,
    tolerance: String,
    systems: BTreeMap<Key, BTreeSet<FilingDimensionValue>>,
    rows: BTreeMap<Key, Value>,
}

impl Review {
    pub(crate) fn matches<'a>(&self, keys: impl Iterator<Item = &'a CensusKey>) -> bool {
        let mut actual = BTreeMap::<Key, BTreeSet<_>>::new();
        for key in keys {
            actual
                .entry((key.cid.as_str().to_owned(), key.year))
                .or_default()
                .insert(key.system.clone());
        }
        actual == self.systems
    }

    pub(crate) fn row(&self, cid: &str, year: i32) -> Option<&Value> {
        self.rows.get(&(cid.to_owned(), year))
    }

    pub(crate) fn basis(&self, cid: &str, year: i32) -> Option<TariffBasis> {
        let disposition = field(self.row(cid, year)?, "disposition").ok()?;
        Some(TariffBasis::Reviewed {
            review_sha256: self.digest,
            disposition: ClauseReview::try_from(disposition).ok()?,
        })
    }

    pub(crate) fn citation(&self, cid: &str, year: i32) -> Option<Value> {
        Some(object([
            ("review_sha256", text(self.digest.to_hex())),
            ("tolerances_sha256", text(&self.tolerance)),
            ("scope", text("capture_review_only")),
            (
                "unknown_reason",
                text(self.basis(cid, year)?.unknown_reason()?),
            ),
            ("filer_year", self.row(cid, year)?.clone()),
        ]))
    }
}

#[test]
fn direct_export_requires_the_material_grant_for_this_capture_and_terms() {
    let xml =
        include_bytes!("../../../../data/fixtures/untrusted_ingest/etariff_m0_four_systems.xml");
    let sha =
        |b: &[u8]| SourceSha256::parse_hex(&fpline_formats::hex::encode(&sha256_bytes(b))).unwrap();
    let catalog = SourceCatalog::embedded().unwrap();
    let url = "https://etariff.ferc.gov/TariffList.aspx?cid=C000626";
    let time = clause::retrieved("2026-01-02T00:00:00Z").unwrap();
    let metadata = RawMetadata {
        source_sha256: sha(xml),
        request_method: "GET".into(),
        request_body_sha256: sha(b""),
        size: xml.len() as u64,
        media_type: "application/xml".into(),
        endpoint: url.into(),
        status: 200,
        etag: None,
        last_modified: None,
        retrieved_at: time,
        request_id: hash(b"synthetic request"),
        plan: hash(b"synthetic plan"),
        label: fpline_claim::Label::public(),
    };
    let right = catalog
        .bind_source(
            clause::SOURCE,
            "ferc/etariff",
            Digest::from_bytes(sha256_bytes(xml)),
        )
        .unwrap()
        .rights();
    let rights = BTreeSet::from([right]);
    let accepts = |rights, endpoint, at| direct_export(&catalog, &metadata, rights, endpoint, at);
    assert!(accepts(&rights, url, time));
    assert!(!accepts(
        &rights,
        "https://etariff.ferc.gov/TariffList.aspx?cid=C001060",
        time
    ));
    assert!(!accepts(&rights, url, time.checked_add_seconds(1).unwrap()));
    let crossed = BTreeSet::from([
        SourceRights {
            source: hash(b"other export"),
            ..right
        },
        SourceRights {
            terms: hash(b"other terms"),
            ..right
        },
    ]);
    assert!(!accepts(&crossed, url, time));
}
