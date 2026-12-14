/// Additional Page 520 operands inherit the census release, original
/// occurrence proof, filing permissions and vintage. They never become
/// operands of the independent four-line KA-RB-04 comparison.
use super::*;
use fpline_ratebase::census::{CensusKey, FiledDth};
use fpline_ratebase::retention::{FiledRetention, RetentionError, RetentionInput, reported_dth};

#[derive(Default)]
pub(crate) struct Supplements {
    pub inputs: BTreeMap<CensusKey, RetentionInput>,
    pub locators: BTreeMap<CensusKey, BTreeMap<String, JsonValue>>,
    pub periods: BTreeMap<CensusKey, fpline_time::TimeInterval>,
    pub energy_basis: Option<fpline_units::BasisRow>,
    pub tracker_sources: BTreeMap<CensusKey, JsonValue>,
    pub tracker_projections: BTreeMap<CensusKey, JsonValue>,
    pub true_up_coverage: BTreeMap<CensusKey, fpline_ratebase::retention::comparison::TrueUpCoverage>,
    pub true_up_sources: BTreeMap<CensusKey, JsonValue>,
    pub tariff_slices: BTreeMap<CensusKey, JsonValue>,
    pub comparison_forms: BTreeMap<CensusKey, fpline_ratebase::retention::comparison::ComparisonForm>,
    pub error: Option<RetentionError>,
    pub e104: Vec<fpline_ratebase::retention::e104::Expected>,
}

impl Supplements {
    pub(super) fn collect(
        &mut self,
        row: &census_inputs::CensusFiling,
        concepts: &census_inputs::RetentionConcepts,
        selections: [Option<FilingSelection>; 3],
        lauf: Option<&FilingSelection>,
        state: &crate::filing_store::FilingConsumerState,
        basis: &fpline_units::BasisRow,
    ) -> Option<()> {
        let ids = row.retention.as_ref()?;
        let mut amounts = [FiledDth::Absent; 3];
        let mut sources = BTreeMap::new();
        let mut cite = |role: &str, selected: &FilingSelection| -> Option<()> {
            let fact = selected.fact();
            let provenance = &state.facts.get(fact.id())?.provenance;
            let point = provenance.get("coordinate")?;
            sources.insert(
                role.to_owned(),
                JsonValue::Object(BTreeMap::from([
                    ("fact_id".into(), JsonValue::string(fact.id().as_str())),
                    (
                        "issuer_vintage".into(),
                        crate::filing_wire::vintage(fact.key().vintage),
                    ),
                    ("basis_id".into(), JsonValue::string(basis.id().as_str())),
                    (
                        "line".into(),
                        provenance.get("address")?.get("line")?.clone(),
                    ),
                    ("context".into(), point.get("context")?.clone()),
                    ("byte_range".into(), point.get("byte_range")?.clone()),
                    ("element_path".into(), point.get("element_path")?.clone()),
                    (
                        "document_sha256".into(),
                        point.get("document_sha256")?.clone(),
                    ),
                    (
                        "parser".into(),
                        JsonValue::string(fact.extraction().parser.as_str()),
                    ),
                    (
                        "parser_version".into(),
                        JsonValue::string(fact.extraction().parser_version.as_str()),
                    ),
                ])),
            );
            Some(())
        };
        if let Some(value) = lauf {
            cite("lauf_32", value)?;
        }
        for (index, selection) in selections.iter().enumerate() {
            if selection.as_ref().map(|s| s.fact().id()) != ids[index].as_ref() {
                return None;
            }
            let Some(value) = selection else {
                continue;
            };
            let fact = value.fact();
            if fact.source_sha256() != row.source
                || fact.filing_id() != &row.filing_id
                || fact.publication_time() != AvailabilityTime::at(row.published)
                || state
                    .facts
                    .get(fact.id())?
                    .provenance
                    .get("address")?
                    .get("line")?
                    .as_str()?
                    != concepts[index].0
            {
                return None;
            }
            cite(census_inputs::RETENTION_ROLES[index], value)?;
            match reported_dth(fact, basis) {
                Ok(amount) => amounts[index] = amount,
                Err(error) => {
                    self.error.get_or_insert(error);
                }
            }
        }
        let [fuel_used, retained_fuel, retained_lauf] = amounts;
        self.locators.insert(row.key.clone(), sources);
        self.inputs.insert(
            row.key.clone(),
            RetentionInput {
                filing_id: row.filing_id.clone(),
                source: row.source,
                published: row.published,
                filed: FiledRetention {
                    fuel_used,
                    retained_fuel,
                    retained_lauf,
                },
                // A filing manifest does not attest an effective tariff clause.
                tariff: None,
            },
        );
        Some(())
    }
}
