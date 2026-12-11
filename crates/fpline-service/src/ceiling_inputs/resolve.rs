//! Resolve distinct movement price roles from actual retained legal histories.
use super::*;
use fpline_claim::{
    Existence, GuardedOutput, Issuer, LegalKind, LegalStatus, Restriction, RightsManifest,
    guard, project_filing_calculation,
};
use fpline_core::{hash::hash, ids::ReceiptId, rate_basis::{
    RateBasisAuthority, RateBasisAuthorityStatus, RateBasisEvidence, RateBasisKnowledgeCut,
    RateBasisSourceDigest,
}};
use fpline_ledger::{Anchor, LedgerStore};
use fpline_object::CasStore;
use fpline_regscreen::pct::PctRole;
use fpline_tariff::{
    CeilingRules, MovementCeilingSeed, MovementCeilingSpec, NoticeMultiplier, SelectedIndexNotice,
    SelectedMovementBasis, SelectedTariffPrice, SourceIdentity, movement::assess_movement_at,
};
use fpline_time::{AvailabilityTime, TimeInterval};
use fpline_units::RuntimeId;
use crate::filing_store::operationally_available;
use crate::harvest_store::{
    guard_source_inputs, material_binding_reference, project_source_inputs, source_input_checked_at,
};
use crate::legal_store::{
    guard_legal_consumer_scope, legal_consumer_restrictions, read_legal_selection,
};
use crate::notice_inputs::{guard_notice_input, resolve_notice_from_stores};

const MAX_REFS: usize = 32_768;

fn join(left: &SourceRestrictions, right: &SourceRestrictions) -> Result<SourceRestrictions, CeilingInputError> {
    Ok(SourceRestrictions { label: left.label.join(&right.label)?, rights: left.rights.join(&right.rights)? })
}
fn permitted(scope: &FilingDecisionScope, restrictions: &SourceRestrictions, context: &ViewContext<'_>) -> bool {
    matches!(project_filing_calculation(&scope.world, &[], &[restrictions], &Label::public(), context,
        || Ok::<(), RecordError>(())), Ok(Projected::Visible(Ok(()))))
}
fn withheld<T, E>(result: &Result<Projected<T>, E>) -> bool {
    matches!(result, Ok(Projected::NotFound | Projected::Redacted { .. }))
}

/// Complete every family of metadata guards before any source, archive, notice
/// or material audit body opens. A revoked notice cannot turn damaged tariff
/// bytes into an observable integrity diagnostic, or vice versa.
pub(crate) fn preflight(
    ledger: &LedgerStore, input: &CeilingInput, scope: &FilingDecisionScope,
    legal_scope: &FilingDecisionScope, anchor: &Anchor, context: &ViewContext<'_>,
) -> Result<Projected<SourceRestrictions>, CeilingInputError> {
    if input.mapping.world != scope.world || context.usage.form != DisclosureForm::TypedValue
        || !matches!(context.usage.venue, DisclosureVenue::Internal(_))
        || matches!(context.viewer.recipient(), Recipient::Public)
    { return Ok(Projected::NotFound); }
    let Ok(label) = input.sender_taint.join(&Label::new([Restriction::Internal])?) else {
        return Ok(Projected::NotFound);
    };
    let initial = SourceRestrictions { label, rights: RightsManifest::new([])? };
    let Ok(mut declared) = join(&initial, &input.spec.admission.restrictions)
        .and_then(|value| join(&value, &input.mapping.restrictions))
        else { return Ok(Projected::NotFound); };
    let covered = |source: &SourceSha256| declared.rights.sources().iter()
        .any(|right| right.source.as_bytes() == source.as_bytes());
    if !permitted(scope, &declared, context)
        || input.prices().iter().any(|(_, rate)| rate.sources.values().any(|selector| !covered(&selector.source)))
        || input.basis_specs().iter().flat_map(|basis| basis.instruments.values())
            .flat_map(BTreeMap::values).any(|selector| !covered(&selector.source))
    { return Ok(Projected::NotFound); }
    let at = anchor.record_time.observed_at();
    let legal = legal_consumer_restrictions(ledger, legal_scope, context, anchor, at);
    let notice = input.spec.notice.as_ref()
        .map(|notice| guard_notice_input(ledger, notice, scope, anchor, context));
    if withheld(&legal) || notice.as_ref().is_some_and(withheld) { return Ok(Projected::NotFound); }
    let Projected::Visible(legal) = legal? else { return Ok(Projected::NotFound); };
    if let Some(notice) = notice {
        let Projected::Visible(notice) = notice? else { return Ok(Projected::NotFound); };
        let Ok(joined) = join(&declared, &notice) else { return Ok(Projected::NotFound); };
        declared = joined;
    }
    let Ok(declared) = join(&declared, &legal) else { return Ok(Projected::NotFound); };
    let Ok(source_rights) = input.mapping.restrictions.rights.join(&legal.rights)
        else { return Ok(Projected::NotFound); };
    let mut usage = context.usage.clone();
    usage.sources.retain(|source, _| source_rights.sources().contains(source));
    if source_rights.sources().iter().any(|source| usage.sources.get(source)
        .is_none_or(|used| !used.fields.iter().any(|field| field.as_str() == CEILING_SOURCE_FIELD)))
    { return Ok(Projected::NotFound); }
    for form in [DisclosureForm::TypedValue, DisclosureForm::FreeText] {
        usage.form = form;
        let source_context = ViewContext { usage: &usage, ..*context };
        if !matches!(guard(Some(GuardedOutput {
            world: &scope.world, label: &declared.label, rights: &source_rights,
            existence: &Existence::ContentOnly, digest: hash(b"fpline.ceiling-source-preflight/1"),
        }), &source_context, || ()), Ok(Projected::Visible(()))) {
            return Ok(Projected::NotFound);
        }
        let mapping = guard_source_inputs(ledger, &[&input.mapping], &source_context);
        let legal = guard_legal_consumer_scope(ledger, legal_scope, &source_context, anchor, at);
        if withheld(&mapping) || withheld(&legal) { return Ok(Projected::NotFound); }
        mapping?;
        legal?;
    }
    Ok(Projected::Visible(declared))
}

fn reference_at_cut(
    ledger: &LedgerStore, reference: ContextRef, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> bool {
    reference.seq <= anchor.contexts.get(&reference.context).map_or(0, |head| head.seq)
        && operationally_available(ledger, reference, at, ready)
}
fn source_at_cut(
    ledger: &LedgerStore, source: &RetainedSourceInput, anchor: &Anchor, at: Instant,
    ready: &mut BTreeMap<ContextRef, bool>,
) -> Result<bool, CeilingInputError> {
    if !reference_at_cut(ledger, source.committed, anchor, at, ready) { return Ok(false); }
    if let Some(audit) = &source.material {
        if !reference_at_cut(ledger, material_binding_reference(audit)?, anchor, at, ready)
            || source_input_checked_at(source)?.is_some_and(|checked_at| checked_at > at)
        { return Ok(false); }
    }
    Ok(true)
}
fn interval(movement: &RateBasisMovement) -> Result<TimeInterval, CeilingInputError> {
    TimeInterval::new(Instant::from_unix_seconds(movement.effective.start_unix_seconds()),
        Instant::from_unix_seconds(movement.effective.end_unix_seconds()))
        .map_err(|_| CeilingInputError::Invalid("ceiling movement interval"))
}

fn basis_handoff(
    scope: &FilingDecisionScope, basis: &CeilingBasisSpec,
    legal: &BTreeMap<ScopeId, StoredLegalSelection>, clauses: &[RevCosClause], legal_cut: &QueryCut,
) -> Result<RateBasisHandoff, CeilingInputError> {
    let mut evidence = Vec::new();
    for clause in clauses.iter().filter(|clause| clause.row == basis.id) {
        let selected = legal.get(&clause.instrument).ok_or(RateBasisError::RateBasisJoinMissing)?;
        let fact = selected.selection.segments().iter().map(|segment| segment.view())
            .find(|fact| fact.id() == clause.fact).ok_or(RateBasisError::RateBasisJoinMissing)?;
        let selector = basis.instruments.get(&clause.instrument).and_then(|versions| versions.get(&clause.fact))
            .ok_or(CeilingInputError::Invalid("ceiling clause is outside its captured interpretation"))?;
        let material = selected.material.get(&clause.fact).ok_or(RateBasisError::RateBasisJoinMissing)?;
        if !matches!(fact.kind(), LegalKind::TariffRecord | LegalKind::RateComponent
            | LegalKind::ContractTerm | LegalKind::Settlement | LegalKind::Order)
        { return Err(CeilingInputError::Invalid("ceiling basis legal source kind")); }
        let issuer_matches = match fact.issuer() {
            Issuer::Transporter(cid) => cid.as_str() == basis.movement.carrier,
            Issuer::ContractParties(parties) => parties.iter().any(|cid| cid.as_str() == basis.movement.carrier),
            Issuer::Ferc => true,
            _ => false,
        };
        if !issuer_matches { return Err(CeilingInputError::Invalid("ceiling basis issuer does not match the movement")); }
        let status = if fact.status().operative() { RateBasisAuthorityStatus::Operative }
            else if fact.status() == LegalStatus::Filed { RateBasisAuthorityStatus::Filed }
            else { return Err(RecordError::LegalStatusInsufficient.into()); };
        let witness = fact.status_witness()?;
        if witness.cut != *legal_cut || witness.receipt != material.committed.digest
            || material.committed.context != ContextId::CellReg || material.committed.seq > legal_cut.sequence()
        { return Err(CeilingInputError::Invalid("ceiling basis requires its actual native legal admission witness")); }
        let receipt = ReceiptId::parse(&format!("rcpt_{}", witness.receipt.to_hex()))
            .map_err(|_| CeilingInputError::Invalid("ceiling native legal receipt identity"))?;
        evidence.push(RateBasisEvidence {
            original_tag: selector.original_tag.clone(), source_vintage: fact.instrument().version.to_string(),
            receipt, receipt_digest: witness.receipt,
            source_digest: RateBasisSourceDigest::Sha256(*clause.source_sha256.as_bytes()),
            locator: Some(fact.instrument().locator.clone()),
            authority: Some(RateBasisAuthority {
                fact: RuntimeId::parse(&fact.id().to_string())
                    .map_err(|_| CeilingInputError::Invalid("ceiling immutable legal fact identity"))?,
                clause: clause.clause.clone(), status,
            }),
        });
    }
    Ok(RateBasisHandoff::new(scope.world.clone(), basis.movement.clone(), RateBasisKnowledgeCut {
        anchor: legal_cut.anchor().clone(), sequence: legal_cut.sequence(), at_unix_seconds: legal_cut.at().unix_seconds(),
    }, basis.disposition.clone(), evidence)?)
}

fn price(
    input: &CeilingPriceSpec, legal: &BTreeMap<CeilingPriceRole, StoredLegalSelection>, role: CeilingPriceRole,
) -> Result<SelectedTariffPrice, CeilingInputError> {
    let stored = legal.get(&role).ok_or(CeilingInputError::Invalid("ceiling price role has no retained selection"))?;
    Ok(SelectedTariffPrice { movement: input.movement.clone(), selection: stored.selection.clone(),
        schedule: input.schedule.clone(), component: input.component.clone(), denominator: input.denominator.clone() })
}
fn basis(
    input: &CeilingBasisSpec, bases: &BTreeMap<ScopeId, StoredCeilingBasis>,
) -> Result<SelectedMovementBasis, CeilingInputError> {
    let stored = bases.get(&input.id).ok_or(RateBasisError::RateBasisJoinMissing)?;
    Ok(SelectedMovementBasis { handoff: stored.handoff.clone(),
        sources: stored.legal.values().map(|value| value.selection.clone()).collect() })
}
fn token(role: CeilingPriceRole, value: crate::pct_inputs::PctRateToken) -> CeilingRateToken {
    CeilingRateToken { role, fact: value.fact, source_sha256: value.source_sha256,
        cas_root: value.cas_root, content_digest: value.content_digest, source_committed: value.source_committed,
        record: value.record, record_locator: value.record_locator, field_locator: value.field_locator,
        record_content_sha256: value.record_content_sha256,
        token_start: value.token_start, token_end: value.token_end, token: value.token, unit: value.unit }
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn resolve_ceiling(
    ledger: &LedgerStore, cas: &CasStore, input: &CeilingInput, scope: &FilingDecisionScope,
    anchor: &Anchor, registry: &Registry, context: &ViewContext<'_>,
) -> Result<Projected<ResolvedCeiling>, CeilingInputError> {
    let legal_scope = FilingDecisionScope { context: ScopeId::parse(ContextId::CellReg.as_str())?, ..scope.clone() };
    let Projected::Visible(mut restrictions) = preflight(ledger, input, scope, &legal_scope, anchor, context)?
        else { return Ok(Projected::NotFound); };
    input.validate()?;
    if &input.spec.scope != scope { return Err(CeilingInputError::Invalid("ceiling original decision scope")); }
    let at = anchor.record_time.observed_at();
    let sequence = anchor.contexts.get(&ContextId::CellFil).map_or(0, |head| head.seq);
    if input.spec.admission.available_to_decider == AvailabilityTime::Unknown {
        return Err(FilingQueryError::VintageUnspecified.into());
    }
    if at > context.viewer.at() || input.spec.cut.at() > at || input.spec.cut.sequence() > sequence
        || input.spec.admission.sequence > input.spec.cut.sequence()
        || !input.spec.admission.available_to_decider.available_by(input.spec.cut.at())
        || input.spec.evaluated_at > at
    { return Err(MovementError::AvailabilityLookahead.into()); }
    let anchor_id = RuntimeId::parse(&anchor.anchor_id)
        .map_err(|_| CeilingInputError::Invalid("ceiling retained anchor identity"))?;
    let cut = QueryCut::new(anchor_id.clone(), sequence, at)?;
    let legal_cut = QueryCut::new(anchor_id.clone(),
        anchor.contexts.get(&ContextId::CellReg).map_or(0, |head| head.seq), at)?;
    let source_cut = QueryCut::new(anchor_id,
        anchor.contexts.get(&ContextId::CellSrc).map_or(0, |head| head.seq), at)?;
    if legal_cut.sequence() == 0 || input.basis_specs().iter().any(|basis| basis.instruments.is_empty()) {
        return Err(RateBasisError::RateBasisJoinMissing.into());
    }
    let mut ready = BTreeMap::new();
    if !source_at_cut(ledger, &input.mapping, anchor, input.spec.cut.at(), &mut ready)? {
        return Err(MovementError::AvailabilityLookahead.into());
    }
    let Projected::Visible(mut verified) = project_source_inputs(ledger, cas, &[&input.mapping], context)?
        else { return Ok(Projected::NotFound); };
    let mapping = verified.pop().ok_or(CeilingInputError::Invalid("ceiling mapping capture is unavailable"))?;
    if mapping.metadata.retrieved_at > input.spec.cut.at()
        || mapping.refs.iter().any(|reference|
            !reference_at_cut(ledger, *reference, anchor, input.spec.cut.at(), &mut ready))
    { return Err(MovementError::AvailabilityLookahead.into()); }
    // The mapping belongs to the original interpretation decision. Legal and
    // notice sources below are selected at the independently served cut; never
    // reuse a memoized eligibility result across these different times.
    ready.clear();
    restrictions = join(&restrictions, &mapping.restrictions)?;
    let mut refs: BTreeSet<_> = mapping.refs.into_iter().collect();
    let mut selected_bases = BTreeMap::new();
    for basis in input.basis_specs() {
        let mut selected = BTreeMap::new();
        for instrument in basis.instruments.keys() {
            match read_legal_selection(ledger, cas, &legal_scope, instrument,
                interval(&basis.movement)?, registry, context, anchor, at)? {
                Projected::Visible(Ok(stored)) => {
                    if stored.selection.cut() != &legal_cut {
                        return Err(CeilingInputError::Invalid("ceiling basis legal authority cut"));
                    }
                    restrictions = join(&restrictions, &stored.restrictions)?;
                    refs.extend(stored.evidence_refs.iter().copied());
                    selected.insert(instrument.clone(), stored);
                },
                Projected::Visible(Err(error)) => return Err(error.into()),
                Projected::NotFound => return Err(RateBasisError::RateBasisJoinMissing.into()),
                _ => return Ok(Projected::NotFound),
            }
        }
        selected_bases.insert(basis.id.clone(), selected);
    }
    let mut legal = BTreeMap::new();
    for (role, declaration) in input.prices() {
        match read_legal_selection(ledger, cas, &legal_scope, &declaration.instrument,
            interval(&declaration.movement)?, registry, context, anchor, at)? {
            Projected::Visible(Ok(stored)) => {
                if stored.selection.cut() != &legal_cut {
                    return Err(CeilingInputError::Invalid("ceiling price legal authority cut"));
                }
                restrictions = join(&restrictions, &stored.restrictions)?;
                refs.extend(stored.evidence_refs.iter().copied());
                legal.insert(role, stored);
            },
            Projected::Visible(Err(error)) => return Err(error.into()),
            Projected::NotFound => return Err(RecordError::LegalStatusInsufficient.into()),
            _ => return Ok(Projected::NotFound),
        }
    }
    let notice = if let Some(declaration) = &input.spec.notice {
        match resolve_notice_from_stores(ledger, cas, declaration, scope, anchor, registry, context)? {
            Projected::Visible(resolved) => {
                if resolved.cut != cut || resolved.legal_cut != legal_cut || resolved.source_cut != source_cut
                    || resolved.selection.cut() != &legal_cut
                { return Err(CeilingInputError::Invalid("ceiling notice must retain the same native authority cuts")); }
                restrictions = join(&restrictions, &resolved.restrictions)?;
                refs.extend(resolved.evidence_refs.iter().copied());
                Some(resolved)
            },
            _ => return Ok(Projected::NotFound),
        }
    } else { None };
    if refs.len() > MAX_REFS { return Err(CeilingInputError::Invalid("ceiling evidence exceeds its reference bound")); }
    if refs.iter().any(|reference| !reference_at_cut(ledger, *reference, anchor, at, &mut ready)) {
        return Err(MovementError::AvailabilityLookahead.into());
    }
    if !permitted(scope, &restrictions, context) { return Ok(Projected::NotFound); }
    let rows: Vec<_> = input.basis_specs().into_iter().map(|basis| (&basis.id, &basis.instruments)).collect();
    let clauses = crate::rev_cos_inputs::clauses::verify_basis_clauses(cas, &rows, &selected_bases)?;
    let mut bases = BTreeMap::new();
    for declaration in input.basis_specs() {
        let selected = selected_bases.remove(&declaration.id).ok_or(RateBasisError::RateBasisJoinMissing)?;
        let handoff = basis_handoff(scope, declaration, &selected, &clauses, &legal_cut)?;
        bases.insert(declaration.id.clone(), StoredCeilingBasis { handoff, legal: selected });
    }
    let mut rates = Vec::new();
    let mut bytes_read = 0usize;
    for (role, declaration) in input.prices() {
        let stored = legal.get(&role).ok_or(CeilingInputError::Invalid("ceiling price role is absent"))?;
        // PCT owns the shared exact token verifier. The result discards its PCT
        // role and retains the distinct movement role assigned by this seed.
        let tokens = crate::pct_inputs::rates::verify_rate_tokens(cas, declaration, stored,
            PctRole::PriorFiledRate, registry, &mut bytes_read)?;
        rates.extend(tokens.into_iter().map(|value| token(role, value)));
    }
    rates.sort_by_key(|value| (value.role, value.fact));
    let seed = match &input.spec.seed {
        CeilingSeedSpec::Indexed { previous_basis, prior_ceiling, prior_rate } => MovementCeilingSeed::Indexed {
            previous_basis: basis(previous_basis, &bases)?,
            prior_ceiling: Box::new(price(prior_ceiling, &legal, CeilingPriceRole::PriorCeiling)?),
            prior_rate: price(prior_rate, &legal, CeilingPriceRole::PriorRate)?,
        },
        CeilingSeedSpec::ResetFromNonIndex { previous_basis, prior_rate } => MovementCeilingSeed::ResetFromNonIndex {
            previous_basis: basis(previous_basis, &bases)?,
            prior_rate: price(prior_rate, &legal, CeilingPriceRole::PriorRate)?,
        },
        CeilingSeedSpec::InitialRate { rate } => MovementCeilingSeed::InitialRate {
            rate: price(rate, &legal, CeilingPriceRole::InitialRate)?,
        },
    };
    let selected_notice = notice.as_ref().map(|notice| -> Result<SelectedIndexNotice, CeilingInputError> {
        Ok(SelectedIndexNotice {
            selection: notice.selection.clone(),
            accession: ScopeId::parse(notice.view.accession.as_str())?,
            version: ScopeId::parse(notice.view.version.as_str())?,
            index_year: notice.view.index_year,
            multiplier: NoticeMultiplier::from_decimal(notice.view.published_millionths, 6,
                SourceIdentity::new(&notice.view.source_reference, notice.selection.fingerprint())?)?,
            admission: notice.admission.clone(),
        })
    }).transpose()?;
    let spec = MovementCeilingSpec {
        basis: basis(&input.spec.basis, &bases)?, seed,
        proposed_rate: input.spec.proposed_rate.as_ref()
            .map(|value| price(value, &legal, CeilingPriceRole::ProposedRate)).transpose()?,
        grandfathered_floor: input.spec.grandfathered_floor.as_ref()
            .map(|value| price(value, &legal, CeilingPriceRole::GrandfatheredFloor)).transpose()?,
        notice: selected_notice, index_year: input.spec.index_year,
        reporting_utc_offset_seconds: input.spec.reporting_utc_offset_seconds,
        evaluated_at: input.spec.evaluated_at,
        admission: FilingAdmission { restrictions: restrictions.clone(), ..input.spec.admission.clone() },
        rules: CeilingRules::v1(), sender: input.sender_taint.clone(),
    };
    let calculation = match assess_movement_at(&spec, &cut, context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    let view = match calculation.project(context)? {
        Projected::Visible(Ok(value)) => value,
        Projected::Visible(Err(error)) => return Err(error.into()),
        _ => return Ok(Projected::NotFound),
    };
    Ok(Projected::Visible(ResolvedCeiling { cut, legal_cut, source_cut, view, bases, legal, rates, clauses, notice,
        mapping_capture: input.mapping_capture(), restrictions,
        evidence_refs: refs.into_iter().collect(), input_anchor_digest: anchor.digest() }))
}
