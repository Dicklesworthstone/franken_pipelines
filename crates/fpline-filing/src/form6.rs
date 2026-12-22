//! Page 700 of an annual Form 6, read against the taxonomy FERC published for its year.
//!
//! Each published taxonomy has one reviewed map and one document list under
//! `registries/ferc_xbrl_concepts`. The documents themselves are the caller's
//! files. `scripts/form6_concept_map.py` writes both registry files.
use crate::extract::{ExtractionRequest, extract_xbrl};
use crate::ingest_codec::{DecodedXbrlIngest, XbrlIngestError};
use crate::mapping::ConceptMap;
use fpline_claim::FilingForm;
use fpline_time::CivilDate;
use fpline_xbrl::sha256::sha256_bytes;
use fpline_xbrl::taxonomy::{PinnedTaxonomyPackage, TaxonomyLimits, TaxonomySet};
use fpline_xbrl::taxonomy_files::DocumentList;
use fpline_xbrl::xbrl::{PeriodDate, PeriodDateKind, XbrlPeriod};
use std::collections::BTreeMap;

/// The scheme FERC's filers give for their company identifier.
const ENTITY_SCHEME: &str = "http://www.ferc.gov/CID";

/// Map and document list of each published taxonomy.
const TAXONOMIES: [(&str, &str); 4] = [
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

fn refused(code: u16, title: &'static str, message: String) -> XbrlIngestError {
    XbrlIngestError {
        code: Some(code),
        title,
        message,
        is_usage: code == 201,
    }
}

/// Page 700 for one report year.
pub struct Page700 {
    map: ConceptMap,
    documents: DocumentList,
    report_year: i32,
}

impl Page700 {
    pub fn for_year(report_year: i32) -> Result<Self, XbrlIngestError> {
        let year_end = CivilDate::new(report_year, 12, 31)
            .map_err(|e| refused(201, "InvalidReportYear", e.to_string()))?;
        for (map, documents) in TAXONOMIES {
            let map = ConceptMap::load(map, sha256_bytes(map.as_bytes()))
                .map_err(|e| refused(e.refusal_code(), "InvalidConceptMap", e.to_string()))?;
            if map.applies_on(year_end) {
                let documents = DocumentList::parse(documents)
                    .map_err(|e| refused(242, "InvalidTaxonomy", e.to_string()))?;
                return Ok(Self {
                    map,
                    documents,
                    report_year,
                });
            }
        }
        Err(refused(
            201,
            "NoTaxonomyForYear",
            format!("no reviewed Page 700 map covers Form 6 filings for {report_year}"),
        ))
    }

    /// The version in the published taxonomy's address, such as `2025-04-01`.
    pub fn taxonomy_version(&self) -> &str {
        &self.map.pin().version
    }

    /// Reads the report year's column for `company`. `files` holds the
    /// taxonomy's documents under any names, with or without other files.
    pub fn read<'a>(
        self,
        filing: &'a str,
        filing_sha256: [u8; 32],
        company: &str,
        files: &[Vec<u8>],
        require_complete: bool,
    ) -> Result<DecodedXbrlIngest<'a>, XbrlIngestError> {
        let resources = self
            .documents
            .find(files)
            .map_err(|e| refused(242, "TaxonomyIncomplete", e.to_string()))?;
        let pin = self.map.pin();
        let package = PinnedTaxonomyPackage {
            package_id: &pin.package_id,
            version: &pin.version,
            entrypoint: &pin.entrypoint,
            resources: &resources,
            package_sha256: pin.package_sha256,
        };
        let taxonomy = TaxonomySet::load(&[package], TaxonomyLimits::default())
            .map_err(|e| refused(242, "InvalidTaxonomy", e.to_string()))?;
        let year = self.report_year;
        let effective_on = CivilDate::new(year, 12, 31)
            .map_err(|e| refused(201, "InvalidReportYear", e.to_string()))?;
        let date = |month_day: &str| PeriodDate {
            lexical: format!("{year:04}-{month_day}"),
            kind: PeriodDateKind::Date,
        };
        let request = ExtractionRequest {
            form: FilingForm::Form6,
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
        let batch = extract_xbrl(
            filing.as_bytes(),
            filing_sha256,
            &taxonomy,
            &self.map,
            &request,
        )
        .map_err(|e| XbrlIngestError {
            code: e.refusal_code(),
            title: "XbrlExtractionRefused",
            message: e.to_string(),
            is_usage: false,
        })?;
        drop(taxonomy);
        if require_complete {
            batch
                .require_complete()
                .map_err(|e| refused(e.refusal_code, "XbrlIncomplete", e.to_string()))?;
        }
        Ok(DecodedXbrlIngest {
            cmap: self.map,
            batch,
            entity_identifier: company.to_owned(),
            form_kind: "FORM-6",
            report_year: year.unsigned_abs(),
        })
    }
}
