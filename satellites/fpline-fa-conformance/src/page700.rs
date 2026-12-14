//! Exercise the actual Stamp renderer and the same typed selections used by COS.
//! Closed synthetic inputs only. No path for user evidence to inherit fixture authority.
use super::{Destination, ENTITY, PART352, Result, V, obj, packet};
use fpline_claim::*;
use fpline_core::hash::{hash, sha256_bytes};
use fpline_cos::{Page700Binding, Page700Line, Page700Rules, Page700RulesSpec, annual_period};
use fpline_fa_bridge::{
    ChartOfAccounts, EntryClass, OutboxBody, OutboxDocument, OutboxKey, OutboxLog, PostEntry,
    PostingLine, Side, WorkpaperBinding, parse_civil_date_strict,
};
use fpline_money::{Ccy, Money};
use fpline_registry::{
    profile::{self, Table, Value},
    wording::WordingLint,
};
use fpline_stamp::{
    AssuranceDisposition, AssuranceGuard, Audience, ConceptMap, CrossScheduleInputs,
    DRAFT_WATERMARK, Draft, EditCheckOutcome, FilingSpec, RenderRequest, render_form6_p700,
};
use fpline_time::{
    AvailabilityTime, Instant, LegalTime, SupportedTime, TimeEvidence, TimeInterval, TimeSource,
};
use fpline_units::{RuntimeId, WorldId};
use std::collections::{BTreeMap, BTreeSet};

const SOURCE: &str = include_str!("../../../fixtures/stamp/keystone_p700_2021_2025.toml");
const MAP: &str = include_str!("../../../registries/ferc_xbrl_concepts/2025-v0.toml");
const WORDING: &str = include_str!("../../../registries/wording.toml");
const SOURCE_SHA: &str = "42eb838eb7f283db9e0bcae1022243c5dcfb92bd9f0177b951587ca6062f30e8";
const MAP_SHA: &str = "d964a25b7e076c756e639cc88d2545482153b5184348e051eeb69e426da67004";
const COSTS: [&str; 7] = [
    "l1_om",
    "l2_depr",
    "l3_afudc_depr",
    "l4_def_earn",
    "l7c_return",
    "l8_tax",
    "l9_total_cos",
];

fn inputs(year: i32) -> Result<Table> {
    if sha256_bytes(SOURCE.as_bytes()) != *SourceSha256::parse_hex(SOURCE_SHA)?.as_bytes() {
        return Err("unreviewed Page 700 fixture revision".into());
    }
    let root = profile::parse(SOURCE)?;
    let Some(Value::Array(years)) = root.get("year") else {
        return Err("missing years".into());
    };
    let mut selected = None;
    for row in years {
        let Value::Table(t) = row else {
            return Err("malformed year".into());
        };
        if value(t, "year")? == i128::from(year) && selected.replace(t).is_some() {
            return Err("ambiguous Page 700 year".into());
        }
    }
    Ok(selected.ok_or("unknown Page 700 year")?.clone())
}

fn value(t: &Table, name: &str) -> Result<i128> {
    match t.get(name) {
        Some(Value::Int(v)) => Ok(i128::from(*v)),
        _ => Err(format!("required integer {name}").into()),
    }
}

fn usd(minor: i128) -> Money {
    Money::new(Ccy::Usd, minor)
}

fn render(year: i32, row: &Table) -> Result<Draft> {
    let map = ConceptMap::load(MAP, *SourceSha256::parse_hex(MAP_SHA)?.as_bytes())?;
    let lint = WordingLint::load(WORDING)?;
    let source = SourceSha256::parse_hex(SOURCE_SHA)?;
    let cid = ScopeId::parse("C001060")?;
    let world = WorldId::parse(&format!("sim.w7kq2ma.{year:08x}"))?;
    let period = annual_period(year, 0)?;
    let published = Instant::from_unix_seconds(1_780_000_000);
    let as_of = Instant::from_unix_seconds(1_790_000_000);
    let cut = QueryCut::new(RuntimeId::parse("anc_stamp")?, 10, as_of)?;
    let scope = FilingDecisionScope {
        world: world.clone(),
        context: ScopeId::parse("synthetic-stamp-context")?,
        principal: ScopeId::parse("original-decider")?,
        observation_policy: hash(b"synthetic internal disclosure only"),
    };
    let rights = RightsManifest::new([])?;
    let restrictions = SourceRestrictions {
        label: Label::public(),
        rights: rights.clone(),
    };
    let admission = |sequence, ordinal| FilingAdmission {
        sequence,
        ordinal,
        available_to_decider: AvailabilityTime::at(published),
        witness: hash(format!("{SOURCE_SHA}/{year}/{sequence}/{ordinal}").as_bytes()),
        restrictions: restrictions.clone(),
    };
    let instrument = ScopeId::parse(&format!("synthetic-p700-{year}"))?;
    let issuer = RecordedIssuerAct::from_admitted(
        IssuerAct {
            actor: ScopeId::parse("synthetic-filer")?,
            role: ScopeId::parse("filing-officer")?,
            world: world.clone(),
            at: published,
            receipt: hash(SOURCE.as_bytes()),
            origin: IssuerActOrigin::Simulated,
        },
        SupportedTime::at(published),
    )?;
    let public = Label::public();
    let act = LegalFact::from_admitted_act(
        LegalFactSpec {
            kind: LegalKind::FilingAct,
            issuer: Issuer::Transporter(cid.clone()),
            instrument: LegalInstrument {
                identity: instrument.clone(),
                version: ScopeId::parse("original")?,
                locator: format!("synthetic Form 6 Page 700 FY{year}"),
            },
            act: issuer,
            payload: LegalPayload::clause("Synthetic Page 700 TOML fixture".into(), source)?,
            time: LegalTime::new(
                SupportedTime::at(published),
                period,
                AvailabilityTime::at(published),
                TimeEvidence::new(TimeSource::Filing, published, Some(0))?,
            ),
            status: LegalStatus::Filed,
            retroactivity: Retroactivity::None,
            jurisdiction: Jurisdiction::Ica,
            record_support: None,
            conditions: BTreeSet::new(),
            refund_conditions: BTreeSet::new(),
            provenance: RecordProvenance {
                sources: BTreeSet::from([source]),
                ..Default::default()
            },
            input_restrictions: BTreeMap::from([(
                RecordInputId::Source(source),
                restrictions.clone(),
            )]),
            confidentiality: public.clone(),
            rights: rights.clone(),
            existence: Existence::ContentOnly,
        },
        &public,
    )?;

    let extraction = FilingExtraction {
        parser: ScopeId::parse("synthetic-p700-toml")?,
        parser_version: ScopeId::parse("v1")?,
    };
    let respondent = FilingRespondent::Cid(cid);
    let policy = FilingVintagePolicy::LatestAsKnownAt(as_of);
    let mut versions = Vec::new();
    let mut bindings = Vec::new();
    let mut queries = Vec::new();
    for (i, (line, key)) in Page700Line::ALL.into_iter().zip(COSTS).enumerate() {
        let cell = FilingCell {
            respondent: respondent.clone(),
            form: FilingForm::Form6,
            period: FilingPeriod::Duration(period),
            locator: FilingLocator::PageLine {
                page: "700".into(),
                line: line.printed_line().into(),
                column: Some("current-year".into()),
            },
        };
        let amount = value(row, key)?;
        let mag = amount.unsigned_abs();
        let raw_token = format!(
            "{}{}.{:02}",
            if amount < 0 { "-" } else { "" },
            mag / 100,
            mag % 100
        );
        let fact = FilingFact::from_admitted_act(
            FilingFactSpec {
                key: FilingKey {
                    cell: cell.clone(),
                    vintage: FilingVintage::OriginallyFiled,
                },
                world: world.clone(),
                filing_id: instrument.clone(),
                value: FilingValue::money(usd(amount)),
                publication_time: AvailabilityTime::at(published),
                raw_token,
                source_sha256: source,
                extraction: extraction.clone(),
                confidentiality: public.clone(),
                rights: rights.clone(),
                existence: Existence::ContentOnly,
            },
            &act,
            &restrictions,
            &public,
        )?;
        versions.push(AdmittedFilingFact {
            fact,
            admission: admission(1, i.try_into()?),
            public_proof: None,
        });
        bindings.push(Page700Binding {
            line,
            cell: cell.clone(),
            extraction: extraction.clone(),
        });
        queries.push(FilingQuery {
            cell,
            policy: Some(policy.clone()),
            cut: cut.clone(),
            parser: extraction.clone(),
            mode: FilingReadMode::Operational,
            require_fact: None,
        });
    }
    let history = FilingHistory::from_admitted(scope.clone(), versions, vec![], vec![])?;
    let principal = ScopeId::parse("synthetic-reviewer")?;
    let purpose = ScopeId::parse("p700-rerender")?;
    let viewer = ViewerContext::from_resolved(
        world.clone(),
        Recipient::Principal(principal.clone()),
        purpose.clone(),
        as_of,
    );
    let access = DisclosurePolicy::new(
        1,
        vec![(world.clone(), public.clone())],
        vec![EntitlementGrant {
            id: ScopeId::parse("internal-grant")?,
            principal,
            world,
            compartments: Label::new([Restriction::Internal])?,
            purposes: BTreeSet::from([purpose]),
            access: EntitlementAccess::Content,
            validity: TimeInterval::new(published, Instant::from_unix_seconds(4_000_000_000))?,
        }],
        vec![],
    )?;
    let usage = DisclosureUse {
        venue: DisclosureVenue::Internal(ScopeId::parse("internal-review")?),
        form: DisclosureForm::TypedValue,
        sources: BTreeMap::new(),
    };
    let view = ViewContext {
        viewer: &viewer,
        policy: &access,
        usage: &usage,
    };
    let mut selections = Vec::new();
    for query in &queries {
        let Projected::Visible(Ok(selection)) = history.project(query, &view)? else {
            return Err("Page 700 filing cell not visible or not uniquely selected".into());
        };
        selections.push(selection);
    }
    let rules = Page700Rules::from_admitted(Page700RulesSpec {
        rules_version: ScopeId::parse("p700-v1")?,
        construction: ScopeId::parse("signed-filed-components")?,
        mapping_digest: hash(MAP.as_bytes()),
        scope,
        cut,
        vintage_policy: policy,
        respondent,
        calendar_year: year,
        reporting_utc_offset_seconds: 0,
        admission: admission(2, 0),
        bindings,
        blank_zero_rules: vec![],
    })?;
    let spec = FilingSpec {
        id: format!("fsp_form6_p700_{year}"),
        form: "6".into(),
        form_year: year,
        rule_citation: "18 CFR 357.2, Order 783 App. B".into(),
        edition_date: format!("{year}-04-01"),
        filer_test: "interstate oil pipeline subject to ICA annual Form 6".into(),
        due_date_rule: "April 18 of the following calendar year".into(),
        renderer_version: "fpline-stamp/0.0.1".into(),
        concept_map_version: map.taxonomy_version().into(),
        concept_map_sha256: map.sha256(),
    };
    let draft = render_form6_p700(&RenderRequest {
        spec: Some(&spec),
        concept_map: &map,
        rules: &rules,
        selections: &selections,
        sender: &public,
        view_context: &view,
        audience: Audience::Internal,
        assurance: AssuranceGuard::m0_default(),
        wording_lint: &lint,
        extra: CrossScheduleInputs {
            line10_revenue: Some(usd(value(row, "l10_revenue")?)),
            line11_barrels: Some(value(row, "l11_barrels")?),
            line12_barrel_miles: Some(value(row, "l12_barrel_miles")?),
            pages_600_barrels: Some(value(row, "p600_barrels")?),
            pages_601_barrel_miles: Some(value(row, "p601_barrel_miles")?),
            cer_annual_barrels: Some(value(row, "cer_barrels")?),
            ..Default::default()
        },
    })?;
    if !draft.gaps.is_empty()
        || !draft.diffs.is_empty()
        || draft.cos_residual != Some(usd(0))
        || draft.computed_total_cos != Some(usd(value(row, "l9_total_cos")?))
        || draft.filed_total_cos != draft.computed_total_cos
        || draft.watermark != DRAFT_WATERMARK
        || draft.assurance.disposition != AssuranceDisposition::ScreenOnly
        || draft.edit_checks.is_empty()
        || draft
            .edit_checks
            .iter()
            .any(|c| c.outcome != EditCheckOutcome::Pass)
        || draft.flags.entries().iter().any(|(_, v)| v.value())
    {
        return Err("incomplete or inconsistent Stamp draft".into());
    }
    Ok(draft)
}

// The Part 352 fixture contains no cash account. This simulation-only asset
// represents the modeled cash flows and is never added to the registry.
pub(super) fn chart() -> Result<ChartOfAccounts> {
    Ok(ChartOfAccounts::from_toml(&format!(
        "{PART352}\n{}",
        r#"
[[account]]
code = "SIM-CASH"
name = "Simulation cash"
leaf = true
normal_balance = "debit"
statement = "asset"
verify = true
"#
    ))?)
}

pub(super) fn compile(dest: &Destination, year: i32, key: &str) -> Result<V> {
    let draft = render(year, &inputs(year)?)?;
    let [page] = draft.pages.as_slice() else {
        return Err("expected one rendered page".into());
    };
    let mut amounts = BTreeMap::new();
    for line in &page.lines {
        if let Some(amount) = line.amount {
            if amount.ccy() != Ccy::Usd || amounts.insert(line.line.as_str(), amount).is_some() {
                return Err("non-USD or duplicate draft cell".into());
            }
        }
    }
    let bytes = draft.canonical_bytes();
    if hash(&bytes) != draft.draft_digest {
        return Err("draft digest mismatch".into());
    }
    let digest = format!("blake3:{}", draft.draft_digest.to_hex());
    let date = parse_civil_date_strict(&format!("{year}-12-31"))?;
    let mut log = OutboxLog::new(key)?.with_compat_version("1");
    for (line, slot, dr, cr) in [
        ("1", "om", "610", "SIM-CASH"),
        ("2", "dep", "610", "31"),
        ("10", "rev", "SIM-CASH", "600"),
    ] {
        let amount = *amounts.get(line).ok_or("missing required monetary line")?;
        let leg = |account: &str, side| PostingLine {
            entity: ENTITY.into(),
            account: account.into(),
            side,
            amount,
            dimensions: BTreeMap::new(),
            ecfr_citation: Some(match account {
                "SIM-CASH" => "18 CFR Part 352 Account 10 Cash (simulation alias)".into(),
                _ => format!("18 CFR Part 352 Account {account} (simulation only)"),
            }),
            memo: Some(format!("Page 700, line {line}")),
        };
        let doc = OutboxDocument::seal(
            OutboxBody {
                key: OutboxKey::parse(&format!(
                    "fpline1:sim.w7kq2ma.{year:08x}:fa.{slot}:RC:{ENTITY}.A:PM{year}-12:g0"
                ))?,
                principal_scope: dest.principal_scope.clone(),
                preparer: "fixture".into(),
                effective_date: date,
                entry_class: EntryClass::Original,
                evidence_refs: vec![draft.id.clone(), SOURCE_SHA.into()],
                entry: Some(PostEntry {
                    description: format!("Synthetic FY{year} line {line}"),
                    source_workflow: None,
                    lines: vec![leg(dr, Side::Debit), leg(cr, Side::Credit)],
                }),
                workpaper: Some(WorkpaperBinding {
                    workpaper_digest: digest.clone(),
                    expected_predecessor: "genesis".into(),
                    compat_version: "1".into(),
                }),
            },
            key,
        )?;
        log.append_bound(doc, &digest, "genesis")?;
    }
    let mut canonical = String::with_capacity(bytes.len() * 2);
    use std::fmt::Write;
    for byte in bytes {
        write!(canonical, "{byte:02x}")?;
    }
    Ok(obj([
        ("packet", packet(log.documents(), key, dest, &chart()?)?),
        ("workpaper", V::string(canonical)),
        ("draft_id", V::string(draft.id)),
        ("digest", V::string(digest)),
        ("source_sha256", V::string(SOURCE_SHA)),
        (
            "concept_map_sha256",
            V::string(draft.concept_map_sha256_hex),
        ),
        ("assurance", V::string(draft.assurance.disposition.as_str())),
        ("watermark", V::string(draft.watermark)),
        (
            "flags",
            V::Object(
                draft
                    .flags
                    .entries()
                    .into_iter()
                    .map(|(k, v)| (k.into(), V::Bool(v.value())))
                    .collect(),
            ),
        ),
        (
            "minor",
            V::Object(
                amounts
                    .into_iter()
                    .map(|(line, amount)| (line.into(), V::string(amount.minor().to_string())))
                    .collect(),
            ),
        ),
    ]))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn cash_alias_requires_line_citation_and_stays_local() -> Result<()> {
        assert!(
            ChartOfAccounts::from_toml(PART352)?
                .get("SIM-CASH")
                .is_none()
        );
        let simulation = chart()?;
        let cash = simulation.get("SIM-CASH").ok_or("missing cash alias")?;
        assert!(cash.leaf && cash.verify && cash.ecfr_citation.is_none());
        Ok(())
    }

    #[test]
    fn five_synthetic_years_render_without_a_plug() -> Result<()> {
        let dest = super::super::destination("01010101010101010101010101010101", "RC", "operator")?;
        let mut unique = BTreeSet::new();
        for year in 2021..=2025 {
            let out = compile(&dest, year, "fixture")?;
            assert_eq!(out, compile(&dest, year, "fixture")?);
            assert!(
                unique.insert(
                    out.get("digest")
                        .and_then(V::as_str)
                        .ok_or("digest")?
                        .to_string()
                )
            );
        }
        assert!(inputs(2020).is_err());
        assert!(inputs(2026).is_err());
        for field in [
            "l9_total_cos",
            "p600_barrels",
            "p601_barrel_miles",
            "cer_barrels",
        ] {
            let mut t = inputs(2025)?;
            t.insert(field.into(), Value::Int(1));
            assert!(render(2025, &t).is_err(), "{field}");
        }
        Ok(())
    }
}
