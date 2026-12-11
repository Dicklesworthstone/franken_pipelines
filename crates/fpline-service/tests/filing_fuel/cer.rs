//! Synthetic captured-source regressions for comparison C. CSV and XBRL bytes
//! pass through the real governor, material permissions, extractors and retained
//! authority. These inputs qualify no real issuer, source mapping or gate.
use super::*;
#[path = "cer/codec.rs"] mod codec;
#[path = "cer/rpc.rs"] mod rpc;
use fpline_claim::boundary_coverage::{
    BoundaryHeatBasis, BoundaryMeterIndependence, BoundaryState, BoundaryWindowKey,
};
use fpline_harvest::cer::{CerGasSchema, CerSeriesKey};
use fpline_service::fuel_cer::{FuelCerCapture, FuelCerHeatBound, FuelCerInput, FuelCerSpec};

const RECEIPTS: &str = "QuantityOfNaturalGasReceivedByUtility";
const CER_METADATA: &[u8] = b"Synthetic owner evidence: published 14-column CER daily gas schema; Synthetic CER company/pipe/Border/South/Export maps to C001060 Main in UTC; revision 1 published at synthetic second 1, revision 2 at second 2; reported daily heat. No independent source qualification.";
const HEAT_BOUND: &[u8] = b"Synthetic independently sourced matched 2023-2025 heat uncertainty bound: adverse fraction 1/100 for the explicitly pinned raw source and issuer revision. No real gas-quality assurance.";
const HEADER: &str = "Date,Day,Month,Year,Company,Pipeline,Key Point,Latitude,Longitude,Direction Of Flow,Trade Type,Capacity (1000 m3/d),Throughput (1000 m3/d),Throughput (GJ/d)\r\n";

fn period(year: i32, quarter: Option<u8>) -> (String, String, u64) {
    let start_month = quarter.map_or(1, |quarter| (quarter - 1) * 3 + 1);
    let start = CivilDate::new(year, start_month, 1).unwrap();
    let end = match quarter {
        Some(quarter @ 1..=3) => CivilDate::new(year, quarter * 3 + 1, 1).unwrap(),
        _ => CivilDate::new(year + 1, 1, 1).unwrap(),
    };
    let last = end.checked_add_days(-1).unwrap();
    let midnight = |date| {
        fpline_time::Instant::from_utc(date, 0, 0, 0)
            .unwrap()
            .unix_seconds()
    };
    (
        format!("{}-{:02}-{:02}", start.year(), start.month(), start.day()),
        format!("{}-{:02}-{:02}", last.year(), last.month(), last.day()),
        ((midnight(end) - midnight(start)) / 86_400) as u64,
    )
}

fn receipt_filing(year: i32, quarter: Option<u8>) -> Filing {
    let published = i64::from((year - 2023) * 4) + i64::from(quarter.unwrap_or(4));
    let schema = format!(
        r#"<xs:schema xmlns:xs="http://www.w3.org/2001/XMLSchema" xmlns:xbrli="http://www.xbrl.org/2003/instance" targetNamespace="{NS}"><xs:element name="{RECEIPTS}" type="xbrli:decimalItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/><xs:element name="SystemAxis" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/><xs:element name="Main" type="xbrli:stringItemType" substitutionGroup="xbrli:item" xbrli:periodType="duration" nillable="true"/></xs:schema>"#
    );
    let resources = [PinnedResource {
        uri: ENTRY,
        bytes: schema.as_bytes(),
        sha256: sha256_bytes(schema.as_bytes()),
    }];
    let mut package = PinnedTaxonomyPackage {
        package_id: "synthetic-cer-receipts",
        version: "1",
        entrypoint: ENTRY,
        resources: &resources,
        package_sha256: [0; 32],
    };
    package.package_sha256 = package_manifest_sha256(&package).unwrap();
    let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default()).unwrap();
    let pin = taxonomy.resolve(ENTRY).unwrap();
    let mut mapping = format!(
        r#"schema_version = 1
id = "synthetic-cer-receipts-map"
package_id = "synthetic-cer-receipts"
taxonomy_version = "1"
entrypoint = "{ENTRY}"
package_sha256 = "sha256:{}"
entrypoint_sha256 = "sha256:{}"
effective_from = "2023-01-01"
effective_to = "2026-01-01"
"#,
        Digest::from_bytes(pin.package_sha256),
        Digest::from_bytes(pin.entrypoint_sha256)
    );
    let periods = match quarter {
        None => vec![("receipts", None), ("q4", Some(4))],
        Some(q) => vec![("receipts", Some(q))],
    };
    let mut contexts = String::new();
    let mut values = String::new();
    let mut requested_periods = BTreeMap::new();
    for (slot, window) in &periods {
        let form = if quarter.is_some() { "3Q" } else { "2" };
        mapping.push_str(&format!(
            r#"
[[concepts]]
id = "{slot}"
form = "{form}"
page = "520"
line = "16"
column = "{slot}"
period = "{slot}"
required = true
collected = true
concept = "{{{NS}}}{RECEIPTS}"
declared_type = "{{http://www.xbrl.org/2003/instance}}decimalItemType"
transform = "decimal"
unit = {{ measures = ["{{{NS}}}Dth"], output = "Dth", basis = "BTU-IT" }}
dimensions = [{{ axis = "{{{NS}}}SystemAxis", container = "segment", member = "{{{NS}}}Main" }}]
authority = "synthetic:owner-cer-receipts-map"
"#
        ));
        let (start, end, days) = period(year, *window);
        contexts.push_str(&format!(r#"<xbrli:context id="{slot}"><xbrli:entity><xbrli:identifier scheme="urn:synthetic:cid">C001060</xbrli:identifier><xbrli:segment><xbrldi:explicitMember dimension="t:SystemAxis">t:Main</xbrldi:explicitMember></xbrli:segment></xbrli:entity><xbrli:period><xbrli:startDate>{start}</xbrli:startDate><xbrli:endDate>{end}</xbrli:endDate></xbrli:period></xbrli:context>"#));
        values.push_str(&format!(
            r#"<t:{RECEIPTS} contextRef="{slot}" unitRef="u" decimals="INF">{}</t:{RECEIPTS}>"#,
            days * 100
        ));
        requested_periods.insert(
            (*slot).to_owned(),
            XbrlPeriod::Duration {
                start: PeriodDate {
                    lexical: start,
                    kind: PeriodDateKind::Date,
                },
                end: PeriodDate {
                    lexical: end,
                    kind: PeriodDateKind::Date,
                },
            },
        );
    }
    let xml = format!(
        r#"<xbrli:xbrl xmlns:xbrli="http://www.xbrl.org/2003/instance" xmlns:xbrldi="http://xbrl.org/2006/xbrldi" xmlns:link="http://www.xbrl.org/2003/linkbase" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:t="{NS}"><link:schemaRef xlink:type="simple" xlink:href="{ENTRY}"/>{contexts}<xbrli:unit id="u"><xbrli:measure>t:Dth</xbrli:measure></xbrli:unit>{values}</xbrli:xbrl>"#
    );
    let mapping = ConceptMap::load(&mapping, sha256_bytes(mapping.as_bytes())).unwrap();
    let extracted = extract_xbrl(
        xml.as_bytes(),
        sha256_bytes(xml.as_bytes()),
        &taxonomy,
        &mapping,
        &ExtractionRequest {
            form: if quarter.is_some() {
                FilingForm::Form3Q
            } else {
                FilingForm::Form2
            },
            entity_scheme: "urn:synthetic:cid".into(),
            entity_identifier: "C001060".into(),
            effective_on: CivilDate::new(year, 7, 1).unwrap(),
            periods: requested_periods,
        },
    )
    .unwrap();
    let restrictions = SourceRestrictions {
        label: Label::public(),
        rights: RightsManifest::new([]).unwrap(),
    };
    let filing_id = id(&format!(
        "synthetic-cer-receipts-{year}-{}",
        quarter.unwrap_or(4)
    ));
    let mut act_spec = records_common::legal_spec(
        &world(),
        at(published - 1).unix_seconds(),
        LegalStatus::Filed,
    );
    act_spec.kind = LegalKind::FilingAct;
    act_spec.issuer = Issuer::Transporter(id("C001060"));
    act_spec.instrument = LegalInstrument {
        identity: filing_id.clone(),
        version: id("v1"),
        locator: "synthetic receipts filing".into(),
    };
    act_spec.payload = LegalPayload::clause(
        "synthetic annual/quarter gas receipts".into(),
        sha(xml.as_bytes()),
    )
    .unwrap();
    act_spec.time = LegalTime::new(
        SupportedTime::at(at(published - 1)),
        TimeInterval::new(at(-86_400), at(86_400)).unwrap(),
        AvailabilityTime::at(at(published)),
        evidence(published),
    );
    act_spec.conditions.clear();
    act_spec.refund_conditions.clear();
    act_spec.retroactivity = Retroactivity::None;
    act_spec.provenance.sources.insert(sha(xml.as_bytes()));
    act_spec.input_restrictions = BTreeMap::from([(
        RecordInputId::Source(sha(xml.as_bytes())),
        restrictions.clone(),
    )]);
    let act = LegalFact::from_admitted_act(act_spec, &Label::public()).unwrap();
    let admission = FilingAdmissionContext {
        world: world(),
        filing_id,
        vintage: FilingVintage::OriginallyFiled,
        publication_time: AvailabilityTime::at(at(published)),
        confidentiality: Label::public(),
        rights: RightsManifest::new([]).unwrap(),
        existence: Existence::ContentOnly,
    };
    let respondent = XbrlRespondentBinding {
        scheme: "urn:synthetic:cid".into(),
        identifier: "C001060".into(),
        respondent: FilingRespondent::Cid(id("C001060")),
        authority: sha(b"synthetic respondent authority"),
    };
    let facts = periods
        .iter()
        .map(|(slot, _)| {
            (
                (*slot).into(),
                admit_xbrl(
                    &extracted,
                    slot,
                    0,
                    &respondent,
                    &admission,
                    PeriodConvention::FixedOffset {
                        minutes_east_of_utc: 0,
                        authority: sha(b"synthetic reporting offset"),
                    },
                    &registry(),
                    &act,
                    &restrictions,
                    &Label::public(),
                )
                .unwrap(),
            )
        })
        .collect();
    let witness = format!(
        "Synthetic CER receipts source={} publication={published}",
        sha(xml.as_bytes()).to_hex()
    );
    Filing {
        xml,
        witness,
        act,
        facts,
        published,
    }
}

fn csv(omit: Option<CivilDate>, duplicate: Option<CivilDate>, excessive: bool) -> Vec<u8> {
    let mut text = HEADER.to_owned();
    let mut date = CivilDate::new(2023, 1, 1).unwrap();
    let end = CivilDate::new(2026, 1, 1).unwrap();
    // Exact source numbers independently chosen: 90 or 110 Dth/day, converted
    // with KA-SUB-03's pinned IT value, against 100 Dth/day filed receipts.
    let energy = if excessive {
        "116.0561437882"
    } else {
        "94.9550267358"
    };
    while date < end {
        if Some(date) != omit {
            let row = format!(
                "{}-{:02}-{:02},{},{},{},Synthetic CER company,Synthetic pipe,Border,49,-100,South,Export,100,3,{energy}\r\n",
                date.year(),
                date.month(),
                date.day(),
                date.day(),
                date.month(),
                date.year()
            );
            text.push_str(&row);
            if Some(date) == duplicate {
                text.push_str(&row);
            }
        }
        date = date.checked_add_days(1).unwrap();
    }
    text.into_bytes()
}

fn cer_catalog() -> String {
    source_common::registry(&["cer.throughput.synthetic"], source_common::ROBOTS)
        .replace("format = \"csv\"", "format = \"txt\"")
}

fn rig_for_cer(filings: &[Filing], csvs: &[Vec<u8>], catalog: &str) -> Rig {
    let mut fixture = Fixture::from_text(catalog.to_owned(), source_common::ROBOTS);
    let objects: Vec<_> = [MAPPING, TOLERANCE, CER_METADATA, HEAT_BOUND]
        .into_iter()
        .map(hash)
        .chain(csvs.iter().map(|bytes| hash(bytes)))
        .chain(filings.iter().flat_map(|filing| {
            [
                hash(filing.xml.as_bytes()),
                hash(filing.witness.as_bytes()),
                filing.act.id().digest(),
            ]
            .into_iter()
            .chain(filing.facts.values().map(|value| value.fact().digest()))
        }))
        .collect();
    for grant in &mut fixture.current_rights {
        grant.byte_objects.extend(objects.iter().copied());
        grant.fields.insert(id("cer.gas.series"));
    }
    for permission in &mut fixture.spec.permissions {
        permission
            .rights
            .byte_objects
            .extend(objects.iter().copied());
        permission.rights.fields.insert(id("cer.gas.series"));
    }
    for usage in fixture.usage.sources.values_mut() {
        usage.fields.insert(id("cer.gas.series"));
    }
    fixture.entitlements.push(EntitlementGrant {
        id: id("fuel-cer-internal"),
        principal: id("reader"),
        world: world(),
        compartments: Label::new([Restriction::Internal]).unwrap(),
        purposes: [id("analysis")].into_iter().collect(),
        access: EntitlementAccess::Content,
        validity: source_common::validity(),
    });
    fixture.refresh_disclosure(1);
    let plan = HarvestPlanSpec {
        dataset: id("synthetic-cer-receipts"),
        action: AcquisitionAction::Fetch,
        window: TimeInterval::new(at(0), at(3600)).unwrap(),
        cadence: HarvestCadence::EverySeconds(10),
        coordinate: "2026-11-30".into(),
        generation: 1,
        client: "fpline-source".into(),
        governor_config: config().fingerprint(),
        conditional_get: ConditionalGet::IfAvailable,
        requests: vec![fixture.request()],
    };
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let dir = trusted_temp_dir(&format!(
        "fpline-fuel-cer-{}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let clock = Clock(Arc::new(AtomicI64::new(0)));
    let mut node = open(&dir, &clock);
    let credential = credential(&mut node);
    fixture.usage.form = DisclosureForm::TypedValue;
    Rig {
        dir,
        node,
        credential,
        fixture,
        plan,
        clock,
        scope: FilingDecisionScope {
            world: world(),
            context: id("CELL-FIL"),
            principal: id("reader"),
            observation_policy: hash(b"synthetic frozen CER receipts policy"),
        },
    }
}

fn setup_cer(csvs: Vec<Vec<u8>>, bound: bool) -> (Rig, CrossScheduleInput, String) {
    setup_cer_with_catalog(csvs, bound, &cer_catalog())
}

fn setup_cer_with_catalog(csvs: Vec<Vec<u8>>, bound: bool, catalog: &str) -> (Rig, CrossScheduleInput, String) {
    let filings: Vec<_> = (2023..=2025)
        .flat_map(|year| {
            [None, Some(1), Some(2), Some(3)]
                .into_iter()
                .map(move |quarter| receipt_filing(year, quarter))
        })
        .collect();
    let mut rig = rig_for_cer(&filings, &csvs, catalog);
    let mapping = rig.capture(MAPPING, 0);
    let tolerance = rig.capture(TOLERANCE, 10);
    let metadata = rig.capture(CER_METADATA, 20);
    let heat = rig.capture(HEAT_BOUND, 30);
    let raws: Vec<_> = csvs
        .iter()
        .enumerate()
        .map(|(index, bytes)| rig.capture(bytes, 40 + index as i64 * 10))
        .collect();
    let receipts: Vec<_> = [&mapping, &tolerance, &metadata, &heat]
        .into_iter()
        .chain(&raws)
        .collect();
    let retained = rig.material(&receipts, 70);
    let mut anchor = String::new();
    for (index, filing) in filings.iter().enumerate() {
        anchor = rig.admit(filing, 100 + index as i64 * 100, None, None).1;
    }
    let seconds = rig.clock.0.load(Ordering::SeqCst);
    let cut = QueryCut::new(
        RuntimeId::parse(&anchor).unwrap(),
        rig.node.ledger().head(ContextId::CellFil).seq,
        at(seconds),
    )
    .unwrap();
    let admission = FilingAdmission {
        sequence: cut.sequence(),
        ordinal: 0,
        available_to_decider: AvailabilityTime::at(at(seconds)),
        witness: hash(CER_METADATA),
        restrictions: SourceRestrictions {
            label: Label::public(),
            rights: RightsManifest::new(
                rig.fixture.current_rights.iter().map(|grant| grant.source),
            )
            .unwrap(),
        },
    };
    let mut annual_receipts = BTreeMap::new();
    let mut quarterly_receipts = BTreeMap::new();
    for (index, year) in (2023..=2025).enumerate() {
        let annual = rig.slot(&filings[index * 4], "receipts", &anchor, seconds);
        let coordinate = match &annual.binding.cell.locator {
            FilingLocator::Xbrl {
                element,
                dimensions,
                ..
            } => FilingQuantityCoordinate::Xbrl {
                element: element.clone(),
                dimensions: dimensions.clone(),
            },
            _ => panic!("actual source extractor must preserve receipts coordinate"),
        };
        let contract = FilingQuarterContract {
            mapping_source: sha(MAPPING),
            admission: admission.clone(),
            scope: rig.scope.clone(),
            cut: cut.clone(),
            policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)),
            respondent: FilingRespondent::Cid(id("C001060")),
            year,
            reporting_utc_offset_seconds: 0,
            family: FilingQuarterFamily::GasForm2,
            vintage: FilingVintage::OriginallyFiled,
            coordinate,
            basis: energy_basis(),
        };
        for quarter in 1..=4 {
            let source = if quarter == 4 {
                rig.slot(&filings[index * 4], "q4", &anchor, seconds)
            } else {
                rig.slot(
                    &filings[index * 4 + usize::from(quarter)],
                    "receipts",
                    &anchor,
                    seconds,
                )
            };
            quarterly_receipts.insert(
                (year, quarter),
                FilingQuarterRequest {
                    contract: contract.clone(),
                    quarter,
                    inputs: FilingQuarterInputs::Direct(source),
                },
            );
        }
        annual_receipts.insert(year, annual);
    }
    let case_key = FuelCaseKey {
        cid: id("C001060"),
        year: 2025,
        system: id("main"),
    };
    let snapshot = CrossScheduleSnapshot {
        id: id("synthetic-fuel-cer-declaration"),
        mapping_source: sha(MAPPING),
        tolerance_source: sha(TOLERANCE),
        admission,
        decision: rig.scope.clone(),
        cut,
        policy: FilingVintagePolicy::LatestAsKnownAt(at(seconds)),
        reporting_utc_offset_seconds: 0,
        energy_basis: energy_basis(),
        cases: vec![CrossScheduleCase {
            key: case_key.clone(),
            system: FuelSystemScope::Xbrl {
                system_axis: qname("SystemAxis"),
                system_member: FilingDimensionValue::Explicit(qname("Main")),
                station_axis: qname("StationAxis"),
            },
            family: FilingQuarterFamily::GasForm2,
            vintage: FilingVintage::OriginallyFiled,
            annual_filing_id: id("synthetic-cer-receipts-2025-4"),
            annual_source: sha(filings[8].xml.as_bytes()),
            station_fuel: None,
            annual_quarters: vec![AnnualQuarterLine {
                id: id("receipts"),
                line: Page520Line::Receipts,
                annual: annual_receipts[&2025].clone(),
                quarters: std::array::from_fn(|index| {
                    quarterly_receipts[&(2025, index as u8 + 1)].clone()
                }),
            }],
            peak_day: None,
        }],
    };
    let spec = FuelCerSpec {
        schema: CerGasSchema::published_gas_v1(sha(CER_METADATA)).unwrap(),
        series_key: CerSeriesKey {
            company: "Synthetic CER company".into(),
            pipeline: "Synthetic pipe".into(),
            point: "Border".into(),
            direction: "South".into(),
            trade_type: "Export".into(),
            commodity: None,
            product: None,
        },
        last_complete_year: 2025,
        heat_basis: BoundaryHeatBasis::Daily {
            source: sha(CER_METADATA),
        },
        meter_independence: BoundaryMeterIndependence::Unknown,
        annual_receipts,
        quarterly_receipts,
        adverse_heat: bound.then(|| FuelCerHeatBound {
            series_source_sha256: sha(csvs.last().unwrap()),
            series_revision: csvs.len() as u64,
            source: sha(HEAT_BOUND),
            locator: "synthetic independently retained matched heat bound".into(),
            adverse_fraction: Rational::new(1, 100).unwrap(),
            period: TimeInterval::new(
                BoundaryWindowKey::Annual(2023).period(0).unwrap().start(),
                BoundaryWindowKey::Annual(2025).period(0).unwrap().end(),
            )
            .unwrap(),
        }),
    };
    let captures: Vec<_> = retained[4..]
        .iter()
        .enumerate()
        .map(|(index, capture)| FuelCerCapture {
            capture,
            revision: index as u64 + 1,
            revision_source: sha(CER_METADATA),
            publication: AvailabilityTime::at(at(index as i64 + 1)),
            publication_source: sha(CER_METADATA),
        })
        .collect();
    let cer = FuelCerInput::from_captured(spec, &captures, &[&retained[2], &retained[3]]).unwrap();
    let input =
        CrossScheduleInput::from_captured(snapshot, Label::public(), &retained[0], &retained[1])
            .unwrap()
            .with_cer_inputs(BTreeMap::from([(case_key, cer)]))
            .unwrap();
    rig.time(seconds + 10);
    (rig, input, anchor)
}

fn decision_input(input: CrossScheduleInput, catalog: &str) -> CrossScheduleInput {
    let cer = input.cer_inputs().iter().map(|(key, declaration)| {
        (key.clone(), declaration.clone().with_decision_catalog(catalog.to_owned()).unwrap())
    }).collect();
    input.with_cer_inputs(cer).unwrap()
}

fn comparison(result: &ResolvedCrossSchedule) -> &CerComparisonView {
    match &case(result).cer_comparison {
        CerComparison::Compared(view) => view,
        other => panic!("expected source-backed CER comparison: {other:?}"),
    }
}

#[test]
fn governed_daily_series_and_filing_panel_survive_restart_with_all_fifteen_windows() {
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, false)], true);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let view = comparison(&result);
    assert_eq!(view.coverage.windows().len(), 15);
    assert_eq!(view.windows.len(), 5);
    assert_eq!(view.coverage.state(), BoundaryState::Qualified);
    for window in view.coverage.windows().values() {
        assert_eq!(window.share(), Some(Rational::new(9, 10).unwrap()));
        assert_eq!(
            window.lower_share(),
            Some(Rational::new(891, 1000).unwrap())
        );
        assert!(window.refusal().is_none());
        assert!(window.missing_days().is_empty());
        assert!(window.duplicate_days().is_empty());
    }
    assert_eq!(
        view.coverage.windows()[&BoundaryWindowKey::Annual(2024)].receipts_dth(),
        Some(Rational::from_integer(36_600))
    );
    assert!(
        view.windows
            .values()
            .all(|window| window.class == CerWindowClass::Coverage)
    );
    assert_eq!(result.sources.len(), 15);
    let provenance = result.cer_provenance.values().next().unwrap();
    assert_eq!(provenance.series.rows().len(), 1096);
    assert_eq!(provenance.captures.len(), 1);
    assert!(
        provenance
            .captures
            .iter()
            .all(|capture| capture.committed.context == ContextId::CellSrc
                && result.evidence_refs.contains(&capture.committed))
    );
    assert_eq!(
        visible(rig.reopen().compute(&input, &anchor).unwrap()).view,
        result.view
    );
}

#[test]
fn latest_revision_gap_is_retained_without_backfilling_from_earlier_capture() {
    let missing = CivilDate::new(2024, 2, 29).unwrap();
    let (rig, input, anchor) = setup_cer(
        vec![csv(None, None, false), csv(Some(missing), None, false)],
        false,
    );
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let view = comparison(&result);
    assert_eq!(view.coverage.windows().len(), 15);
    assert_eq!(view.coverage.state(), BoundaryState::Failed);
    let quarter = &view.coverage.windows()[&BoundaryWindowKey::Quarter {
        year: 2024,
        quarter: 1,
    }];
    assert_eq!(quarter.missing_days(), &[missing]);
    assert!(quarter.refusal().is_some());
    assert_eq!(quarter.numerator_dth(), None);
    let provenance = result.cer_provenance.values().next().unwrap();
    assert_eq!(provenance.captures.len(), 2);
    assert_eq!(provenance.series.capture().revision, 2);
    assert!(provenance.series.withdrawn_dates().contains(&missing));
}

#[test]
fn duplicate_day_refuses_affected_annual_and_quarter_without_shrinking_panel() {
    let duplicate = CivilDate::new(2025, 5, 2).unwrap();
    let (rig, input, anchor) = setup_cer(vec![csv(None, Some(duplicate), false)], false);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    let view = comparison(&result);
    assert_eq!(view.coverage.windows().len(), 15);
    assert_eq!(view.coverage.state(), BoundaryState::Failed);
    for key in [
        BoundaryWindowKey::Annual(2025),
        BoundaryWindowKey::Quarter {
            year: 2025,
            quarter: 2,
        },
    ] {
        let window = &view.windows[&key];
        assert_eq!(window.boundary.duplicate_days(), &[duplicate]);
        assert!(matches!(window.class, CerWindowClass::Refused(_)));
        assert_eq!(window.delta_dth, None);
    }
}

#[test]
fn excess_energy_needs_independent_heat_bound_before_issuer_discrepancy() {
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, true)], true);
    let result = visible(rig.compute(&input, &anchor).unwrap());
    for window in comparison(&result).windows.values() {
        assert_eq!(
            window.boundary.share(),
            Some(Rational::new(11, 10).unwrap())
        );
        assert_eq!(
            window.discrepancy_threshold,
            Some(Rational::new(101, 100).unwrap())
        );
        assert_eq!(window.class, CerWindowClass::IssuerDiscrepancy);
    }
    let mut cer_inputs = input.cer_inputs().clone();
    cer_inputs.values_mut().next().unwrap().spec.adverse_heat = None;
    let unbounded = input.clone().with_cer_inputs(cer_inputs).unwrap();
    let result = visible(rig.compute(&unbounded, &anchor).unwrap());
    assert!(
        comparison(&result)
            .windows
            .values()
            .all(|window| window.class == CerWindowClass::UndecidableHeatBasis)
    );
}

#[test]
fn free_text_and_exact_series_field_are_checked_before_malformed_csv() {
    for remove_form in [true, false] {
        let (mut rig, input, anchor) = setup_cer(
            vec![b"malformed captured CSV,never valid headers\n".to_vec()],
            false,
        );
        if remove_form {
            for grant in &mut rig.fixture.current_rights {
                grant.forms.remove(&DisclosureForm::FreeText);
            }
            rig.fixture
                .refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        } else {
            for usage in rig.fixture.usage.sources.values_mut() {
                usage.fields.remove(&id("cer.gas.series"));
            }
        }
        assert!(matches!(
            rig.compute(&input, &anchor).unwrap(),
            Projected::NotFound
        ));
        assert!(matches!(
            rig.reopen().compute(&input, &anchor).unwrap(),
            Projected::NotFound
        ));
    }
}

#[test]
fn last_complete_year_cannot_include_an_incomplete_calendar_year() {
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, false)], false);
    let mut cer_inputs = input.cer_inputs().clone();
    let cer = cer_inputs.values_mut().next().unwrap();
    cer.spec.last_complete_year = 2026;
    cer.spec.annual_receipts.remove(&2023);
    cer.spec
        .quarterly_receipts
        .retain(|(year, _), _| *year >= 2024);
    let input = input.with_cer_inputs(cer_inputs).unwrap();
    assert_eq!(
        rig.compute(&input, &anchor).unwrap_err().refusal_code(),
        Some(208)
    );
}

#[test]
fn source_capture_after_requested_anchor_is_not_admitted_into_earlier_cut() {
    let (mut rig, input, anchor) = setup_cer(vec![csv(None, None, false)], false);
    let late_bytes = csv(None, None, true);
    let content = hash(&late_bytes);
    for grant in &mut rig.fixture.current_rights {
        grant.byte_objects.insert(content);
    }
    for permission in &mut rig.fixture.spec.permissions {
        permission.rights.byte_objects.insert(content);
    }
    rig.fixture.spec.epoch += 1;
    rig.fixture
        .refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
    let late = rig.capture(&late_bytes, 1500);
    let late = rig.material(&[&late], 1520).into_iter().next().unwrap();
    // The source's original current material permissions and later actual
    // capture reference are retained. Reusing older owner selectors cannot
    // move that capture backwards across the requested anchor.
    let original = input.cer_inputs().values().next().unwrap();
    let mut spec = original.spec.clone();
    spec.schema = CerGasSchema::published_gas_v1(sha(&late_bytes)).unwrap();
    spec.heat_basis = BoundaryHeatBasis::Daily {
        source: sha(&late_bytes),
    };
    let late_input = FuelCerInput::from_captured(
        spec,
        &[FuelCerCapture {
            capture: &late,
            revision: 3,
            revision_source: sha(&late_bytes),
            publication: AvailabilityTime::at(at(1)),
            publication_source: sha(&late_bytes),
        }],
        &[],
    )
    .unwrap();
    let key = input.snapshot.cases[0].key.clone();
    let input = input
        .with_cer_inputs(BTreeMap::from([(key, late_input)]))
        .unwrap();
    assert_eq!(
        rig.compute(&input, &anchor).unwrap_err().refusal_code(),
        Some(208)
    );
}

#[test]
fn older_owner_panel_cannot_replace_latest_three_reporting_years() {
    let (rig, mut input, anchor) = setup_cer(vec![csv(None, None, false)], false);
    let mut cer = input.cer_inputs().values().next().unwrap().clone();
    cer.spec.last_complete_year = 2024;
    cer.spec.annual_receipts.remove(&2025);
    cer.spec.quarterly_receipts.retain(|(year, _), _| *year <= 2024);
    let case = &mut input.snapshot.cases[0];
    case.key.year = 2024;
    case.annual_filing_id = id("synthetic-cer-receipts-2024-4");
    case.annual_source = sha(receipt_filing(2024, None).xml.as_bytes());
    case.annual_quarters[0].annual = cer.spec.annual_receipts[&2024].clone();
    case.annual_quarters[0].quarters = std::array::from_fn(|index|
        cer.spec.quarterly_receipts[&(2024, index as u8 + 1)].clone());
    let key = case.key.clone();
    let input = input.with_cer_inputs(BTreeMap::from([(key, cer)])).unwrap();
    assert_eq!(rig.compute(&input, &anchor).unwrap_err().refusal_code(), Some(103));
}

#[test]
fn version_two_declaration_roundtrip_retains_exact_cer_sources_and_restart_result() {
    use fpline_service::fuel_inputs::{decode_cross_schedule_input, encode_cross_schedule_input};
    let (rig, input, anchor) = setup_cer(vec![csv(None, None, false)], true);
    let encoded = encode_cross_schedule_input(&input).unwrap();
    let empty = input.clone().with_documentary_explanations(BTreeMap::new(), &[]).unwrap();
    assert_eq!(empty.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert_eq!(encode_cross_schedule_input(&empty).unwrap(), encoded);
    let value = json::parse(&encoded).unwrap();
    assert_eq!(
        value.get("schema"),
        Some(&JsonValue::string("fpline.cross-schedule-input/2"))
    );
    let decoded = decode_cross_schedule_input(&encoded).unwrap();
    assert_eq!(decoded.fingerprint().unwrap(), input.fingerprint().unwrap());
    assert_eq!(encode_cross_schedule_input(&decoded).unwrap(), encoded);
    let expected = visible(rig.compute(&input, &anchor).unwrap());
    let actual = visible(rig.reopen().compute(&decoded, &anchor).unwrap());
    assert_eq!(actual.view, expected.view);
    assert_eq!(actual.cer_provenance, expected.cer_provenance);
}

#[test]
fn canonical_cer_input_cannot_embed_precomputed_daily_values_or_ratios() {
    use fpline_service::fuel_inputs::{decode_cross_schedule_input, encode_cross_schedule_input};
    let (_, input, _) = setup_cer(vec![csv(None, None, false)], false);
    for injected in [
        "days",
        "share",
        "numerator_dth",
        "selection_digest",
        "qualified",
    ] {
        let mut value = json::parse(&encode_cross_schedule_input(&input).unwrap()).unwrap();
        let JsonValue::Object(envelope) = &mut value else {
            panic!("canonical envelope");
        };
        let payload = envelope.get_mut("payload").unwrap();
        let JsonValue::Object(payload_fields) = payload else {
            panic!("canonical payload");
        };
        let JsonValue::Array(cer) = payload_fields.get_mut("cer").unwrap() else {
            panic!("CER declaration array");
        };
        let JsonValue::Object(row) = &mut cer[0] else {
            panic!("CER case row");
        };
        let JsonValue::Object(declaration) = row.get_mut("input").unwrap() else {
            panic!("CER input");
        };
        declaration.insert(injected.into(), JsonValue::unsigned(1));
        let checksum = hash(&json::encode(payload).unwrap());
        envelope.insert("checksum".into(), JsonValue::string(checksum.to_hex()));
        assert!(
            decode_cross_schedule_input(&json::encode(&value).unwrap()).is_err(),
            "accepted computed {injected}"
        );
    }
}

#[test]
fn schema_heat_convention_and_bound_vintage_are_part_of_declaration_identity() {
    let (_, input, _) = setup_cer(vec![csv(None, None, false)], true);
    let original = input.fingerprint().unwrap();
    let mut changed = input.cer_inputs().clone();
    let cer = changed.values_mut().next().unwrap();
    let mut headers = cer.spec.schema.headers().to_vec();
    headers.swap(0, 1);
    cer.spec.schema = CerGasSchema::new(
        cer.spec.schema.id().clone(),
        cer.spec.schema.source(),
        headers,
    )
    .unwrap();
    assert_ne!(
        input
            .clone()
            .with_cer_inputs(changed)
            .unwrap()
            .fingerprint()
            .unwrap(),
        original
    );
    let mut changed = input.cer_inputs().clone();
    changed.values_mut().next().unwrap().spec.heat_basis = BoundaryHeatBasis::Fixed {
        gigajoules_per_thousand_cubic_metres: Rational::new(75, 2).unwrap(),
        source: sha(CER_METADATA),
    };
    assert_ne!(
        input
            .clone()
            .with_cer_inputs(changed)
            .unwrap()
            .fingerprint()
            .unwrap(),
        original
    );
    let mut changed = input.cer_inputs().clone();
    changed
        .values_mut()
        .next()
        .unwrap()
        .spec
        .adverse_heat
        .as_mut()
        .unwrap()
        .series_revision = 2;
    assert!(
        input.with_cer_inputs(changed).is_err(),
        "a heat bound cannot silently attach to a different source revision"
    );
}
