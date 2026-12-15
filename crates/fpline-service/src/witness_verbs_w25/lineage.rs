//! KA-RB-01R inspects a complete admitted comparison. Selecting a CID only
//! changes which evidence is serialized after both projections succeed.
use super::{lin, lin_op_s, opt_rat};
use crate::fuel_inputs::codec::atoms::{availability, cut, interval, number, object, policy, text};
use crate::{ServiceNode, ServiceReply, VerifiedSession, filing_wire};
use fpline_claim::{
    DisclosureForm, Existence, FilingKey, FilingPeriod, FilingRespondent, FilingValueView,
    GuardedOutput, Label, Projected, QueryCut, Restriction, ViewContext, guard,
};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_envelope::{JsonValue, json};
use fpline_ratebase::{comparison::Workpaper, workpaper::WorkbookCell};
use std::collections::BTreeMap;

type Fields = BTreeMap<String, JsonValue>;
const VERB: &str = "ratebase.known_answer";
const LIMIT: usize = 768 * 1024;

fn selector<'a>(args: &'a Fields, key: &str) -> Option<&'a str> {
    args.get(key)?.as_str()
}

fn valid_selection(args: &Fields) -> bool {
    let required = |key| selector(args, key).is_some_and(|s| !s.is_empty() && s.trim() == s);
    args.contains_key("ka_id") != args.contains_key("id")
        && args.keys().all(|key| {
            matches!(
                key.as_str(),
                "ka_id"
                    | "id"
                    | "mapping_id"
                    | "workpaper_id"
                    | "history_id"
                    | "policy_id"
                    | "disclosure_use"
                    | "cut_unix_secs"
                    | "as_of"
                    | "allow_older_cut"
                    | "company_id"
                    | "comparison_digest"
                    | "oracle"
            )
        })
        && required("mapping_id")
        && required("workpaper_id")
        && (!args.contains_key("history_id") || required("history_id"))
        && required("policy_id")
        && (!args.contains_key("oracle")
            || matches!(selector(args, "oracle"), Some("nopr" | "final")))
        && (!args.contains_key("as_of") || required("as_of"))
        && (!args.contains_key("allow_older_cut")
            || matches!(args.get("allow_older_cut"), Some(JsonValue::Bool(_))))
        && (!args.contains_key("company_id")
            || selector(args, "company_id").is_some_and(|cid| {
                cid.strip_prefix('C').is_some_and(|digits| {
                    digits.len() == 6 && digits.bytes().all(|b| b.is_ascii_digit())
                })
            }))
        && (!args.contains_key("comparison_digest")
            || (required("as_of")
                && selector(args, "comparison_digest").is_some_and(|pin| {
                    pin.len() == 64
                        && pin
                            .bytes()
                            .all(|b| b.is_ascii_digit() || matches!(b, b'a'..=b'f'))
                })))
}

fn verdict(value: lin::RowComparisonVerdict) -> &'static str {
    match value {
        lin::RowComparisonVerdict::ExactTie => "exact_tie",
        lin::RowComparisonVerdict::Failed => "failed",
        lin::RowComparisonVerdict::Incomplete => "incomplete",
    }
}

fn cell(cell: &WorkbookCell) -> JsonValue {
    object([("sheet", text(cell.sheet())), ("cell", text(cell.a1()))])
}

fn issues(values: &[lin::LineageIssue]) -> JsonValue {
    use lin::LineageIssue::*;
    JsonValue::Array(
        values
            .iter()
            .map(|issue| {
                let source = |id: &fpline_claim::ScopeId| Some(("source", text(id.as_str())));
                let fact = |id: &fpline_claim::FilingFactId| Some(("fact_id", text(id.as_str())));
                let field = |operand| Some(("operand", text(lin_op_s(operand))));
                let (kind, detail) = match issue {
                    IdentityResolutionRequired => ("IdentityResolutionRequired", None),
                    MissingAuthority(id) => ("MissingAuthority", source(id)),
                    VintageUnspecified(id) => ("VintageUnspecified", source(id)),
                    AvailabilityLookahead(id) => ("AvailabilityLookahead", source(id)),
                    AuthorityPinMismatch(id) => ("AuthorityPinMismatch", source(id)),
                    MissingFact(id) => ("MissingFact", fact(id)),
                    FactIdentityMismatch(id) => ("FactIdentityMismatch", fact(id)),
                    SelectionMismatch(id) => ("SelectionMismatch", fact(id)),
                    ScopeMismatch(id) => ("ScopeMismatch", fact(id)),
                    CutMismatch(id) => ("CutMismatch", fact(id)),
                    HistoricalSelection(id) => ("HistoricalSelection", fact(id)),
                    WrongPeriod(id) => ("WrongPeriod", fact(id)),
                    WrongRespondent(id) => ("WrongRespondent", fact(id)),
                    WrongSourceForm(id) => ("WrongSourceForm", fact(id)),
                    ValueUnavailable(id) => ("ValueUnavailable", fact(id)),
                    UnknownAccuracy(id) => ("UnknownAccuracy", fact(id)),
                    UnitMismatch(id) => ("UnitMismatch", fact(id)),
                    ScaleMismatch(id) => ("ScaleMismatch", fact(id)),
                    DuplicateFact(id) => ("DuplicateFact", fact(id)),
                    MissingOperand(key) => ("MissingOperand", field(*key)),
                    UnsupportedTransform(key) => ("UnsupportedTransform", field(*key)),
                    ArithmeticRange(key) => ("ArithmeticRange", field(*key)),
                    Kahn(error) => ("Kahn", Some(("reason", text(error)))),
                };
                let mut fields = Fields::from([
                    ("issue".into(), text(kind)),
                    (
                        "refusal_code".into(),
                        issue.refusal_code().map_or(JsonValue::Null, number),
                    ),
                ]);
                if let Some((key, value)) = detail {
                    fields.insert(key.into(), value);
                }
                JsonValue::Object(fields)
            })
            .collect(),
    )
}

fn coordinate(key: &FilingKey) -> JsonValue {
    let period = match key.cell.period {
        FilingPeriod::Duration(span) => object([("duration", interval(span))]),
        FilingPeriod::Instant(at) => object([("instant", number(at.unix_seconds()))]),
    };
    let respondent = match &key.cell.respondent {
        FilingRespondent::Cid(id) => object([("cid", text(id.as_str()))]),
        FilingRespondent::Opid(id) => object([("opid", number(id))]),
    };
    object([
        ("respondent", respondent),
        ("form", filing_wire::form(&key.cell.form)),
        ("period", period),
        ("locator", filing_wire::locator(&key.cell.locator)),
        ("vintage", filing_wire::vintage(key.vintage)),
    ])
}

fn requirement(req: &lin::FactRequirement) -> JsonValue {
    object([
        ("fact_id", text(req.fact_id.as_str())),
        ("filing_id", text(req.filing_id.as_str())),
        ("key", coordinate(&req.key)),
        ("policy", policy(&req.policy)),
        ("parser", text(req.extraction.parser.as_str())),
        (
            "parser_version",
            text(req.extraction.parser_version.as_str()),
        ),
        ("source", text(req.source.as_str())),
        ("publication", availability(req.publication_time)),
        ("lexical_scale", number(req.lexical_scale)),
        ("source_scale", number(req.source_scale)),
        (
            "reporting_scale",
            req.reporting_scale.map_or(JsonValue::Null, number),
        ),
    ])
}

fn planned_step(step: &lin::Transform) -> JsonValue {
    use lin::Transform::*;
    let (kind, authority, parameter, fact) = match step {
        Scale { factor, authority } => ("scale", authority, Some(*factor), None),
        Correction { delta, authority } => ("correction", authority, Some(*delta), None),
        FinalRoeAdjustment { delta, authority } => {
            ("final_roe_adjustment", authority, Some(*delta), None)
        }
        Consolidate { fact, authority } => {
            ("consolidate", authority, None, Some(fact.fact_id.as_str()))
        }
    };
    object([
        ("kind", text(kind)),
        ("source", text(authority.as_str())),
        ("parameter", opt_rat(parameter)),
        ("added_fact", fact.map_or(JsonValue::Null, text)),
    ])
}

fn sha(value: &str) -> String {
    Digest::from_bytes(sha256_bytes(value.as_bytes())).to_hex()
}

// URI and locator are source-authored text. The numeric comparison grants
// neither permission to display them nor authority to interpret their text.
struct Evidence<'a, 'p> {
    context: &'a ViewContext<'p>,
    sender: &'a Label,
    quotes: BTreeMap<String, JsonValue>,
}

impl Evidence<'_, '_> {
    fn authority(&mut self, source: &lin::SourceAuthority) -> JsonValue {
        let admission = &source.admission;
        let rights = &admission.restrictions.rights;
        let mut usage = self.context.usage.clone();
        usage.form = DisclosureForm::FreeText;
        usage
            .sources
            .retain(|key, _| rights.sources().contains(key));
        let ctx = ViewContext {
            usage: &usage,
            ..*self.context
        };
        let digest = source.pin.rights_source();
        let label = Label::new([Restriction::Internal])
            .and_then(|label| label.join(self.sender)?.join(&admission.restrictions.label));
        let visible = label.is_ok_and(|label| {
            matches!(
                guard(
                    Some(GuardedOutput {
                        world: ctx.viewer.world(),
                        label: &label,
                        rights,
                        existence: &Existence::ContentOnly,
                        digest,
                    }),
                    &ctx,
                    || ()
                ),
                Ok(Projected::Visible(()))
            )
        });
        let mut quote = |role: &str, value: &str| {
            if !visible {
                return JsonValue::Null;
            }
            let hash = sha(value);
            let id = format!("{digest}:{role}:{hash}");
            self.quotes.entry(id.clone()).or_insert_with(|| {
                object([
                    ("source_ref", text(&id)),
                    ("lane", text(format!("label.{}", digest))),
                    ("sha256", text(hash)),
                    ("text", text(value)),
                ])
            });
            text(id)
        };
        object([
            ("source", text(digest)),
            (
                "kind",
                text(match &source.pin {
                    lin::SourcePin::Raw(_) => "raw",
                    lin::SourcePin::Artifact(_) => "artifact",
                }),
            ),
            ("sequence", number(admission.sequence)),
            ("witness", text(admission.witness)),
            (
                "available_to_decider",
                availability(admission.available_to_decider),
            ),
            ("uri_ref", quote("uri", &source.uri)),
            ("locator_ref", quote("locator", &source.locator)),
        ])
    }

    fn fact(&mut self, raw: &lin::RawFactWitness) -> JsonValue {
        let selection = raw.selection();
        let fact = selection.fact();
        let value = match fact.value() {
            FilingValueView::Text(_) => JsonValue::Null,
            value => filing_wire::filing_value(value),
        };
        object([
            ("fact_id", text(fact.id().as_str())),
            ("filing_id", text(fact.filing_id().as_str())),
            ("filing_act", text(fact.filing_act())),
            ("key", coordinate(fact.key())),
            ("reporting_scope", text(fact.reporting_scope().as_str())),
            ("publication", availability(fact.publication_time())),
            ("value", value),
            ("parser", text(fact.extraction().parser.as_str())),
            (
                "parser_version",
                text(fact.extraction().parser_version.as_str()),
            ),
            ("source_sha256", text(fact.source_sha256().to_hex())),
            ("raw_token_sha256", text(sha(fact.raw_token()))),
            ("selection_digest", text(selection.selection_digest())),
            ("policy", policy(selection.policy())),
            ("admission_witness", text(selection.admission_witness())),
            (
                "order_witness",
                selection.order_witness().map_or(JsonValue::Null, text),
            ),
            (
                "material_source_sha256s",
                JsonValue::Array(
                    selection
                        .material_source_sha256s()
                        .iter()
                        .map(|source| text(source.to_hex()))
                        .collect(),
                ),
            ),
            (
                "revision_witnesses",
                JsonValue::Array(selection.revision_witnesses().iter().map(text).collect()),
            ),
            ("authority", self.authority(raw.source())),
        ])
    }

    fn operand(&mut self, field: lin::Operand, ledger: &lin::OperandLedger) -> JsonValue {
        let expected = ledger.expected();
        let required =
            std::iter::once(&expected.initial).chain(expected.transforms.iter().filter_map(|t| {
                if let lin::Transform::Consolidate { fact, .. } = t {
                    Some(fact)
                } else {
                    None
                }
            }));
        let steps = ledger
            .steps()
            .iter()
            .map(|step| {
                object([
                    (
                        "kind",
                        text(match step.kind() {
                            lin::TransformKind::Scale => "scale",
                            lin::TransformKind::Correction => "correction",
                            lin::TransformKind::FinalRoeAdjustment => "final_roe_adjustment",
                            lin::TransformKind::Consolidate => "consolidate",
                        }),
                    ),
                    ("before", opt_rat(Some(step.before()))),
                    ("after", opt_rat(Some(step.after()))),
                    ("parameter", opt_rat(Some(step.parameter()))),
                    (
                        "added_fact",
                        step.added_fact()
                            .map_or(JsonValue::Null, |id| text(id.as_str())),
                    ),
                    ("authority", self.authority(step.authority())),
                ])
            })
            .collect();
        object([
            (
                "unit",
                text(match field {
                    lin::Operand::BaseCost | lin::Operand::EndCost => "USD",
                    lin::Operand::BaseBarrelMiles | lin::Operand::EndBarrelMiles => "bbl-mi",
                }),
            ),
            ("amount", opt_rat(ledger.amount())),
            ("issues", issues(ledger.issues())),
            (
                "required_facts",
                JsonValue::Array(required.map(requirement).collect()),
            ),
            (
                "facts",
                JsonValue::Array(ledger.facts().iter().map(|raw| self.fact(raw)).collect()),
            ),
            (
                "planned_steps",
                JsonValue::Array(expected.transforms.iter().map(planned_step).collect()),
            ),
            ("steps", JsonValue::Array(steps)),
        ])
    }

    fn filer(&mut self, row: &lin::FilerLedger) -> JsonValue {
        object([
            ("cid", text(row.cid())),
            ("issues", issues(row.issues())),
            (
                "disposition",
                text(match row.disposition() {
                    lin::FilerDisposition::Eligible => "eligible",
                    lin::FilerDisposition::Excluded => "excluded",
                    lin::FilerDisposition::Incomplete => "incomplete",
                }),
            ),
            (
                "authority",
                row.disposition_authority()
                    .map_or(JsonValue::Null, |a| self.authority(a)),
            ),
            (
                "exclusion_reason",
                row.exclusion_reason()
                    .map_or(JsonValue::Null, |s| text(s.as_str())),
            ),
            (
                "operands",
                JsonValue::Object(
                    row.operands()
                        .iter()
                        .map(|(&k, operand)| (lin_op_s(k).into(), self.operand(k, operand)))
                        .collect(),
                ),
            ),
        ])
    }
}

fn mismatch(value: &lin::RowMismatch) -> JsonValue {
    use lin::RowMismatch as M;
    let member = |kind: &str, cid: &str| object([("kind", text(kind)), ("cid", text(cid))]);
    let amounts = |kind: &str, observed, expected| {
        object([
            ("kind", text(kind)),
            ("observed", opt_rat(Some(observed))),
            ("expected", opt_rat(Some(expected))),
        ])
    };
    match value {
        M::MissingCid(cid) => member("missing_cid", cid),
        M::UnexpectedCid(cid) => member("unexpected_cid", cid),
        M::Disposition(cid) => member("disposition", cid),
        M::MissingRetainedCid(cid) => member("missing_retained_cid", cid),
        M::UnexpectedRetainedCid(cid) => member("unexpected_retained_cid", cid),
        M::Operand {
            cid,
            operand,
            observed,
            expected,
            residual,
        } => object([
            ("kind", text("operand")),
            ("cid", text(cid)),
            ("operand", text(lin_op_s(*operand))),
            ("observed", opt_rat(Some(*observed))),
            ("expected", opt_rat(Some(*expected))),
            ("residual", opt_rat(*residual)),
        ]),
        M::BaseWeight {
            cid,
            observed,
            expected,
        } => object([
            ("kind", text("base_weight")),
            ("cid", text(cid)),
            ("observed", opt_rat(Some(*observed))),
            ("expected", opt_rat(Some(*expected))),
            ("residual", opt_rat(observed.checked_sub(*expected).ok())),
        ]),
        M::PpiBase { observed, expected } => amounts("ppi_base", *observed, *expected),
        M::PpiEnd { observed, expected } => amounts("ppi_end", *observed, *expected),
        M::Period => object([("kind", text("period"))]),
        M::Basis => object([("kind", text("basis"))]),
        M::PpiSeries => object([("kind", text("ppi_series"))]),
        M::Quantiles => object([("kind", text("quantiles"))]),
        M::Display => object([("kind", text("display"))]),
        M::NumericRange => object([("kind", text("numeric_range"))]),
    }
}

fn comparison_row(row: &lin::FilerComparison) -> JsonValue {
    let operands = row
        .operands()
        .iter()
        .map(|(&field, value)| {
            (
                lin_op_s(field).to_owned(),
                object([
                    ("cell", cell(value.cell())),
                    ("expected", opt_rat(Some(value.expected()))),
                    ("observed", opt_rat(value.observed())),
                    ("residual", opt_rat(value.residual())),
                    ("exact", JsonValue::Bool(value.exact())),
                ]),
            )
        })
        .collect();
    object([
        ("cid", text(row.cid())),
        ("verdict", text(verdict(row.verdict()))),
        (
            "cid_cell",
            row.workbook_cid_cell().map_or(JsonValue::Null, cell),
        ),
        ("operands", JsonValue::Object(operands)),
    ])
}

fn cohort(view: &lin::ReconstructionView) -> JsonValue {
    let Some(receipt) = view.kahn() else {
        return JsonValue::Null;
    };
    let stats = receipt.statistics();
    object([
        ("eligible_count", number(receipt.eligible_count())),
        ("retained_count", number(receipt.retained_count())),
        (
            "eligible_cids",
            JsonValue::Array(receipt.rows().iter().map(|r| text(r.row().cid())).collect()),
        ),
        (
            "retained_cids",
            JsonValue::Array(
                receipt
                    .rows()
                    .iter()
                    .filter(|r| r.retained())
                    .map(|r| text(r.row().cid()))
                    .collect(),
            ),
        ),
        ("full_median", number(stats.full_median.get())),
        ("trimmed_mean", number(stats.trimmed_mean.get())),
        (
            "weighted_trimmed_mean",
            number(stats.weighted_trimmed_mean.get()),
        ),
        ("kahn_receipt_digest", text(receipt.digest())),
    ])
}

impl ServiceNode {
    pub(crate) fn run_lineage_known_answer(
        &self,
        s: &VerifiedSession,
        args: &Fields,
        verb: &str,
    ) -> ServiceReply {
        if !valid_selection(args) {
            return self.w_usage(s, "CELL-SCR", verb, "InvalidLineageSelection",
                "KA-RB-01R requires one filing plan, workpaper and disclosure policy. Pin a comparison digest only with its anchor.");
        }
        if let Some(anchor) = selector(args, "as_of")
            && self.latest_anchor_id.as_deref() != Some(anchor)
            && args.get("allow_older_cut") != Some(&JsonValue::Bool(true))
        {
            return self.w_usage(
                s,
                "CELL-SCR",
                verb,
                "OlderLineageCut",
                "Specify --allow-older-cut to review a historical comparison.",
            );
        }
        self.run_lineage_kahn_inner(s, args, verb)
            .unwrap_or_else(|reply| reply)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn lineage_review(
        &self,
        s: &VerifiedSession,
        args: &Fields,
        mut data: Fields,
        cmp: &lin::LineageComparisonView,
        accession: &str,
        decision: &QueryCut,
        context: &ViewContext<'_>,
        sender: &Label,
    ) -> Result<ServiceReply, ServiceReply> {
        // Test the requested identities only after the joint projection. The
        // request cannot turn a synthetic or unrelated accession into an oracle.
        let oracle = if accession == Workpaper::Nopr.accession() {
            Some("nopr")
        } else if accession == Workpaper::Final.accession() {
            Some("final")
        } else {
            None
        };
        let pinned = selector(args, "comparison_digest");
        if selector(args, "oracle").is_some_and(|name| Some(name) != oracle)
            || pinned.is_some_and(|pin| pin != cmp.digest().to_hex())
        {
            return Err(self.w_code(
                s,
                "CELL-SCR",
                VERB,
                Some(270),
                "LineageComparisonMismatch",
                "The selected workpaper or comparison differs from the requested identity.",
            ));
        }
        let view = cmp.reconstruction();
        let selected = selector(args, "company_id");
        let mut rows = Vec::new();
        let too_large =
            || {
                self.w_code(s, "CELL-SCR", VERB, Some(270), "LineageViewTooLarge",
            "Lineage evidence exceeds the response bound. Select one CID for a narrower view.")
            };
        let mut remaining = LIMIT;
        for row in cmp
            .rows()
            .iter()
            .filter(|row| selected.is_none_or(|id| row.cid() == id))
        {
            let item = comparison_row(row);
            let size = json::encode(&item).map_err(|_| too_large())?.len();
            remaining = remaining.checked_sub(size).ok_or_else(&too_large)?;
            rows.push(item);
        }
        if let Some(cid) = selected {
            if rows.is_empty() {
                return Err(self.w_code(
                    s,
                    "CELL-SCR",
                    VERB,
                    Some(270),
                    "LineageMemberUnavailable",
                    "The CID is absent from the comparison.",
                ));
            }
            let mut details = Evidence {
                context,
                sender,
                quotes: BTreeMap::new(),
            };
            // A workbook-only CID has a comparison row but no filing ledger.
            let ledger = view.rows().iter().find(|row| row.cid() == cid);
            data.insert(
                "filer".into(),
                ledger.map_or(JsonValue::Null, |row| details.filer(row)),
            );
            data.insert(
                "untrusted".into(),
                JsonValue::Array(details.quotes.into_values().collect()),
            );
        }
        let differential = cmp.differential().map_or(JsonValue::Null, |d| {
            object([
                ("observed_pp", number(d.observed().get())),
                ("expected_pp", number(d.expected().get())),
                ("residual_pp", number(d.residual().get())),
                ("observed_hundredths", number(d.observed_display().value)),
                ("expected_hundredths", number(d.expected_display().value)),
            ])
        });
        let arithmetic = verdict(cmp.arithmetic_verdict());
        data.extend([
            ("ka_id".to_owned(), text("KA-RB-01R")),
            ("accession".into(), text(accession)),
            ("oracle".into(), oracle.map_or(JsonValue::Null, text)),
            (
                "status".into(),
                text(if arithmetic == "failed" {
                    "failed"
                } else {
                    "incomplete"
                }),
            ),
            ("known_answer_qualified".into(), JsonValue::Bool(false)),
            (
                "source_association".into(),
                text("admitted_filing_plan_and_workpaper"),
            ),
            ("cut".into(), cut(decision)),
            ("comparison_digest".into(), text(cmp.digest())),
            (
                "comparison_pin_checked".into(),
                JsonValue::Bool(pinned.is_some()),
            ),
            (
                "workpaper_sha256".into(),
                text(cmp.workpaper().source_sha256.to_hex()),
            ),
            (
                "workpaper_digest".into(),
                text(cmp.workpaper().content_digest),
            ),
            ("reconstruction_digest".into(), text(view.digest())),
            ("arithmetic_verdict".into(), text(arithmetic)),
            ("row_count".into(), number(cmp.rows().len())),
            ("returned_rows".into(), number(rows.len())),
            ("rows".into(), JsonValue::Array(rows)),
            ("cohort".into(), cohort(view)),
            ("mismatch_count".into(), number(cmp.mismatches().len())),
            (
                "mismatches".into(),
                JsonValue::Array(cmp.mismatches().iter().map(mismatch).collect()),
            ),
            ("issues".into(), issues(view.issues())),
            ("differential".into(), differential),
        ]);
        if !json::encode_object(&data).is_ok_and(|bytes| bytes.len() <= LIMIT) {
            return Err(too_large());
        }
        Ok(self.reply_ok(VERB, Some(decision.anchor().as_str().to_owned()), data,
            format!("KA-RB-01R {accession} arithmetic {arithmetic}, {} comparison rows. Independent filing qualification remains incomplete.", cmp.rows().len())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fpline_units::Rational;

    #[test]
    fn a_weight_mismatch_keeps_both_exact_operands_and_the_cid() {
        let row = mismatch(&lin::RowMismatch::BaseWeight {
            cid: "C000123".into(),
            observed: Rational::new(5, 3).unwrap(),
            expected: Rational::from_integer(2),
        });
        assert_eq!(
            row,
            object([
                ("kind", text("base_weight")),
                ("cid", text("C000123")),
                ("observed", text("5/3")),
                ("expected", text("2")),
                ("residual", text("-1/3"))
            ])
        );
    }

    #[test]
    fn lineage_selectors_never_accept_caller_operands_or_ambiguous_pins() {
        let args = Fields::from([
            ("ka_id".into(), text("KA-RB-01R")),
            ("workpaper_id".into(), text("wp")),
            ("mapping_id".into(), text("plan")),
            ("policy_id".into(), text("reader")),
        ]);
        assert!(valid_selection(&args));
        let mut with_history = args.clone();
        with_history.insert("history_id".into(), text("admitted-filers"));
        assert!(valid_selection(&with_history));
        for (key, value) in [
            ("history_id", JsonValue::Null),
            ("history_id", text("")),
            ("id", text("KA-RB-01R")),
            ("plan_pin", text("0".repeat(64))),
            ("index_year", number(2024)),
            ("company_id", text("C")),
            ("company_id", text("101")),
            ("report_year", number(2019)),
            ("mapping_id", JsonValue::Null),
            ("base_cost", number(100)),
            ("oracle", text("near")),
            ("comparison_digest", text("a".repeat(64))),
        ] {
            let mut bad = args.clone();
            bad.insert(key.into(), value);
            assert!(!valid_selection(&bad), "{key}");
        }
    }
}
