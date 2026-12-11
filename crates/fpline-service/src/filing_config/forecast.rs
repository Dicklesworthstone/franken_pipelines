//! Strict source-only declarations for the shipped Page 700 forecast verifier.
use super::*;
use fpline_claim::{FilingExtraction, SourceSha256};
use fpline_filing::mapping::MemberRole;
use crate::forecast_filing::FilingForecastSource;

pub(super) fn load(value: &JsonValue, readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<Vec<FilingForecastSource>> {
    let mut sources = Vec::new();
    for row in array(value, MAX_READERS)? {
        keys(row, &["reader", "question_id", "source_locator", "respondent_id",
            "target_start_unix_secs", "target_end_unix_secs", "parser", "mapping_sha256",
            "column", "member_role"])?;
        let reader = readers.get(&id(get(row, "reader")?)?)
            .ok_or_else(|| bad("forecast filing source references an unconfigured reader"))?;
        let parser = get(row, "parser")?;
        keys(parser, &["parser", "parser_version"])?;
        let source = FilingForecastSource {
            scope: reader.scope.clone(), question_id: text(get(row, "question_id")?)?.into(),
            source_locator: text(get(row, "source_locator")?)?.into(),
            respondent_id: id(get(row, "respondent_id")?)?,
            target_start_unix_secs: integer(get(row, "target_start_unix_secs")?)?,
            target_end_unix_secs: integer(get(row, "target_end_unix_secs")?)?,
            parser: FilingExtraction { parser: id(get(parser, "parser")?)?,
                parser_version: id(get(parser, "parser_version")?)? },
            mapping_sha256: SourceSha256::parse_hex(text(get(row, "mapping_sha256")?)?)
                .map_err(|_| bad("forecast filing mapping requires a canonical SHA-256 digest"))?,
            column: text(get(row, "column")?)?.into(),
            member_role: match text(get(row, "member_role")?)? {
                "reported" => MemberRole::Reported, "total" => MemberRole::Total,
                _ => return Err(bad("forecast filing member role must be reported or total")),
            },
        };
        source.validate().map_err(bad)?;
        sources.push(source);
    }
    crate::forecast_filing::validate_sources(&sources, readers).map_err(bad)?;
    Ok(sources)
}
