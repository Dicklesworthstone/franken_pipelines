//! Pure Form 6 Page 700 re-renderer (`render_form6_p700`, `BD-091`, `§28.3–§28.10`).
//!
//! Calls `fpline_cos::cos` directly so Ratebase and Stamp execute the exact same cost-of-service
//! calculation (`INV-TRF-06`, `INV-RB-06`). Outputs are byte-deterministic (`INV-FILE-02`),
//! invariant to `FilingSelection` permutation and unrelated respondents, never plug missing
//! inputs (`INV-FILE-03`), and lint every rendered text segment through `WordingLint`
//! (`RenderContext::FilingDraft`, `INV-FILE-08`).

use crate::concept_map::{ConceptMap, hex32};
use crate::guard::{AssuranceGuard, DraftFlags, is_valid_prefixed_id};
use crate::pct::{CeilingComparison, PctInput, PctScreen, evaluate_usd_pct_screen};
use crate::spec::{EditCheck, EditCheckOutcome, FilingSpec};
use crate::{DRAFT_WATERMARK, StampError};
use fpline_claim::{
    DisclosureForm, DisclosureUse, DisclosureVenue, FilingForm, FilingLocator,
    FilingPeriod, FilingRespondent, FilingSelection, FilingValueView, Label, Projected, Recipient,
    RecordError, ScopeId, ViewContext, ViewerContext, project_filing_calculation,
};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use fpline_core::hash::{Digest, Hasher, hash};
use fpline_cos::{CosError, MissingReason, Page700Line, Page700Rules, cos};
use fpline_money::{Ccy, Money};
use fpline_registry::wording::{RenderContext, TextSegment, WordingLint};
use fpline_units::Rational;
use std::collections::BTreeMap;

/// Target audience classification enforcing `OPEN-NAMING-PUBLIC` and `G-FILE-2`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Audience {
    Internal,
    Public,
}

/// Optional cross-schedule and supplemental Page 700 inputs (`§28.4`).
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct CrossScheduleInputs {
    /// Line 10 total interstate operating revenues (USD exact minor cents).
    pub line10_revenue: Option<Money>,
    /// Line 11 interstate barrels reported on Page 700.
    pub line11_barrels: Option<i128>,
    /// Line 12 interstate barrel-miles reported on Page 700.
    pub line12_barrel_miles: Option<i128>,
    /// Pages 600-601 comparison barrels (`Order 767`).
    pub pages_600_barrels: Option<i128>,
    /// Pages 600-601 comparison barrel-miles (`Order 767`).
    pub pages_601_barrel_miles: Option<i128>,
    /// Annual sum of CER monthly throughput barrels (`SYS-LIQ-1`, ±1% check, `KA-RB-03`).
    pub cer_annual_barrels: Option<i128>,
    /// Separate PCT inputs (kept strictly apart from `ceiling`).
    pub pct: Option<PctInput>,
    /// Separate `18 CFR §343.2(c)(1)` ceiling comparison.
    pub ceiling: Option<CeilingComparison>,
    /// Optional non-GAAP item labels — Page 700 allows NONE (`FPLINE-REF-796`).
    pub non_gaap_labels: Vec<String>,
    /// Optional plug map — Stamp forbids ALL plugs (`FPLINE-REF-107`).
    pub plug_overrides: BTreeMap<String, Money>,
    /// Optional authored notes or `ValidatedQuote` spans to include and lint (`INV-FILE-08`).
    pub notes: Vec<TextSegment>,
    /// Optional requested real-pipeline display label (refused `346` on public audience).
    pub pipeline_label: Option<String>,
    /// Optional expected concept Clark names by line for concept-map mutation / diff reporting.
    pub expected_concepts: BTreeMap<String, String>,
    /// Optional expected filed amounts by line for explicit diff listing (never auto-corrected).
    pub expected_amounts: BTreeMap<String, Money>,
    /// When `true`, an identity mismatch (`computed_total != filed_total`) is listed as a failed
    /// `edc_p700_identity` check; when `false`, an unexplained mismatch refuses `FPLINE-REF-798`.
    pub record_identity_mismatch_as_edit_failure: bool,
    /// Optional explicit flag assertion request (any D-02 flag name refuses `FPLINE-REF-307`).
    pub requested_flag_assertions: Vec<String>,
}

/// Complete pure input bundle to [`render_form6_p700`].
pub struct RenderRequest<'a> {
    pub spec: Option<&'a FilingSpec>,
    pub concept_map: &'a ConceptMap,
    pub rules: &'a Page700Rules,
    pub selections: &'a [FilingSelection],
    pub sender: &'a Label,
    pub view_context: &'a ViewContext<'a>,
    pub audience: Audience,
    pub assurance: AssuranceGuard,
    pub wording_lint: &'a WordingLint,
    pub extra: CrossScheduleInputs,
}

/// One re-rendered Form 6 Page 700 line preserving source `FilingFact` lineage.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftLine {
    pub line: String,
    pub caption: String,
    pub concept: String,
    pub sign: String,
    pub scale: u8,
    pub unit: String,
    pub amount: Option<Money>,
    pub quantity_scalar: Option<i128>,
    pub source_fact_id: Option<String>,
    pub raw_token: Option<String>,
    pub locator_desc: String,
}

/// Explicit gap for a missing or unruled nil/withdrawn Page 700 line (`INV-FILE-03`, never plugged).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftGap {
    pub line: String,
    pub concept: String,
    pub reason: String,
    pub evidence_needed: String,
}

/// Explicit difference recorded during re-render (listed with locator, never corrected).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftDiff {
    pub line: String,
    pub field: String,
    pub expected: String,
    pub observed: String,
    pub locator: String,
}

/// One watermarked rendered draft page.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DraftPage {
    pub page_number: u32,
    pub schedule: String,
    pub watermark: String,
    pub lines: Vec<DraftLine>,
    pub rendered_notes: Vec<String>,
}

/// Immutable Form 6 Page 700 `Draft` (`drf_*`, `§28.3`, `INV-FILE-02`).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Draft {
    pub id: String,
    pub form: String,
    pub form_year: i32,
    pub respondent_cid: String,
    pub period_start_unix: i64,
    pub period_end_unix: i64,
    pub filing_spec_id: String,
    pub rule_citation: String,
    pub edition_date: String,
    pub concept_map_id: String,
    pub concept_map_version: String,
    pub concept_map_sha256_hex: String,
    pub watermark: String,
    pub pages: Vec<DraftPage>,
    pub gaps: Vec<DraftGap>,
    pub diffs: Vec<DraftDiff>,
    pub edit_checks: Vec<EditCheck>,
    pub computed_total_cos: Option<Money>,
    pub filed_total_cos: Option<Money>,
    pub cos_residual: Option<Money>,
    pub revenue_cos_ratio: Option<Rational>,
    pub pct_screen: Option<PctScreen>,
    pub ceiling_comparison: Option<CeilingComparison>,
    pub assurance: AssuranceGuard,
    pub flags: DraftFlags,
    pub draft_digest: Digest,
    /// Source-bound exact Form 2 values and snapshot pins. Absent on Page 700.
    pub form2: Option<crate::form2::Form2DraftEvidence>,
}

impl ClassifiedOutput for Draft {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

impl Draft {
    /// Deterministic canonical byte encoding of the rendered draft (`INV-FILE-02`).
    #[must_use]
    pub fn canonical_bytes(&self) -> Vec<u8> {
        let mut bytes = encode_draft_body(
            &self.form,
            self.form_year,
            &self.respondent_cid,
            self.period_start_unix,
            self.period_end_unix,
            &self.filing_spec_id,
            &self.rule_citation,
            &self.edition_date,
            &self.concept_map_id,
            &self.concept_map_version,
            &self.concept_map_sha256_hex,
            &self.watermark,
            &self.pages,
            &self.gaps,
            &self.diffs,
            &self.edit_checks,
            self.computed_total_cos,
            self.filed_total_cos,
            self.cos_residual,
            self.revenue_cos_ratio,
            self.pct_screen,
            self.ceiling_comparison,
            &self.assurance,
            &self.flags,
        );
        if let Some(evidence) = &self.form2 { evidence.encode(&mut bytes); }
        bytes
    }
}

/// Gate presenting a draft as an external filing (`FPLINE-REF-795 DraftAsFiled`, exit 3).
/// Only a separate `DisclosureAct` (`dsa_*`) outside Stamp may evidence external submission.
pub fn present_draft_as_filed(draft: &Draft, disclosure_act_id: Option<&str>) -> Result<String, StampError> {
    let Some(dsa) = disclosure_act_id.map(str::trim).filter(|s| !s.is_empty()) else {
        return Err(StampError::DraftAsFiled(
            "draft cannot be presented as filed without an external DisclosureAct (dsa_*)",
        ));
    };
    if !is_valid_prefixed_id(dsa, "dsa_") {
        return Err(StampError::DraftAsFiled(
            "external filing citation requires a canonical ASCII `dsa_` DisclosureAct identifier",
        ));
    }
    Ok(format!("draft={} referenced_by_disclosure_act={dsa}", draft.id))
}

/// Pure FERC Form 6 Page 700 re-renderer (`render::form6_p700@<form_year>`).
///
/// Reuses `fpline_cos::cos` directly for cost-of-service computation (`INV-TRF-06`).
pub fn render_form6_p700(req: &RenderRequest<'_>) -> Result<Draft, StampError> {
    // 1. G-FILE-1: refuse any explicit caller request to assert a D-02 hard-false flag.
    for flag_req in &req.extra.requested_flag_assertions {
        DraftFlags::refuse_flag_assertion(flag_req)?;
    }

    // 2. G-FILE-2 & OPEN-NAMING-PUBLIC audience wall checks (checked BEFORE touching content!).
    let venue_is_public = matches!(req.audience, Audience::Public)
        || !matches!(req.view_context.usage.venue, DisclosureVenue::Internal(_))
        || matches!(req.view_context.viewer.recipient(), Recipient::Public);
    if venue_is_public {
        let rspec_pub = req.rules.spec();
        let any_rule_restricted = !req.sender.is_public()
            || !rspec_pub.admission.restrictions.label.is_public()
            || rspec_pub
                .blank_zero_rules
                .iter()
                .any(|r| !r.admission.restrictions.label.is_public());
        let caller_venue_public = matches!(req.view_context.usage.venue, DisclosureVenue::Public(_));
        let mut rights_err: Option<fpline_claim::ClaimError> = None;
        let selections_public = if any_rule_restricted {
            false
        } else {
            let world = rspec_pub.scope.world.clone();
            let sel_refs: Vec<&FilingSelection> = req.selections.iter().collect();
            let add_refs: Vec<&fpline_claim::SourceRestrictions> =
                std::iter::once(&rspec_pub.admission.restrictions)
                    .chain(rspec_pub.blank_zero_rules.iter().map(|r| &r.admission.restrictions))
                    .collect();
            let venue_res = match &req.view_context.usage.venue {
                v @ DisclosureVenue::Public(_) => Ok(v.clone()),
                _ => ScopeId::parse("public-wall").map(DisclosureVenue::Public),
            };
            match venue_res {
                Ok(venue) => {
                    let viewer = ViewerContext::from_resolved(
                        world.clone(),
                        Recipient::Public,
                        req.view_context.viewer.purpose().clone(),
                        req.view_context.viewer.at(),
                    );
                    let usage = DisclosureUse {
                        venue,
                        form: DisclosureForm::TypedValue,
                        sources: req.view_context.usage.sources.clone(),
                    };
                    // Reuse caller's policy, purpose, and (when already public) venue: `satisfies()`
                    // ignores principal EntitlementGrants for `Recipient::Public`, while preserving
                    // true world labels and RightsGrants.
                    let pub_ctx = ViewContext {
                        viewer: &viewer,
                        policy: req.view_context.policy,
                        usage: &usage,
                    };
                    match project_filing_calculation::<(), RecordError>(
                        &world,
                        &sel_refs,
                        &add_refs,
                        req.sender,
                        &pub_ctx,
                        || Ok(()),
                    ) {
                        Ok(Projected::Visible(Ok(()))) => true,
                        // `guard()` already verified world, sender, selection, and rule labels are
                        // `Label::public()` before invoking `materialize()`; preserve 344 rights
                        // refusals to surface after `RealPipelineNamed` (346) instead of masking
                        // them as `SocWall` (301) or discarding them.
                        Ok(Projected::Visible(Err(RecordError::Input(e)))) => match &e {
                            fpline_claim::ClaimError::Refused(r)
                                if r.code == fpline_claim::RefusalCode::RealPipelineNamed =>
                            {
                                true
                            }
                            fpline_claim::ClaimError::Refused(r)
                                if caller_venue_public && r.code == fpline_claim::RefusalCode::GrantConditionsExceeded =>
                            {
                                rights_err = Some(e);
                                true
                            }
                            _ => false,
                        },
                        Err(e) => match &e {
                            fpline_claim::ClaimError::Refused(r)
                                if caller_venue_public && r.code == fpline_claim::RefusalCode::GrantConditionsExceeded =>
                            {
                                rights_err = Some(e);
                                true
                            }
                            _ => false,
                        },
                        _ => false,
                    }
                }
                Err(_) => false,
            }
        };
        if !selections_public {
            return Err(StampError::SocWall(
                "restricted or MNPI input cannot enter a public-audience Stamp render",
            ));
        }
        if let Some(err) = rights_err {
            return Err(StampError::Claim(err));
        }
        if let Some(ref lbl) = req.extra.pipeline_label
            && !lbl.trim().is_empty()
        {
            return Err(StampError::RealPipelineNamed {
                pipeline_label: lbl.clone(),
            });
        }
        return Err(StampError::SocWall(
            "M0 Stamp Page 700 drafts are internal-only under OPEN-NAMING-PUBLIC",
        ));
    }

    // 3. G-FILE-3: FilingSpec (`fsp_*`) with edition-dated rule citation is mandatory.
    let Some(spec) = req.spec else {
        return Err(StampError::MissingRuleCitation("missing FilingSpec (fsp_*) for Form 6 Page 700"));
    };
    spec.validate()?;
    if spec.form != "6" {
        return Err(StampError::TaxonomyUnmapped("Page 700 renderer requires a Form 6 FilingSpec"));
    }
    let rspec = req.rules.spec();
    if spec.form_year != rspec.calendar_year {
        return Err(StampError::TaxonomyUnmapped("FilingSpec form_year disagrees with Page700Rules calendar_year"));
    }
    if spec.concept_map_version != req.concept_map.taxonomy_version() {
        return Err(StampError::TaxonomyUnmapped("FilingSpec concept_map_version disagrees with loaded ConceptMap"));
    }
    if spec.concept_map_sha256 != req.concept_map.sha256() {
        return Err(StampError::ConceptMapDigestMismatch {
            expected: hex32(spec.concept_map_sha256),
            actual: req.concept_map.sha256_hex(),
        });
    }
    req.concept_map.require_covers_year(spec.form_year)?;

    // 4. Reject plug attempts (107) and non-GAAP lines on Page 700 (796).
    if let Some((line, _)) = req.extra.plug_overrides.iter().next() {
        return Err(StampError::PlugAttempt {
            line: line.clone(),
            detail: "missing Page 700 inputs must remain explicit gaps, never plugged values",
        });
    }
    if let Some(lbl) = req.extra.non_gaap_labels.first() {
        return Err(StampError::NonGaapUnreconciled { label: lbl.clone() });
    }

    // 5. Ensure all 7 core COS lines exist in the shared ConceptMap (`797 TaxonomyUnmapped`),
    //    and any XBRL binding element matches the shared ConceptMap (`INV-FILE-04`).
    for line in Page700Line::ALL {
        let Some(entry) = req.concept_map.entry_for_line(line.printed_line()) else {
            return Err(StampError::TaxonomyUnmapped(
                "shared concept map omits a mandatory Page 700 COS line",
            ));
        };
        for bn in rspec.bindings.iter().filter(|b| b.line == line) {
            if let FilingLocator::Xbrl { element, .. } | FilingLocator::XbrlText { element, .. } =
                &bn.cell.locator
                && (element.namespace != entry.concept.namespace
                    || element.local_name != entry.concept.local_name)
            {
                return Err(StampError::TaxonomyUnmapped(
                    "XBRL binding element disagrees with shared concept map entry",
                ));
            }
        }
    }

    let respondent_cid = match &rspec.respondent {
        FilingRespondent::Cid(c) => c.as_str().to_owned(),
        _ => return Err(StampError::InvalidInput("Page 700 requires canonical FERC CID")),
    };

    // 6. Filter strictly to the target respondent, Form 6, annual period, and Page 700 COS cells
    //    (unrelated filers or other Form 6 pages/schedules leave the draft byte-identical!), and
    //    sort deterministically for permutation invariance.
    //    FERC files lines 7c and 8 at the year-end instant; such a cell passes only as an
    //    XBRL cell equal to one of the rules' bindings, which the kernel validated.
    let target_period = FilingPeriod::Duration(req.rules.period());
    let year_end = FilingPeriod::Instant(req.rules.period().end());
    let mut relevant: Vec<FilingSelection> = req
        .selections
        .iter()
        .filter(|sel| {
            let cell = &sel.fact().key().cell;
            let in_year = cell.period == target_period
                || (cell.period == year_end && matches!(cell.locator, FilingLocator::Xbrl { .. }));
            if cell.respondent != rspec.respondent || cell.form != FilingForm::Form6 || !in_year {
                return false;
            }
            match &cell.locator {
                FilingLocator::PageLine { page, line, .. } => {
                    page == "700" && Page700Line::ALL.iter().any(|l| l.printed_line() == line)
                }
                FilingLocator::Xbrl { .. } | FilingLocator::XbrlText { .. } => {
                    rspec.bindings.iter().any(|bn| bn.cell == *cell)
                }
            }
        })
        .cloned()
        .collect();
    relevant.sort_by(|a, b| {
        let la = rspec.bindings.iter().find(|bn| bn.cell == a.fact().key().cell).map(|bn| bn.line);
        let lb = rspec.bindings.iter().find(|bn| bn.cell == b.fact().key().cell).map(|bn| bn.line);
        (la, format!("{:?}", a.fact().id())).cmp(&(lb, format!("{:?}", b.fact().id())))
    });

    // 7. Invoke the SINGLE production `fpline_cos::cos()` kernel (`INV-TRF-06`, `INV-RB-06`).
    let projected = cos(req.rules, &relevant, req.sender, req.view_context).map_err(StampError::Claim)?;
    let cos_outcome = match projected {
        Projected::Visible(inner) => inner,
        _ => {
            return Err(StampError::SocWall(
                "disclosure policy withheld Page 700 COS calculation from caller",
            ));
        }
    };

    let mut lines = Vec::new();
    let mut gaps = Vec::new();
    let mut diffs = Vec::new();
    let mut edit_checks = Vec::new();
    let (computed_total_cos, filed_total_cos, cos_residual);

    match cos_outcome {
        Ok(calc) => {
            let view_proj = calc.project(req.view_context).map_err(StampError::Claim)?;
            let view = match view_proj {
                Projected::Visible(Ok(v)) => v,
                Projected::Visible(Err(e)) => return Err(StampError::Cos(e)),
                _ => return Err(StampError::SocWall("COS view withheld by disclosure policy")),
            };
            for line in Page700Line::ALL {
                let printed = line.printed_line();
                let entry = req.concept_map.entry_for_line(printed).expect("verified above");
                let comp = &view.components()[&line];
                let fact = comp.selection().fact();
                let loc_desc = describe_locator(&fact.key().cell.locator);
                let fact_id_str = format!("{}", fact.id());
                check_expected_line(
                    printed,
                    &entry.concept.to_clark(),
                    Some(comp.amount()),
                    &loc_desc,
                    &req.extra,
                    &mut diffs,
                )?;
                lines.push(DraftLine {
                    line: printed.to_owned(),
                    caption: entry.caption.clone(),
                    concept: entry.concept.to_clark(),
                    sign: entry.sign.clone(),
                    scale: entry.scale,
                    unit: entry.unit_output.clone(),
                    amount: Some(comp.amount()),
                    quantity_scalar: None,
                    source_fact_id: Some(fact_id_str),
                    raw_token: Some(fact.raw_token().to_owned()),
                    locator_desc: loc_desc,
                });
            }
            computed_total_cos = Some(view.computed_total());
            filed_total_cos = Some(view.filed_total());
            cos_residual = Some(view.residual());
            let id_ok = view.residual().minor() == 0;
            if !id_ok && !req.extra.record_identity_mismatch_as_edit_failure {
                return Err(StampError::Page700IdentityUnexplained {
                    computed_minor: view.computed_total().minor(),
                    filed_minor: view.filed_total().minor(),
                    residual_minor: view.residual().minor(),
                });
            }
            edit_checks.push(EditCheck {
                id: format!("edc_p700_identity_{respondent_cid}_{}", spec.form_year),
                rule_source: "Order 783 App. B: line 9 == lines 1+2+3+4+7c+8".into(),
                lines: vec!["1".into(), "2".into(), "3".into(), "4".into(), "7c".into(), "8".into(), "9".into()],
                outcome: if id_ok { EditCheckOutcome::Pass } else { EditCheckOutcome::Fail },
                detail: format!(
                    "computed_minor={} filed_minor={} residual_minor={}",
                    view.computed_total().minor(),
                    view.filed_total().minor(),
                    view.residual().minor()
                ),
            });
            if !id_ok {
                diffs.push(DraftDiff {
                    line: "9".into(),
                    field: "identity_residual".into(),
                    expected: format!("{} USD cents", view.computed_total().minor()),
                    observed: format!("{} USD cents", view.filed_total().minor()),
                    locator: "page=700,line=9".into(),
                });
            }
        }
        Err(CosError::Incomplete { missing }) => {
            // INV-FILE-03: Never plug or synthesize missing lines or recompute line 9 into place!
            let by_line: BTreeMap<Page700Line, &FilingSelection> = relevant
                .iter()
                .filter_map(|sel| {
                    rspec
                        .bindings
                        .iter()
                        .find(|b| b.cell == sel.fact().key().cell)
                        .map(|b| (b.line, sel))
                })
                .collect();
            let mut missing_map = BTreeMap::new();
            for m in &missing {
                let reason = match &m.reason {
                    MissingReason::Absent => "absent_filing_fact".to_owned(),
                    MissingReason::ReportedNil { reason } => format!("reported_nil:{}", reason.as_str()),
                    MissingReason::Withdrawn { reason } => format!("withdrawn:{}", reason.as_str()),
                };
                missing_map.insert(m.line, reason);
            }
            let mut recorded_filed_total = None;
            for line in Page700Line::ALL {
                let printed = line.printed_line();
                let entry = req.concept_map.entry_for_line(printed).expect("verified above");
                if let Some(reason) = missing_map.get(&line) {
                    let (src_id, raw_tok, gap_loc) = if let Some(sel) = by_line.get(&line) {
                        let fact = sel.fact();
                        (
                            Some(format!("{}", fact.id())),
                            Some(fact.raw_token().to_owned()),
                            describe_locator(&fact.key().cell.locator),
                        )
                    } else {
                        (None, None, format!("gap:page=700,line={printed}"))
                    };
                    check_expected_line(
                        printed,
                        &entry.concept.to_clark(),
                        None,
                        &gap_loc,
                        &req.extra,
                        &mut diffs,
                    )?;
                    gaps.push(DraftGap {
                        line: printed.to_owned(),
                        concept: entry.concept.to_clark(),
                        reason: reason.clone(),
                        evidence_needed: format!(
                            "Admitted Form 6 Page 700 line {printed} FilingFact ({}) for {respondent_cid} FY{}",
                            entry.concept.to_clark(),
                            spec.form_year
                        ),
                    });
                    lines.push(DraftLine {
                        line: printed.to_owned(),
                        caption: entry.caption.clone(),
                        concept: entry.concept.to_clark(),
                        sign: entry.sign.clone(),
                        scale: entry.scale,
                        unit: entry.unit_output.clone(),
                        amount: None,
                        quantity_scalar: None,
                        source_fact_id: src_id,
                        raw_token: raw_tok,
                        locator_desc: gap_loc,
                    });
                } else if let Some(sel) = by_line.get(&line) {
                    let fact = sel.fact();
                    let amt = match fact.value() {
                        FilingValueView::Money { .. } | FilingValueView::ReportedMoney { .. } => {
                            fact.value().exact_money().ok().map(|(m, _)| m)
                        }
                        FilingValueView::Nil { reason }
                            if fact.raw_token().trim().is_empty()
                                && rspec
                                    .blank_zero_rules
                                    .iter()
                                    .any(|rule| rule.line == line && &rule.nil_reason == reason) =>
                        {
                            Some(Money::new(Ccy::Usd, 0))
                        }
                        _ => None,
                    };
                    if line == Page700Line::FiledTotal {
                        recorded_filed_total = amt;
                    }
                    let loc_desc = describe_locator(&fact.key().cell.locator);
                    check_expected_line(printed, &entry.concept.to_clark(), amt, &loc_desc, &req.extra, &mut diffs)?;
                    lines.push(DraftLine {
                        line: printed.to_owned(),
                        caption: entry.caption.clone(),
                        concept: entry.concept.to_clark(),
                        sign: entry.sign.clone(),
                        scale: entry.scale,
                        unit: entry.unit_output.clone(),
                        amount: amt,
                        quantity_scalar: None,
                        source_fact_id: Some(format!("{}", fact.id())),
                        raw_token: Some(fact.raw_token().to_owned()),
                        locator_desc: loc_desc,
                    });
                }
            }
            computed_total_cos = None;
            filed_total_cos = recorded_filed_total;
            cos_residual = None;
            edit_checks.push(EditCheck {
                id: format!("edc_p700_identity_{respondent_cid}_{}", spec.form_year),
                rule_source: "Order 783 App. B: line 9 == lines 1+2+3+4+7c+8".into(),
                lines: missing.iter().map(|m| m.line.printed_line().to_owned()).collect(),
                outcome: EditCheckOutcome::SkippedMissingInput,
                detail: format!("incomplete: {} gap(s); line 9 not recomputed or plugged", gaps.len()),
            });
        }
        Err(other) => return Err(StampError::Cos(other)),
    }

    // 8. Supplemental lines (10 revenue, 11 barrels, 12 barrel-miles) + cross-schedule checks.
    if let Some(rev) = req.extra.line10_revenue {
        if rev.ccy() != Ccy::Usd {
            return Err(StampError::Cos(CosError::CurrencyMismatch));
        }
        let Some(e10) = req.concept_map.entry_for_line("10") else {
            return Err(StampError::TaxonomyUnmapped("concept map omits Page 700 line 10 for supplied revenue"));
        };
        let c10 = e10.concept.to_clark();
        check_expected_line("10", &c10, Some(rev), "page=700,line=10", &req.extra, &mut diffs)?;
        lines.push(DraftLine {
            line: "10".into(),
            caption: e10.caption.clone(),
            concept: c10,
            sign: e10.sign.clone(),
            scale: e10.scale,
            unit: e10.unit_output.clone(),
            amount: Some(rev),
            quantity_scalar: None,
            source_fact_id: None,
            raw_token: Some({
                let sign = if rev.minor() < 0 { "-" } else { "" };
                let abs = rev.minor().unsigned_abs();
                format!("{sign}{}.{:02}", abs / 100, abs % 100)
            }),
            locator_desc: "page=700,line=10".into(),
        });
    } else if let Some(e10) = req.concept_map.entry_for_line("10") {
        check_expected_line("10", &e10.concept.to_clark(), None, "page=700,line=10", &req.extra, &mut diffs)?;
    }
    if let Some(bbl) = req.extra.line11_barrels {
        let Some(e11) = req.concept_map.entry_for_line("11") else {
            return Err(StampError::TaxonomyUnmapped("concept map omits Page 700 line 11 for supplied barrels"));
        };
        let c11 = e11.concept.to_clark();
        check_expected_concept("11", &c11, "page=700,line=11", &req.extra, &mut diffs);
        lines.push(DraftLine {
            line: "11".into(),
            caption: e11.caption.clone(),
            concept: c11,
            sign: e11.sign.clone(),
            scale: e11.scale,
            unit: e11.unit_output.clone(),
            amount: None,
            quantity_scalar: Some(bbl),
            source_fact_id: None,
            raw_token: Some(bbl.to_string()),
            locator_desc: "page=700,line=11".into(),
        });
    } else if let Some(e11) = req.concept_map.entry_for_line("11") {
        check_expected_concept("11", &e11.concept.to_clark(), "page=700,line=11", &req.extra, &mut diffs);
    }
    if let Some(bm) = req.extra.line12_barrel_miles {
        let Some(e12) = req.concept_map.entry_for_line("12") else {
            return Err(StampError::TaxonomyUnmapped("concept map omits Page 700 line 12 for supplied barrel-miles"));
        };
        let c12 = e12.concept.to_clark();
        check_expected_concept("12", &c12, "page=700,line=12", &req.extra, &mut diffs);
        lines.push(DraftLine {
            line: "12".into(),
            caption: e12.caption.clone(),
            concept: c12,
            sign: e12.sign.clone(),
            scale: e12.scale,
            unit: e12.unit_output.clone(),
            amount: None,
            quantity_scalar: Some(bm),
            source_fact_id: None,
            raw_token: Some(bm.to_string()),
            locator_desc: "page=700,line=12".into(),
        });
    } else if let Some(e12) = req.concept_map.entry_for_line("12") {
        check_expected_concept("12", &e12.concept.to_clark(), "page=700,line=12", &req.extra, &mut diffs);
    }

    // Order 767 cross-schedule checks (non-negative barrels & barrel-miles vs pages 600-601).
    if let (Some(l11), Some(p600)) = (req.extra.line11_barrels, req.extra.pages_600_barrels) {
        let eq = l11 >= 0 && p600 >= 0 && l11 == p600;
        edit_checks.push(EditCheck {
            id: format!("edc_order767_barrels_{respondent_cid}_{}", spec.form_year),
            rule_source: "Order 767: Page 700 line 11 vs pages 600-601 barrels".into(),
            lines: vec!["11".into()],
            outcome: if eq { EditCheckOutcome::Pass } else { EditCheckOutcome::Fail },
            detail: format!("p700_barrels={l11} p600_barrels={p600}"),
        });
        if !eq {
            diffs.push(DraftDiff {
                line: "11".into(),
                field: "order_767_barrels".into(),
                expected: p600.to_string(),
                observed: l11.to_string(),
                locator: "page=600,barrels".into(),
            });
        }
    }
    if let (Some(l12), Some(p601)) = (req.extra.line12_barrel_miles, req.extra.pages_601_barrel_miles) {
        let eq = l12 >= 0 && p601 >= 0 && l12 == p601;
        edit_checks.push(EditCheck {
            id: format!("edc_order767_barrel_miles_{respondent_cid}_{}", spec.form_year),
            rule_source: "Order 767: Page 700 line 12 vs pages 600-601 barrel-miles".into(),
            lines: vec!["12".into()],
            outcome: if eq { EditCheckOutcome::Pass } else { EditCheckOutcome::Fail },
            detail: format!("p700_barrel_miles={l12} p601_barrel_miles={p601}"),
        });
        if !eq {
            diffs.push(DraftDiff {
                line: "12".into(),
                field: "order_767_barrel_miles".into(),
                expected: p601.to_string(),
                observed: l12.to_string(),
                locator: "page=601,barrel_miles".into(),
            });
        }
    }
    // KA-RB-03 CER annual ±1% throughput screen check (`|l11 - cer| * 100 <= cer`).
    if let (Some(l11), Some(cer)) = (req.extra.line11_barrels, req.extra.cer_annual_barrels) {
        let ok = cer > 0
            && l11 >= 0
            && l11
                .checked_sub(cer)
                .and_then(|d| d.unsigned_abs().checked_mul(100))
                .is_some_and(|lhs| lhs <= cer.unsigned_abs());
        edit_checks.push(EditCheck {
            id: format!("edc_cer_line11_1pct_{respondent_cid}_{}", spec.form_year),
            rule_source: "KA-RB-03: Page 700 line 11 vs CER annual throughput (+/-1%)".into(),
            lines: vec!["11".into()],
            outcome: if ok { EditCheckOutcome::Pass } else { EditCheckOutcome::Fail },
            detail: format!("p700_barrels={l11} cer_barrels={cer}"),
        });
        if !ok {
            diffs.push(DraftDiff {
                line: "11".into(),
                field: "cer_line11_1pct".into(),
                expected: cer.to_string(),
                observed: l11.to_string(),
                locator: "cer=annual_barrels".into(),
            });
        }
    }

    // Revenue / COS exact ratio (when both positive/available in matching currency).
    let revenue_cos_ratio = match (req.extra.line10_revenue, filed_total_cos) {
        (Some(rev), Some(cos_m)) if rev.ccy() == cos_m.ccy() && cos_m.minor() > 0 => {
            u128::try_from(cos_m.minor()).ok().and_then(|d| Rational::new(rev.minor(), d).ok())
        }
        _ => None,
    };

    // Validate separate ceiling comparison (USD only; recompute `within_ceiling` against spoofing).
    let evaluated_ceiling = match req.extra.ceiling {
        None => None,
        Some(cl) => {
            if cl.proposed_rate_minor.ccy() != Ccy::Usd || cl.ceiling_rate_minor.ccy() != Ccy::Usd {
                return Err(StampError::Cos(CosError::CurrencyMismatch));
            }
            Some(CeilingComparison {
                proposed_rate_minor: cl.proposed_rate_minor,
                ceiling_rate_minor: cl.ceiling_rate_minor,
                within_ceiling: cl.proposed_rate_minor.minor() <= cl.ceiling_rate_minor.minor(),
            })
        }
    };

    // Separate USD PCT screen (never merged into ceiling comparison; refuses 182 on non-USD).
    let pct_screen = match req.extra.pct {
        None => None,
        Some(pi) => Some(evaluate_usd_pct_screen(pi)?),
    };
    if let Some(ps) = pct_screen {
        let missing_prior = ps.cos_change_pp.is_none();
        edit_checks.push(EditCheck {
            id: format!("edc_pct_screen_{respondent_cid}_{}", spec.form_year),
            rule_source: "18 CFR 343.2(c)(1) screen-only Percentage Comparison Test (10 pp)".into(),
            lines: vec!["9".into()],
            outcome: if missing_prior {
                EditCheckOutcome::SkippedMissingInput
            } else {
                EditCheckOutcome::Pass
            },
            detail: format!("outcome={}", ps.outcome.as_str()),
        });
    }

    // 9. INV-FILE-08: lint EVERY rendered text field individually (preventing cross-cell
    //    coalescing false positives) plus notes & ValidatedQuote citations through WordingLint.
    const SCHEDULE_TITLE: &str = "Form 6 Page 700 (Annual Cost of Service Based Analysis Schedule)";
    let mut authored_checked = 0usize;
    let map_wording_err = |first: &fpline_registry::wording::WordingFinding| {
        let detail = format!(
            "wording rule `{}` matched `{}` in filing_draft context",
            first.rule_id, first.matched_pattern
        );
        let guidance = first.replacement.clone();
        if first.refusal_code == 618 {
            StampError::BannedWording { detail, guidance }
        } else {
            StampError::FlagAssertion { detail, guidance }
        }
    };
    let mut lint_field = |text: &str| -> Result<(), StampError> {
        let v = req.wording_lint.check_text(RenderContext::FilingDraft, text);
        authored_checked += v.authored_segments_checked;
        if !v.passed {
            return Err(map_wording_err(&v.findings[0]));
        }
        Ok(())
    };
    lint_field(DRAFT_WATERMARK)?;
    lint_field(SCHEDULE_TITLE)?;
    lint_field(&spec.rule_citation)?;
    for ln in &lines {
        lint_field(&ln.caption)?;
        if let Some(ref rt) = ln.raw_token {
            lint_field(rt)?;
        }
        lint_field(&ln.locator_desc)?;
    }
    for g in &gaps {
        lint_field(&g.reason)?;
        lint_field(&g.evidence_needed)?;
    }
    for d in &diffs {
        lint_field(&d.expected)?;
        lint_field(&d.observed)?;
        lint_field(&d.locator)?;
    }
    for e in &edit_checks {
        lint_field(&e.rule_source)?;
        lint_field(&e.detail)?;
    }
    let mut rendered_notes = Vec::with_capacity(req.extra.notes.len());
    for seg in &req.extra.notes {
        match seg {
            TextSegment::Authored(s) => rendered_notes.push(s.clone()),
            TextSegment::ValidatedQuote(q) => {
                // Lint quote citation string as authored prose (W16-ST-02: exempts quote.text, never free-form suffix!).
                lint_field(q.citation())?;
                rendered_notes.push(format!("\"{}\" [{}]", q.text(), q.citation()));
            }
        }
    }
    let notes_verdict = req
        .wording_lint
        .check_segments(RenderContext::FilingDraft, &req.extra.notes);
    authored_checked += notes_verdict.authored_segments_checked;
    if !notes_verdict.passed {
        return Err(map_wording_err(&notes_verdict.findings[0]));
    }
    edit_checks.push(EditCheck {
        id: format!("edc_wording_lint_{respondent_cid}_{}", spec.form_year),
        rule_source: "IW-12 / GATE-FILE-05: registries/wording.toml (filing_draft)".into(),
        lines: vec!["all".into()],
        outcome: EditCheckOutcome::Pass,
        detail: format!(
            "authored_checked={authored_checked} validated_quotes_exempted={}",
            notes_verdict.validated_quotes_exempted
        ),
    });

    let pages = vec![DraftPage {
        page_number: 1,
        schedule: SCHEDULE_TITLE.into(),
        watermark: DRAFT_WATERMARK.to_owned(),
        lines,
        rendered_notes,
    }];
    let flags = DraftFlags::new();
    // Always re-evaluate §28.10 guard from the cited records so struct-literal spoofing cannot forge Assured.
    let evaluated_assurance = AssuranceGuard::evaluate(
        req.assurance.ka_file_01.clone(),
        req.assurance.row_oracle.clone(),
        req.assurance.gate_trf_01.clone(),
    );
    let p_start = req.rules.period().start().unix_seconds();
    let p_end = req.rules.period().end().unix_seconds();
    let cmap_hex = req.concept_map.sha256_hex();
    let body = encode_draft_body(
        &spec.form,
        spec.form_year,
        &respondent_cid,
        p_start,
        p_end,
        &spec.id,
        &spec.rule_citation,
        &spec.edition_date,
        req.concept_map.id(),
        req.concept_map.taxonomy_version(),
        &cmap_hex,
        DRAFT_WATERMARK,
        &pages,
        &gaps,
        &diffs,
        &edit_checks,
        computed_total_cos,
        filed_total_cos,
        cos_residual,
        revenue_cos_ratio,
        pct_screen,
        evaluated_ceiling,
        &evaluated_assurance,
        &flags,
    );
    let draft_digest = hash(&body);
    let id = format!("drf_{}", &draft_digest.to_hex()[..16]);

    Ok(Draft {
        id,
        form: spec.form.clone(),
        form_year: spec.form_year,
        respondent_cid,
        period_start_unix: p_start,
        period_end_unix: p_end,
        filing_spec_id: spec.id.clone(),
        rule_citation: spec.rule_citation.clone(),
        edition_date: spec.edition_date.clone(),
        concept_map_id: req.concept_map.id().to_owned(),
        concept_map_version: req.concept_map.taxonomy_version().to_owned(),
        concept_map_sha256_hex: cmap_hex,
        watermark: DRAFT_WATERMARK.to_owned(),
        pages,
        gaps,
        diffs,
        edit_checks,
        computed_total_cos,
        filed_total_cos,
        cos_residual,
        revenue_cos_ratio,
        pct_screen,
        ceiling_comparison: evaluated_ceiling,
        assurance: evaluated_assurance,
        flags,
        draft_digest,
        form2: None,
    })
}

fn check_expected_concept(
    line: &str,
    concept_clark: &str,
    locator: &str,
    extra: &CrossScheduleInputs,
    diffs: &mut Vec<DraftDiff>,
) {
    if let Some(exp_concept) = extra.expected_concepts.get(line)
        && exp_concept != concept_clark
    {
        diffs.push(DraftDiff {
            line: line.to_owned(),
            field: "concept".into(),
            expected: exp_concept.clone(),
            observed: concept_clark.to_owned(),
            locator: locator.to_owned(),
        });
    }
}

fn check_expected_line(
    line: &str,
    concept_clark: &str,
    amount: Option<Money>,
    locator: &str,
    extra: &CrossScheduleInputs,
    diffs: &mut Vec<DraftDiff>,
) -> Result<(), StampError> {
    check_expected_concept(line, concept_clark, locator, extra, diffs);
    if let Some(exp_amt) = extra.expected_amounts.get(line) {
        if exp_amt.ccy() != Ccy::Usd {
            return Err(StampError::Cos(CosError::CurrencyMismatch));
        }
        match amount {
            Some(obs_amt) if obs_amt.ccy() != Ccy::Usd => {
                return Err(StampError::Cos(CosError::CurrencyMismatch));
            }
            Some(obs_amt) if *exp_amt != obs_amt => {
                diffs.push(DraftDiff {
                    line: line.to_owned(),
                    field: "amount".into(),
                    expected: format!("{} USD", exp_amt.minor()),
                    observed: format!("{} USD", obs_amt.minor()),
                    locator: locator.to_owned(),
                });
            }
            None => {
                diffs.push(DraftDiff {
                    line: line.to_owned(),
                    field: "amount".into(),
                    expected: format!("{} USD", exp_amt.minor()),
                    observed: "missing".into(),
                    locator: locator.to_owned(),
                });
            }
            _ => {}
        }
    }
    Ok(())
}

fn describe_locator(loc: &FilingLocator) -> String {
    match loc {
        FilingLocator::PageLine { page, line, column } => {
            format!("page={page},line={line},col={}", column.as_deref().unwrap_or(""))
        }
        FilingLocator::Xbrl { element, context, dimensions } => {
            if dimensions.is_empty() {
                format!("xbrl={{{}}}{}@{}", element.namespace, element.local_name, context)
            } else {
                let dims: Vec<String> = dimensions
                    .iter()
                    .map(|(k, v)| format!("{{{}}}{}={v:?}", k.namespace, k.local_name))
                    .collect();
                format!("xbrl={{{}}}{}@{}[{}]", element.namespace, element.local_name, context, dims.join(","))
            }
        }
        FilingLocator::XbrlText { element, context, dimensions, language } => {
            let dims: Vec<String> = dimensions
                .iter()
                .map(|(k, v)| format!("{{{}}}{}={v:?}", k.namespace, k.local_name))
                .collect();
            format!(
                "xbrl_text={{{}}}{}@{}[lang={},dims=[{}]]",
                element.namespace,
                element.local_name,
                context,
                language,
                dims.join(",")
            )
        }
    }
}

fn push_lp(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(&(s.len() as u64).to_le_bytes());
    out.extend_from_slice(s.as_bytes());
}

fn push_opt_lp(out: &mut Vec<u8>, s: Option<&str>) {
    match s {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            push_lp(out, v);
        }
    }
}

fn push_opt_money(out: &mut Vec<u8>, m: Option<Money>) {
    match m {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            push_lp(out, match v.ccy() { Ccy::Usd => "USD", Ccy::Cad => "CAD" });
            out.extend_from_slice(&v.minor().to_le_bytes());
        }
    }
}

fn push_opt_rat(out: &mut Vec<u8>, r: Option<Rational>) {
    match r {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            out.extend_from_slice(&v.numerator().to_le_bytes());
            out.extend_from_slice(&v.denominator().to_le_bytes());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn encode_draft_body(
    form: &str,
    form_year: i32,
    respondent_cid: &str,
    p_start: i64,
    p_end: i64,
    fsp_id: &str,
    rule_citation: &str,
    edition_date: &str,
    cmap_id: &str,
    cmap_ver: &str,
    cmap_hex: &str,
    watermark: &str,
    pages: &[DraftPage],
    gaps: &[DraftGap],
    diffs: &[DraftDiff],
    edit_checks: &[EditCheck],
    computed_total_cos: Option<Money>,
    filed_total_cos: Option<Money>,
    cos_residual: Option<Money>,
    revenue_cos_ratio: Option<Rational>,
    pct_screen: Option<PctScreen>,
    ceiling: Option<CeilingComparison>,
    assurance: &AssuranceGuard,
    flags: &DraftFlags,
) -> Vec<u8> {
    let mut out = Vec::with_capacity(2048);
    out.extend_from_slice(b"fpline.stamp.draft.v1\0");
    push_lp(&mut out, form);
    out.extend_from_slice(&form_year.to_le_bytes());
    push_lp(&mut out, respondent_cid);
    out.extend_from_slice(&p_start.to_le_bytes());
    out.extend_from_slice(&p_end.to_le_bytes());
    push_lp(&mut out, fsp_id);
    push_lp(&mut out, rule_citation);
    push_lp(&mut out, edition_date);
    push_lp(&mut out, cmap_id);
    push_lp(&mut out, cmap_ver);
    push_lp(&mut out, cmap_hex);
    push_lp(&mut out, watermark);
    out.extend_from_slice(&(pages.len() as u64).to_le_bytes());
    for p in pages {
        out.extend_from_slice(&p.page_number.to_le_bytes());
        push_lp(&mut out, &p.schedule);
        push_lp(&mut out, &p.watermark);
        out.extend_from_slice(&(p.lines.len() as u64).to_le_bytes());
        for ln in &p.lines {
            push_lp(&mut out, &ln.line);
            push_lp(&mut out, &ln.caption);
            push_lp(&mut out, &ln.concept);
            push_lp(&mut out, &ln.sign);
            out.push(ln.scale);
            push_lp(&mut out, &ln.unit);
            push_opt_money(&mut out, ln.amount);
            match ln.quantity_scalar {
                None => out.push(0),
                Some(q) => { out.push(1); out.extend_from_slice(&q.to_le_bytes()); }
            }
            push_opt_lp(&mut out, ln.source_fact_id.as_deref());
            push_opt_lp(&mut out, ln.raw_token.as_deref());
            push_lp(&mut out, &ln.locator_desc);
        }
        out.extend_from_slice(&(p.rendered_notes.len() as u64).to_le_bytes());
        for n in &p.rendered_notes {
            push_lp(&mut out, n);
        }
    }
    out.extend_from_slice(&(gaps.len() as u64).to_le_bytes());
    for g in gaps {
        push_lp(&mut out, &g.line);
        push_lp(&mut out, &g.concept);
        push_lp(&mut out, &g.reason);
        push_lp(&mut out, &g.evidence_needed);
    }
    out.extend_from_slice(&(diffs.len() as u64).to_le_bytes());
    for d in diffs {
        push_lp(&mut out, &d.line);
        push_lp(&mut out, &d.field);
        push_lp(&mut out, &d.expected);
        push_lp(&mut out, &d.observed);
        push_lp(&mut out, &d.locator);
    }
    out.extend_from_slice(&(edit_checks.len() as u64).to_le_bytes());
    for e in edit_checks {
        push_lp(&mut out, &e.id);
        push_lp(&mut out, &e.rule_source);
        push_lp(&mut out, e.outcome.as_str());
        push_lp(&mut out, &e.detail);
        out.extend_from_slice(&(e.lines.len() as u64).to_le_bytes());
        for l in &e.lines {
            push_lp(&mut out, l);
        }
    }
    push_opt_money(&mut out, computed_total_cos);
    push_opt_money(&mut out, filed_total_cos);
    push_opt_money(&mut out, cos_residual);
    push_opt_rat(&mut out, revenue_cos_ratio);
    match pct_screen {
        None => out.push(0),
        Some(ps) => {
            out.push(1);
            push_opt_rat(&mut out, Some(ps.proposed_increase_pp));
            push_opt_rat(&mut out, ps.cos_change_pp);
            push_opt_rat(&mut out, ps.spread_over_cos_pp);
            push_opt_rat(&mut out, Some(ps.threshold_pp));
            push_lp(&mut out, ps.outcome.as_str());
        }
    }
    match ceiling {
        None => out.push(0),
        Some(cl) => {
            out.push(1);
            push_opt_money(&mut out, Some(cl.proposed_rate_minor));
            push_opt_money(&mut out, Some(cl.ceiling_rate_minor));
            out.push(u8::from(cl.within_ceiling));
        }
    }
    push_lp(&mut out, assurance.disposition.as_str());
    for c in [&assurance.ka_file_01, &assurance.row_oracle, &assurance.gate_trf_01] {
        push_lp(&mut out, &c.gate_id);
        push_opt_lp(&mut out, c.record_id.as_deref());
        push_lp(&mut out, c.state.as_str());
    }
    let mut fh = Hasher::new();
    for (name, hf) in flags.entries() {
        fh.update(&(name.len() as u64).to_le_bytes());
        fh.update(name.as_bytes());
        fh.update(&[u8::from(hf.value())]);
    }
    out.extend_from_slice(fh.finalize().as_bytes());
    out
}
