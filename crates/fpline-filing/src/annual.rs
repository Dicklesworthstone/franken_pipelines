//! One schedule of an annual FERC form, read against the taxonomy FERC published
//! for its year: Page 700 of Form 6 (oil) or Page 520 of Form 2 (gas).
//!
//! Each published taxonomy has one reviewed map and one document list under
//! `registries/ferc_xbrl_concepts`. The documents themselves are the caller's
//! files. `scripts/ferc_concept_map.py` writes both registry files.
use crate::extract::{ExtractedFact, ExtractionBatch, ExtractionRequest, extract_xbrl};
use crate::ingest_codec::{DecodedXbrlIngest, XbrlIngestError, dbf_form_kind_label};
use crate::mapping::{ConceptMap, DimensionMatch, MappingRule};
use fpline_claim::FilingForm;
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PinnedResource, PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet};
use fpline_xbrl::taxonomy_files::DocumentList;
use fpline_xbrl::xbrl::{ContextMember, PeriodDate, PeriodDateKind, XbrlPeriod};
use std::collections::BTreeMap;

/// The scheme FERC's filers give for their company identifier.
const ENTITY_SCHEME: &str = "http://www.ferc.gov/CID";

/// Map and document list of each published taxonomy.
const FORM_6: [(&str, &str); 4] = [
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2022-01-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form6-2022-01-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2023-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form6-2023-04-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2024-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form6-2024-04-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form6-p700-2025-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form6-2025-04-01.sha256"),
    ),
];
const FORM_2: [(&str, &str); 4] = [
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form2-p520-2022-01-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form2-2022-01-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form2-p520-2023-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form2-2023-04-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form2-p520-2024-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form2-2024-04-01.sha256"),
    ),
    (
        include_str!("../../../registries/ferc_xbrl_concepts/form2-p520-2025-04-01.toml"),
        include_str!("../../../registries/ferc_xbrl_concepts/form2-2025-04-01.sha256"),
    ),
];

fn refused(code: u16, title: &'static str, message: String) -> XbrlIngestError {
    XbrlIngestError {
        code: Some(code),
        title,
        message,
        is_usage: code == 201,
    }
}

/// The form whose taxonomy the filing refers to. This only chooses a map to
/// read with; the reader checks the reference itself against that map's pin.
fn form_of(filing: &str) -> Option<FilingForm> {
    let (_, name) = filing.split_once("/taxonomy/form")?;
    match name.split_once('/')?.0 {
        "2" => Some(FilingForm::Form2),
        "6" => Some(FilingForm::Form6),
        _ => None,
    }
}

/// The reviewed schedule of one form for one report year.
pub struct AnnualSchedule {
    form: FilingForm,
    map: ConceptMap,
    documents: DocumentList,
    report_year: i32,
}

impl AnnualSchedule {
    /// The schedule to read from this filing.
    pub fn for_filing(filing: &str, report_year: i32) -> Result<Self, XbrlIngestError> {
        let form = form_of(filing).ok_or_else(|| {
            refused(
                201,
                "UnsupportedForm",
                "this filing does not refer to FERC's Form 6 or Form 2 taxonomy".to_owned(),
            )
        })?;
        Self::for_year(form, report_year)
    }

    pub fn for_year(form: FilingForm, report_year: i32) -> Result<Self, XbrlIngestError> {
        let year_end = CivilDate::new(report_year, 12, 31)
            .map_err(|e| refused(201, "InvalidReportYear", e.to_string()))?;
        let published: &[(&str, &str)] = match form {
            FilingForm::Form6 => &FORM_6,
            FilingForm::Form2 => &FORM_2,
            _ => &[],
        };
        for (map, documents) in published {
            let map = ConceptMap::load(map, sha256_bytes(map.as_bytes()))
                .map_err(|e| refused(e.refusal_code(), "InvalidConceptMap", e.to_string()))?;
            if map.applies_on(year_end) {
                let documents = DocumentList::parse(documents)
                    .map_err(|e| refused(242, "InvalidTaxonomy", e.to_string()))?;
                return Ok(Self {
                    form,
                    map,
                    documents,
                    report_year,
                });
            }
        }
        Err(refused(
            201,
            "NoTaxonomyForYear",
            format!(
                "no reviewed map covers {} filings for {report_year}",
                dbf_form_kind_label(&form)
            ),
        ))
    }

    /// Where an operator keeps the taxonomy, such as `form6-2025-04-01`.
    pub fn taxonomy_name(&self) -> String {
        let form = if self.form == FilingForm::Form2 {
            "form2"
        } else {
            "form6"
        };
        format!("{form}-{}", self.map.pin().version)
    }

    /// The taxonomy's documents, taken from `files` by SHA-256. The names of the
    /// files do not matter, and files that are not listed are ignored.
    pub fn documents<'a>(
        &'a self,
        files: &'a [Vec<u8>],
    ) -> Result<Vec<PinnedResource<'a>>, XbrlIngestError> {
        self.documents
            .find(files)
            .map_err(|e| refused(242, "TaxonomyIncomplete", e.to_string()))
    }

    /// One loaded taxonomy reads any number of that year's filings.
    pub fn taxonomy<'a>(
        &'a self,
        documents: &'a [PinnedResource<'a>],
    ) -> Result<TaxonomySet<'a>, XbrlIngestError> {
        let pin = self.map.pin();
        let package = PinnedTaxonomyPackage {
            package_id: &pin.package_id,
            version: &pin.version,
            entrypoint: &pin.entrypoint,
            resources: documents,
            package_sha256: pin.package_sha256,
        };
        TaxonomySet::load(&[package], TaxonomyLimits::default())
            .map_err(|e| refused(242, "InvalidTaxonomy", e.to_string()))
    }

    /// Reads the report year's column for `company`.
    pub fn read<'a>(
        &self,
        taxonomy: &TaxonomySet<'_>,
        filing: &'a str,
        filing_sha256: [u8; 32],
        company: &str,
        require_complete: bool,
    ) -> Result<DecodedXbrlIngest<'a>, XbrlIngestError> {
        let year = self.report_year;
        let batch = self.column(taxonomy, filing, filing_sha256, company, year)?;
        if require_complete {
            batch
                .require_complete()
                .map_err(|e| refused(e.refusal_code, "XbrlIncomplete", e.to_string()))?;
        }
        Ok(DecodedXbrlIngest {
            cmap: self.map.clone(),
            batch,
            entity_identifier: company.to_owned(),
            form_kind: dbf_form_kind_label(&self.form),
            report_year: year.unsigned_abs(),
        })
    }

    /// Reads the column that repeats the year before, where a company may give
    /// other figures than it filed for that year. Page 700 has one, Page 520 does not.
    pub fn read_year_before<'a>(
        &self,
        taxonomy: &TaxonomySet<'_>,
        filing: &'a str,
        filing_sha256: [u8; 32],
        company: &str,
    ) -> Result<Option<ExtractionBatch<'a>>, XbrlIngestError> {
        if self.form != FilingForm::Form6 {
            return Ok(None);
        }
        let year = self.report_year - 1;
        self.column(taxonomy, filing, filing_sha256, company, year)
            .map(Some)
    }

    /// The amounts this filing gives for one calendar year. Its taxonomy and map
    /// are always those of the report year.
    fn column<'a>(
        &self,
        taxonomy: &TaxonomySet<'_>,
        filing: &'a str,
        filing_sha256: [u8; 32],
        company: &str,
        year: i32,
    ) -> Result<ExtractionBatch<'a>, XbrlIngestError> {
        let effective_on = CivilDate::new(self.report_year, 12, 31)
            .map_err(|e| refused(201, "InvalidReportYear", e.to_string()))?;
        let date = |month_day: &str| PeriodDate {
            lexical: format!("{year:04}-{month_day}"),
            kind: PeriodDateKind::Date,
        };
        let request = ExtractionRequest {
            form: self.form.clone(),
            entity_scheme: ENTITY_SCHEME.to_owned(),
            entity_identifier: company.to_owned(),
            effective_on,
            periods: BTreeMap::from([
                (
                    "annual_duration".to_owned(),
                    XbrlPeriod::Duration {
                        start: date("01-01"),
                        end: date("12-31"),
                    },
                ),
                (
                    "year_end_instant".to_owned(),
                    XbrlPeriod::Instant(date("12-31")),
                ),
            ]),
        };
        extract_xbrl(
            filing.as_bytes(),
            filing_sha256,
            taxonomy,
            &self.map,
            &request,
        )
        .map_err(|e| XbrlIngestError {
            code: e.refusal_code(),
            title: "XbrlExtractionRefused",
            message: e.to_string(),
            is_usage: false,
        })
    }
}

/// What the filer typed for each dimension that `rule` leaves open, by axis name:
/// for Page 520, the pipeline system an amount belongs to.
pub fn typed_members<'b>(
    batch: &'b ExtractionBatch<'_>,
    rule: &'b MappingRule,
    fact: &ExtractedFact,
) -> BTreeMap<&'b str, &'b str> {
    let context = &batch.document().contexts[fact.context_index()];
    let members = [&context.segment, &context.scenario]
        .into_iter()
        .flatten()
        .flat_map(|container| &container.members);
    members
        .filter_map(|member| match member {
            ContextMember::Typed {
                dimension,
                fragment,
                ..
            } => rule
                .dimensions()
                .iter()
                .find(|open| {
                    open.axis == *dimension
                        && matches!(open.value, DimensionMatch::Typed { text: None, .. })
                })
                .map(|open| {
                    // Indentation around the name isn't part of it. Sierrita's two 2021
                    // filings name one system and differ only in that.
                    let name = fragment.text.trim_matches([' ', '\t', '\r', '\n']);
                    (open.axis.local.as_str(), name)
                }),
            _ => None,
        })
        .collect()
}
