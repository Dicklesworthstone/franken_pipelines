use super::*;
use fpline_claim::{InjectionPatterns, Label, QueryCut, ScopeId};
use fpline_core::{RuntimeId, WorldId};
use fpline_filing::{
    etariff::{ETARIFF_PARSER_ID, ETARIFF_PARSER_VERSION, EtariffLimits},
    untrusted_ingest::{
        EMBED_INJECTION_PATTERNS_TOML, EtariffRecordMetadata, EtariffUntrustedBatch,
        IngestBoundaryContext, IngestFieldKind, IngestedUntrustedSpan, RawSpanLocator,
        UntrustedIngestError, ingest_etariff_untrusted_text, validate_admitted_source,
    },
};
use fpline_harvest::SourceCatalog;
use fpline_time::{AvailabilityTime, CivilDate};
use std::io::Read;

pub(super) const SOURCE: &str = "ferc.etariff";
const RECORD_KEYS: [&str; 16] = [
    "root",
    "raw_sha256",
    "source",
    "tariff_id",
    "record_id",
    "option_code",
    "version",
    "filing_id",
    "service",
    "title_sha256",
    "from",
    "until",
    "field",
    "span_sha256",
    "unit",
    "basis",
];
const INVALID: Error = Error::Invalid("invalid reviewed tariff record");

impl From<UntrustedIngestError> for Error {
    fn from(error: UntrustedIngestError) -> Self {
        Self::Refusal(error.refusal_code())
    }
}

fn date(s: &str) -> Result<CivilDate> {
    let d = s.parse::<CivilDate>().map_err(|_| INVALID)?;
    require(d.to_string() == s, "expected canonical civil date")?;
    Ok(d)
}
pub(super) fn retrieved(s: &str) -> Result<Instant> {
    if let Some(unix) = s.strip_prefix("unix:") {
        let seconds = unix.parse::<i64>().map_err(|_| INVALID)?;
        require(
            seconds > 0 && unix == seconds.to_string(),
            "invalid harvester retrieval time",
        )?;
        return Ok(Instant::from_unix_seconds(seconds));
    }
    let (day, time) = s
        .strip_suffix('Z')
        .and_then(|v| v.split_once('T'))
        .ok_or(Error::Invalid("expected UTC retrieval timestamp"))?;
    let mut parts = time.split(':');
    let mut next = || {
        parts
            .next()
            .filter(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_digit()))
            .and_then(|v| v.parse::<u8>().ok())
            .ok_or(INVALID)
    };
    let at = Instant::from_utc(date(day)?, next()?, next()?, next()?).map_err(|_| INVALID)?;
    require(parts.next().is_none(), "unexpected UTC suffix")?;
    Ok(at)
}

struct Export {
    spans: SpanIndex,
    cid: String,
    root: Digest,
    batch: EtariffUntrustedBatch,
    url: String,
    retrieved_at: String,
    terms: Digest,
}

pub(super) struct Intake<'a> {
    cas: &'a CasStore,
    // Governed captures use put_bytes. Their admission evidence lives in
    // CELL-SRC, not RawObject metadata. Never mix the two authorities.
    governed: Option<BTreeMap<Digest, (String, String)>>,
    cut: Instant,
    catalog: SourceCatalog,
    patterns: InjectionPatterns,
    // Keep only the current export. The same reviewed sheet often spans
    // several years, but retaining all decoded tariffs would be unbounded.
    cached: Option<Export>,
    versions: BTreeMap<[String; 5], [u8; 32]>,
}

impl<'a> Intake<'a> {
    pub(super) fn new(cas: &'a CasStore, cut: Instant) -> Result<Self> {
        Ok(Self {
            cas,
            governed: None,
            cut,
            catalog: SourceCatalog::embedded().map_err(|_| Error::Invalid("source catalogue"))?,
            patterns: InjectionPatterns::load(EMBED_INJECTION_PATTERNS_TOML)
                .map_err(|_| Error::Invalid("pattern registry"))?,
            cached: None,
            versions: BTreeMap::new(),
        })
    }

    pub(super) fn governed(mut self, exports: BTreeMap<Digest, (String, String)>) -> Self {
        self.governed = Some(exports);
        self
    }

    pub(super) fn catalog(&self) -> &SourceCatalog {
        &self.catalog
    }

    fn load(&self, root: Digest, cid: &str) -> Result<Export> {
        let guarded = self
            .governed
            .as_ref()
            .map(|allowed| allowed.get(&root).ok_or(INVALID))
            .transpose()?;
        let mut reader = self
            .cas
            .open_verified(root)
            .map_err(|_| Error::Refusal(108))?;
        let card = self.catalog.source(SOURCE).ok_or(INVALID)?;
        let url = card.url_template.replace("{cid}", cid);
        let retrieved_at = if let Some((endpoint, timestamp)) = guarded {
            require(endpoint == &url, "wrong governed eTariff CID")?;
            timestamp.clone()
        } else {
            let provenance = reader.manifest().provenance.as_ref().ok_or(INVALID)?;
            validate_admitted_source(&self.catalog, &provenance.source_key)?;
            require(
                provenance.source_key == SOURCE
                    && provenance.locator == url
                    && matches!(
                        (
                            provenance.parser_id.as_str(),
                            provenance.parser_version.as_str()
                        ),
                        (ETARIFF_PARSER_ID, ETARIFF_PARSER_VERSION)
                            | ("fplined-harvester", "0.1.0")
                    ),
                "expected exact public eTariff CID URL and export parser",
            )?;
            provenance.retrieved_at_utc.clone()
        };
        let at = retrieved(&retrieved_at)?;
        if at > self.cut {
            return Err(Error::Refusal(208));
        }
        require(
            reader.remaining_bytes() <= EtariffLimits::default().xml.max_input_bytes as u64,
            "oversized export",
        )?;
        let mut xml = Vec::new();
        reader
            .read_to_end(&mut xml)
            .map_err(|_| Error::Refusal(108))?;
        let batch = self.parse(root, cid, at, &xml)?;
        Ok(Export {
            spans: SpanIndex::build(&batch)?,
            cid: cid.to_owned(),
            root,
            batch,
            url,
            retrieved_at,
            terms: self.catalog.terms_digest(SOURCE).ok_or(INVALID)?,
        })
    }

    pub(super) fn parse(
        &self,
        root: Digest,
        cid: &str,
        at: Instant,
        xml: &[u8],
    ) -> Result<EtariffUntrustedBatch> {
        let terms = self.catalog.terms_digest(SOURCE).ok_or(INVALID)?;
        // A single-object offline replay namespace. This cut has no authority
        // in a service ledger or in a filing decision world.
        let ctx = IngestBoundaryContext {
            world: WorldId::parse("sho.fuelreview.1").map_err(|_| INVALID)?,
            cut: QueryCut::new(
                RuntimeId::parse(&format!("anc_{}", root.to_hex())).map_err(|_| INVALID)?,
                1,
                self.cut,
            )
            .map_err(|_| INVALID)?,
            source_key: SOURCE.to_owned(),
            source_ref: ScopeId::parse(cid).map_err(|_| INVALID)?,
            admission_sequence: 1,
            witness: root,
            available_to_decider: AvailabilityTime::at(at),
            source_lane: Label::public(),
            sender_lane: Label::public(),
            terms_digest: terms,
            language: None,
            redacted_public_counterpart_sha256: None,
        };
        Ok(ingest_etariff_untrusted_text(
            &self.catalog,
            &ctx,
            xml,
            &self.patterns,
        )?)
    }

    fn record(&mut self, v: &Value, cid: &str) -> Result<Value> {
        let key = field(v, "source")?;
        validate_admitted_source(&self.catalog, key)?;
        require(
            key == SOURCE,
            "only keyless public eTariff exports are accepted",
        )?;
        if !v
            .get("version")
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
        {
            return Err(Error::Refusal(221));
        }
        fields(v, &RECORD_KEYS)?;
        let root = digest(get(v, "root")?)?;
        if self
            .cached
            .as_ref()
            .is_none_or(|export| export.root != root || export.cid != cid)
        {
            self.cached = Some(self.load(root, cid)?);
        }
        let export = self.cached.as_ref().ok_or(INVALID)?;
        if source(get(v, "raw_sha256")?)? != export.batch.raw_capture_sha256 {
            return Err(Error::Refusal(108));
        }
        let tariff = field(v, "tariff_id")?.strip_prefix("TRF-").ok_or(INVALID)?;
        let record = field(v, "record_id")?;
        let option = field(v, "option_code")?;
        let version = field(v, "version")?;
        let filing = field(v, "filing_id")?;
        let service = field(v, "service")?;
        require(
            option.len() <= 16 && option.bytes().all(|b| b.is_ascii_alphanumeric()),
            "invalid record option",
        )?;
        require(
            service.len() <= 64
                && service
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"-_./".contains(&b)),
            "expected scoped service identifier",
        )?;
        let from = date(field(v, "from")?)?;
        let until = date(field(v, "until")?)?;
        let as_of = self.cut.to_utc().map_err(|_| INVALID)?.date();
        if from > as_of || until.checked_add_days(-1).map_err(|_| INVALID)? > as_of {
            return Err(Error::Refusal(208));
        }
        require(from < until, "empty service interval")?;
        let mut history = BTreeMap::new();
        let mut selected = None;
        for m in &export.batch.records {
            if m.company_id.as_deref() != Some(cid)
                || m.tariff_id != tariff
                || m.record_id.as_deref() != Some(record)
                || m.option_code.as_deref() != Some(option)
            {
                continue;
            }
            let ver = m.version.as_deref().ok_or(INVALID)?;
            require(m.record_key.is_some(), "invalid eTariff record identity")?;
            let identity = [cid, tariff, record, option, ver].map(str::to_owned);
            if self
                .versions
                .insert(identity, m.content_sha256)
                .is_some_and(|prior| prior != m.content_sha256)
            {
                return Err(Error::Refusal(108));
            }
            let effective = m.current_effective_date.as_deref().map(date).transpose()?;
            let ordered = m.ferc_order_date.as_deref().map(date).transpose()?;
            if ordered.is_some_and(|d| d > as_of) {
                return Err(Error::Refusal(208));
            }
            if ver == version {
                require(
                    m.filing_id.as_deref() == Some(filing) && selected.replace(m).is_none(),
                    "ambiguous filing or record version",
                )?;
            }
            require(
                history.insert((effective, ver), status(m)?).is_none(),
                "duplicate record vintage",
            )?;
        }
        let current = selected.ok_or(Error::Invalid(
            "CID, schedule or version does not match the capture",
        ))?;
        let effective = date(current.current_effective_date.as_deref().ok_or(INVALID)?)?;
        if effective > as_of {
            return Err(Error::Refusal(208));
        }
        require(
            effective <= from
                && !history.keys().any(|(d, ver)| {
                    *ver != version && d.is_some_and(|day| day >= effective && day < until)
                }),
            "conflicting or superseded record in requested interval",
        )?;
        let title =
            export
                .spans
                .get(&export.batch, current, IngestFieldKind::EtariffRecordTitle)?;
        let kind = match field(v, "field")? {
            "plain" => IngestFieldKind::EtariffPlainText,
            "rtf" => IngestFieldKind::EtariffRtfClause,
            _ => return Err(INVALID),
        };
        let clause = export.spans.get(&export.batch, current, kind)?;
        if title.normalized_sha256() != source(get(v, "title_sha256")?)?
            || clause.normalized_sha256() != source(get(v, "span_sha256")?)?
        {
            return Err(Error::Refusal(108));
        }
        let range = match clause.raw_locator() {
            RawSpanLocator::EtariffXml { content_range, .. }
            | RawSpanLocator::EtariffRtf { content_range, .. } => content_range,
            _ => return Err(INVALID),
        };
        // Leave all prose (including quarantined prose) behind the BD-313
        // projection boundary. These receipts cannot be used as text or instructions.
        Ok(object([
            ("selector", v.clone()),
            ("canonical_url", text(&export.url)),
            ("retrieval_time", text(&export.retrieved_at)),
            ("capture_status", text("cas_verified")),
            (
                "licence_class",
                text(
                    self.catalog
                        .terms(SOURCE)
                        .ok_or(INVALID)?
                        .licence_class
                        .as_str(),
                ),
            ),
            ("text_boundary", text("untrusted_data_only")),
            (
                "source_terms_row",
                text(&self.catalog.source(SOURCE).ok_or(INVALID)?.access_terms),
            ),
            ("terms_digest", text(export.terms.to_hex())),
            ("lane_digest", text(clause.lane().digest().to_hex())),
            (
                "pattern_registry",
                text(export.batch.pattern_registry_digest.to_hex()),
            ),
            (
                "raw_content_offsets",
                Value::Array(vec![number(range.start), number(range.end)]),
            ),
            ("canonical_locator", text(clause.canonical_locator())),
            ("adapter", text(clause.adapter_id())),
            (
                "official_status_history",
                Value::Array(history.into_values().collect()),
            ),
        ]))
    }

    pub(super) fn references(&mut self, row: &Value, cid: &str, year: i32) -> Result<Value> {
        let values = get(row, "cash")?;
        let mut service = array(get(row, "clauses")?, 128)?
            .first()
            .map(|v| field(v, "service"))
            .transpose()?;
        fields(values, &CASH)?;
        let mut refs = BTreeMap::new();
        for key in CASH {
            let value = get(values, key)?;
            let reference = if value == &Value::Null {
                Value::Null
            } else {
                validate_basis(value)?;
                let scope = field(value, "service")?;
                require(
                    service.replace(scope).is_none_or(|s| s == scope),
                    "cash reference for a different service",
                )?;
                let start = CivilDate::new(year, 1, 1).map_err(|_| INVALID)?;
                let end = CivilDate::new(year + 1, 1, 1).map_err(|_| INVALID)?;
                require(
                    date(field(value, "from")?)? < end && date(field(value, "until")?)? > start,
                    "cash reference outside the reviewed service year",
                )?;
                self.record(value, cid)?
            };
            refs.insert(key.to_owned(), reference);
        }
        Ok(Value::Object(refs))
    }

    pub(super) fn clauses(
        &mut self,
        row: &Value,
        cid: &str,
        year: i32,
        disposition: &str,
        single: bool,
    ) -> Result<Value> {
        let clauses = array(get(row, "clauses")?, 128)?;
        use fpline_prover::ClauseReview;
        let disposition = ClauseReview::try_from(disposition)
            .map_err(|_| Error::Invalid("unrecognized disposition"))?;
        match disposition {
            ClauseReview::Captured | ClauseReview::NonInKind => require(
                single && !clauses.is_empty(),
                "requires one system and actual clause evidence",
            )?,
            _ => {
                require(
                    clauses.is_empty(),
                    "missing dispositions cannot carry admitted clauses",
                )?;
                return Ok(Value::Array(vec![]));
            }
        }
        let mut timeline = BTreeMap::new();
        let mut service = None;
        for v in clauses {
            validate_basis(v)?;
            require(
                matches!(
                    (disposition, field(v, "basis")?),
                    (ClauseReview::Captured, "receipt" | "delivery")
                        | (ClauseReview::NonInKind, "cost" | "electric_drive")
                ),
                "clause recovery basis differs from disposition",
            )?;
            let name = field(v, "service")?;
            require(
                service.replace(name).is_none_or(|prior| prior == name),
                "ambiguous service",
            )?;
            let start = date(field(v, "from")?)?;
            let end = date(field(v, "until")?)?;
            let segment = (end, self.record(v, cid)?);
            if timeline.get(&start).is_some_and(|prior| prior != &segment) {
                return Err(Error::Refusal(108));
            }
            timeline.insert(start, segment);
        }
        let mut cursor = CivilDate::new(year, 1, 1).map_err(|_| INVALID)?;
        let mut result = Vec::new();
        for (start, (end, clause)) in timeline {
            require(start == cursor, "gap or overlap in service coverage")?;
            cursor = end;
            result.push(clause);
        }
        require(
            cursor == CivilDate::new(year + 1, 1, 1).map_err(|_| INVALID)?,
            "incomplete service year",
        )?;
        Ok(Value::Array(result))
    }
}

/// Import a supplied public export only after passing the same parser-exit
/// boundary as replay. Output pins, never prose. A retry may reuse exactly the
/// same provenance but cannot relabel a previously captured object.
pub(super) fn import(cid: &str, url: &str, time: &str, path: &str, dir: &str) -> Result<Vec<u8>> {
    use fpline_object::{RawProvenance, build_merkle_layout};
    let at = retrieved(time)?;
    let mut cas =
        CasStore::open(dir).map_err(|_| Error::Invalid("cannot open standalone export CAS"))?;
    let intake = Intake::new(&cas, at)?;
    require(
        canonical_cid(cid)
            && url
                == intake
                    .catalog
                    .source(SOURCE)
                    .ok_or(INVALID)?
                    .url_template
                    .replace("{cid}", cid),
        "expected canonical FERC CID and matching catalogue URL",
    )?;
    let limit = EtariffLimits::default().xml.max_input_bytes;
    let mut xml = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(limit as u64 + 1).read_to_end(&mut xml))
        .map_err(|_| Error::Invalid("cannot read public XML export"))?;
    require(xml.len() <= limit, "oversized export")?;
    let root = build_merkle_layout(&xml).root;
    let batch = intake.parse(root, cid, at, &xml)?;
    let spans = SpanIndex::build(&batch)?;
    let field_pin = |record: &EtariffRecordMetadata, kind| -> Result<Value> {
        Ok(spans
            .lookup(&batch, record, kind)?
            .map_or(Value::Null, |s| text(s.normalized_sha256().to_hex())))
    };
    let mut rows = Vec::new();
    for record in &batch.records {
        if record.company_id.as_deref() != Some(cid) {
            continue;
        }
        require(record.record_key.is_some(), "invalid eTariff identity")?;
        let option = record.option_code.as_deref().ok_or(INVALID)?;
        require(
            option.len() <= 16 && option.bytes().all(|b| b.is_ascii_alphanumeric()),
            "invalid record option",
        )?;
        let item = object([
            ("source", text(SOURCE)),
            ("cid", text(cid)),
            ("root", text(root.to_hex())),
            ("raw_sha256", text(batch.raw_capture_sha256.to_hex())),
            ("retrieval_time", text(time)),
            ("canonical_url", text(url)),
            ("tariff_id", text(format!("TRF-{}", record.tariff_id))),
            (
                "record_id",
                text(record.record_id.as_deref().ok_or(INVALID)?),
            ),
            ("option_code", text(option)),
            ("status", status(record)?),
            (
                "title_sha256",
                field_pin(record, IngestFieldKind::EtariffRecordTitle)?,
            ),
            (
                "plain_sha256",
                field_pin(record, IngestFieldKind::EtariffPlainText)?,
            ),
            (
                "rtf_sha256",
                field_pin(record, IngestFieldKind::EtariffRtfClause)?,
            ),
        ]);
        let bytes = json::encode(&item).map_err(|_| INVALID)?;
        require(
            rows.len() + bytes.len() < 32 * 1024 * 1024,
            "inventory too large",
        )?;
        rows.extend_from_slice(&bytes);
        rows.push(b'\n');
    }
    require(!rows.is_empty(), "no records for requested CID")?;
    let provenance = RawProvenance {
        source_key: SOURCE.to_owned(),
        parser_id: ETARIFF_PARSER_ID.to_owned(),
        parser_version: ETARIFF_PARSER_VERSION.to_owned(),
        locator: url.to_owned(),
        retrieved_at_utc: time.to_owned(),
    };
    if !cas.has_root(root) {
        cas.put_raw_object(&xml, provenance.clone())
            .map_err(|_| Error::Invalid("cannot publish public export"))?;
    }
    let stored = cas.verify_object(root).map_err(|_| Error::Refusal(108))?;
    if stored.provenance.as_ref() != Some(&provenance)
        || &stored.raw_sha256 != batch.raw_capture_sha256.as_bytes()
    {
        return Err(Error::Refusal(108));
    }
    Ok(rows)
}

fn validate_basis(v: &Value) -> Result<()> {
    require(
        matches!(
            (field(v, "unit")?, field(v, "basis")?),
            ("Dth" | "Mcf", "receipt" | "delivery")
                | ("USD", "cost" | "deferral" | "settlement")
                | ("kWh" | "MWh", "electric_drive")
        ),
        "unsupported stated unit or basis",
    )
}

fn status(m: &EtariffRecordMetadata) -> Result<Value> {
    let token = |s: Option<&str>| -> Result<Value> {
        match s {
            None => Ok(Value::Null),
            Some(s)
                if s.len() <= 64
                    && s.bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b"-._".contains(&b)) =>
            {
                Ok(text(s))
            }
            _ => Err(INVALID),
        }
    };
    Ok(object([
        ("version", token(m.version.as_deref())?),
        ("filing_id", token(m.filing_id.as_deref())?),
        ("current_status", token(m.record_current_status.as_deref())?),
        ("action", token(m.ferc_action_status.as_deref())?),
        (
            "effective_date",
            token(m.current_effective_date.as_deref())?,
        ),
        ("order_date", token(m.ferc_order_date.as_deref())?),
        (
            "content_sha256",
            text(fpline_formats::hex::encode(&m.content_sha256)),
        ),
    ]))
}

// Avoid rescanning an entire export for each of its records.
struct SpanIndex(BTreeMap<([String; 5], IngestFieldKind), usize>);

impl SpanIndex {
    fn build(batch: &EtariffUntrustedBatch) -> Result<Self> {
        let mut index = BTreeMap::new();
        for (i, s) in batch.text_spans.iter().enumerate() {
            if !matches!(
                s.field_kind(),
                IngestFieldKind::EtariffRecordTitle
                    | IngestFieldKind::EtariffPlainText
                    | IngestFieldKind::EtariffRtfClause
            ) {
                continue;
            }
            let key = match s.raw_locator() {
                RawSpanLocator::EtariffXml {
                    company_id: Some(cid),
                    tariff_id,
                    record_id: Some(record_id),
                    option_code: Some(option_code),
                    version: Some(version),
                    ..
                }
                | RawSpanLocator::EtariffRtf {
                    company_id: Some(cid),
                    tariff_id,
                    record_id,
                    option_code,
                    version,
                    ..
                } => [cid, tariff_id, record_id, option_code, version].map(Clone::clone),
                _ => return Err(INVALID),
            };
            require(
                index.insert((key, s.field_kind()), i).is_none(),
                "ambiguous text locator",
            )?;
        }
        Ok(Self(index))
    }

    fn lookup<'a>(
        &self,
        batch: &'a EtariffUntrustedBatch,
        m: &EtariffRecordMetadata,
        kind: IngestFieldKind,
    ) -> Result<Option<&'a IngestedUntrustedSpan>> {
        let key = [
            m.company_id.as_ref().ok_or(INVALID)?,
            &m.tariff_id,
            m.record_id.as_ref().ok_or(INVALID)?,
            m.option_code.as_ref().ok_or(INVALID)?,
            m.version.as_ref().ok_or(INVALID)?,
        ]
        .map(Clone::clone);
        Ok(self
            .0
            .get(&(key, kind))
            .and_then(|i| batch.text_spans.get(*i)))
    }

    fn get<'a>(
        &self,
        batch: &'a EtariffUntrustedBatch,
        m: &EtariffRecordMetadata,
        kind: IngestFieldKind,
    ) -> Result<&'a IngestedUntrustedSpan> {
        self.lookup(batch, m, kind)?
            .ok_or(Error::Invalid("no matching tariff text field"))
    }
}
