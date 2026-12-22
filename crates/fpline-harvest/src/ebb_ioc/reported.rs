//! Decompose one admitted filing into facts without granting a contract,
//! direction of travel, or capacity. A filing act, a source receipt and a
//! query cut are independent inputs. The parser cannot supply any of them.
use super::*;
use fpline_claim::{
    DisclosureVenue, Existence, FilingAdmission, FilingCell, FilingExtraction, FilingFact,
    FilingFactSpec, FilingForm, FilingKey, FilingLocator, FilingPeriod, FilingRespondent,
    FilingValue, FilingVintage, InjectionPatterns, Issuer, Label, LegalFact, LegalStatus,
    Projected, QueryCut, Recipient, Restriction, TextCapture, UntrustedText,
    UntrustedTextAdmission, UntrustedTextData, ViewContext,
};
use fpline_core::WorldId;
use fpline_time::AvailabilityTime;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode {
    Historical,
    Current { max_age_seconds: u64 },
}

pub struct ReportContext<'a> {
    pub run: Digest,
    pub retrieved: Instant,
    pub cut: &'a QueryCut,
    pub mode: Mode,
    pub admission: &'a FilingAdmission,
    pub filing_act: &'a LegalFact,
    pub vintage: FilingVintage,
    pub patterns: &'a InjectionPatterns,
    pub sender: &'a Label,
    pub view: &'a ViewContext<'a>,
}

pub struct ReportedIndex {
    scope: IndexScope,
    mode: Mode,
    cut: QueryCut,
    retrieved: Instant,
    rows: Vec<Reported>,
}

pub struct Reported {
    run: Digest,
    scope: IndexScope,
    row: Record,
    fact: FilingFact,
    data: UntrustedText,
}

/// A private, guarded projection. It cannot be passed as an instruction.
/// The original bytes and the parsed fields share one quarantine result.
pub struct ReportedView<'a> {
    record: &'a Record,
    data: UntrustedTextData,
    fact: &'a FilingFact,
    raw_object_sha256: SourceSha256,
    harvest_run_id: Digest,
    scope: &'a IndexScope,
}

fn private(context: &ViewContext<'_>) -> Result<()> {
    if !matches!(context.viewer.world(), WorldId::ShadowPublic { .. })
        || !matches!(context.viewer.recipient(), Recipient::Principal(_))
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
    {
        return Err(Error::NoAccess);
    }
    Ok(())
}

fn freshness(mode: Mode, scope: &IndexScope, retrieved: Instant, at: Instant) -> Result<()> {
    if retrieved > at || at < scope.period.start() {
        return Err(Error::Future);
    }
    if let Mode::Current { max_age_seconds } = mode {
        let age = at
            .checked_seconds_since(retrieved)
            .map_err(|_| Error::Stale)?;
        if !scope.period.contains(at)
            || !scope.period.contains(retrieved)
            || u64::try_from(age).map_err(|_| Error::Future)? > max_age_seconds
        {
            return Err(Error::Stale);
        }
    }
    Ok(())
}

impl Index<'_> {
    /// The service checks the independent CID crosswalk and verifies the
    /// receipt against CAS before invoking this pure, all-or-nothing pass.
    pub fn report(self, cx: ReportContext<'_>) -> Result<ReportedIndex> {
        private(cx.view)?;
        let at = cx.cut.at();
        if cx.run.as_bytes() == &[0; 32] || !cx.filing_act.verify_identity() {
            return Err(Error::Replay);
        }
        let Ok(Projected::Visible(Ok(act))) = cx.filing_act.project(cx.view) else {
            return Err(Error::NoAccess);
        };
        let publication_time = act.time().publication_time();
        if !matches!(act.issuer(), Issuer::Transporter(cid) | Issuer::Operator(cid) if cid == &self.scope.cid)
            || !act.time().effective().contains_interval(self.scope.period)
        {
            return Err(Error::OutOfScope);
        }
        if at > cx.view.viewer.at()
            || !publication_time.available_by(at)
            || !act.time().record_time().supported().available_by(at)
            || !cx.admission.available_to_decider.available_by(at)
            || cx.admission.sequence > cx.cut.sequence()
        {
            return Err(Error::Future);
        }
        let AvailabilityTime::Supported(available) = cx.admission.available_to_decider else {
            return Err(Error::Future);
        };
        if available.latest() < cx.retrieved || !publication_time.available_by(available.latest()) {
            return Err(Error::Replay);
        }
        freshness(cx.mode, &self.scope, cx.retrieved, at)?;
        if matches!(cx.mode, Mode::Current { .. }) && act.status() != LegalStatus::Filed {
            return Err(Error::Stale);
        }
        if let Some(flag) = self
            .rows
            .first()
            .and_then(|r| r.structured(Column::Revision))
        {
            if (flag == "O") != matches!(cx.vintage, FilingVintage::OriginallyFiled) {
                return Err(Error::OutOfScope);
            }
        }
        let internal = Label::new([Restriction::Internal]).map_err(|_| Error::NoAccess)?;
        let taint = internal.join(cx.sender).map_err(|_| Error::NoAccess)?;
        let capture = TextCapture::new(self.bytes).map_err(|_| Error::Drift)?;
        let id = |s: &str| ScopeId::parse(s).map_err(|_| Error::Drift);
        let parser = FilingExtraction {
            parser: id(PARSER)?,
            // Differently bound column maps are different extractions.
            parser_version: id(&format!("v{VERSION}.{}", self.layout))?,
        };
        let mut rows = Vec::with_capacity(self.rows.len());
        for row in self.rows {
            let token = self
                .bytes
                .get(row.span())
                .and_then(|b| std::str::from_utf8(b).ok())
                .ok_or(Error::Drift)?;
            let key = FilingKey {
                cell: FilingCell {
                    respondent: FilingRespondent::Cid(self.scope.cid.clone()),
                    form: FilingForm::Other(id("form-549b")?),
                    period: FilingPeriod::Duration(self.scope.period),
                    locator: FilingLocator::PageLine {
                        page: "284.13.c".to_owned(),
                        line: row.index.to_string(),
                        column: Some(row.kind.name().to_owned()),
                    },
                },
                vintage: cx.vintage,
            };
            let spec = FilingFactSpec {
                key,
                world: act.world().clone(),
                filing_id: act.instrument().identity.clone(),
                value: FilingValue::text(token).map_err(|_| Error::Drift)?,
                publication_time,
                raw_token: token.to_owned(),
                source_sha256: self.source,
                extraction: parser.clone(),
                confidentiality: internal.clone(),
                rights: cx.admission.restrictions.rights.clone(),
                existence: Existence::ContentOnly,
            };
            let fact = FilingFact::from_admitted_act(
                spec,
                cx.filing_act,
                &cx.admission.restrictions,
                &taint,
            )
            .map_err(|_| Error::OutOfScope)?;
            let data = capture
                .admit(
                    UntrustedTextAdmission {
                        world: act.world().clone(),
                        cut: cx.cut.clone(),
                        source_ref: id(SOURCE)?,
                        capture_sha256: self.source,
                        parser: parser.clone(),
                        locator: format!("284.13.c/{}/{}", row.index, row.kind.name()),
                        language: None,
                        admission: cx.admission.clone(),
                    },
                    row.span(),
                    cx.patterns,
                    &taint,
                )
                .map_err(|e| Error::Refused(e.refusal_code().unwrap_or(344)))?;
            rows.push(Reported {
                run: cx.run,
                scope: self.scope.clone(),
                row,
                fact,
                data,
            })
        }
        Ok(ReportedIndex {
            scope: self.scope,
            mode: cx.mode,
            cut: cx.cut.clone(),
            retrieved: cx.retrieved,
            rows,
        })
    }
}

impl ReportedIndex {
    pub fn scope(&self) -> &IndexScope {
        &self.scope
    }
    pub fn rows(&self) -> &[Reported] {
        &self.rows
    }
    pub fn cut(&self) -> &QueryCut {
        &self.cut
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    /// A historical read never establishes forward coverage, even if the
    /// bytes happen to be recent. Re-check age at the decision itself.
    pub fn require_current(&self, cut: &QueryCut) -> Result<()> {
        if cut.at() < self.cut.at() || cut.sequence() < self.cut.sequence() {
            return Err(Error::Future);
        }
        if matches!(self.mode, Mode::Historical) || cut != &self.cut {
            return Err(Error::Stale);
        }
        freshness(self.mode, &self.scope, self.retrieved, cut.at())
    }
    pub fn ndjson(&self, context: &ViewContext<'_>) -> Result<Vec<u8>> {
        let mut out = Vec::new();
        for reported in &self.rows {
            out.extend_from_slice(&reported.project(context)?.canonical()?);
            out.push(b'\n');
        }
        Ok(out)
    }
}
impl Reported {
    /// A filing handle carries its own disclosure guard. The raw text
    /// projection also requires this guard on every read.
    pub fn fact(&self) -> &FilingFact {
        &self.fact
    }
    pub fn project<'r>(&'r self, context: &ViewContext<'_>) -> Result<ReportedView<'r>> {
        private(context)?;
        let Ok(Projected::Visible(Ok(fact))) = self.fact.project(context) else {
            return Err(Error::NoAccess);
        };
        let Ok(Projected::Visible(Ok(data))) = self.data.project(context) else {
            return Err(Error::NoAccess);
        };
        if fact.source_sha256() != data.source().capture_sha256()
            || sha(fact.raw_token().as_bytes())? != data.text_sha256()
            || !self.fact.verify_identity()
        {
            return Err(Error::Replay);
        }
        Ok(ReportedView {
            record: &self.row,
            data,
            fact: &self.fact,
            raw_object_sha256: fact.source_sha256(),
            harvest_run_id: self.run,
            scope: &self.scope,
        })
    }
}
impl ReportedView<'_> {
    pub fn record(&self) -> &Record {
        self.record
    }
    pub fn data(&self) -> &UntrustedTextData {
        &self.data
    }
    pub fn source(&self) -> SourceSha256 {
        self.raw_object_sha256
    }
    pub fn run(&self) -> Digest {
        self.harvest_run_id
    }
    /// Field values from human-entered columns are accessible only in
    /// this private data lane. Never copy them into a command or log.
    pub fn data_field(&self, column: Column) -> Option<&str> {
        if !column.free_text() {
            return None;
        }
        self.record.values.get(&column).map(String::as_str)
    }
    fn payload(&self) -> V {
        use Column::*;
        let mut fields = vec![
            ("row_index".into(), V::unsigned(self.record.index)),
            ("record_type".into(), V::string(self.record.kind.name())),
            (
                "detail_row".into(),
                self.record.detail.map_or(V::Null, V::unsigned),
            ),
            ("cid".into(), V::string(self.scope.cid())),
            (
                "quarter_as_of".into(),
                V::string(self.scope.quarter.to_string()),
            ),
        ];
        let mut text = Vec::new();
        let mut unknown = Vec::new();
        for &column in Column::ALL {
            if matches!(column, Cid | Quarter) {
                continue;
            }
            let name = column.name();
            let value = match self.record.values.get(&column) {
                Some(s) if matches!(column, Receipt | Delivery) => V::Array(vec![V::string(s)]),
                Some(s) => V::string(s),
                None => {
                    unknown.push(V::string(name));
                    object([("state", V::string("unknown"))])
                }
            };
            let lane = if column.free_text() {
                &mut text
            } else {
                &mut fields
            };
            lane.push((name.to_owned(), value))
        }
        fields.push(("unknown_fields".into(), V::Array(unknown)));
        fields.push(("untrusted_text".into(), V::Object(text)));
        V::Object(fields)
    }
    /// Excludes byte identity for comparing equivalent decoded layouts.
    /// It is not a substitute for the raw filing or harvest receipt.
    pub fn payload_digest(&self) -> Result<Digest> {
        Ok(hash(&encoded(&self.payload())?))
    }
    pub fn canonical(&self) -> Result<Vec<u8>> {
        encoded(&object([
            ("kind", V::string("Reported")),
            ("filing_fact", V::string(self.fact.id().as_str())),
            (
                "raw_object_sha256",
                V::string(self.raw_object_sha256.to_hex()),
            ),
            ("harvest_run_id", V::string(self.harvest_run_id.to_hex())),
            ("row", self.payload()),
            ("matcher", V::string(self.data.matcher_digest().to_hex())),
            (
                "pattern_registries",
                V::Array(
                    self.data
                        .registry_versions()
                        .iter()
                        .map(|d| V::string(d.to_hex()))
                        .collect(),
                ),
            ),
            (
                "quarantine",
                self.data
                    .refusal_code()
                    .map_or(V::Null, |n| V::unsigned(u64::from(n))),
            ),
        ]))
    }
}
