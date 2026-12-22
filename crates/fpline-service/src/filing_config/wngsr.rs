//! Source-only deployment selectors for native weekly WNGSR forecasts.
//! No outcome, fact digest, release time or receipt can be configured here.
use super::*;
use fpline_harvest::eia::{EiaParserVersion, WngsrRegion};
use crate::forecast_wngsr::WngsrForecastSource;

pub(super) fn load(value: &JsonValue, readers: &BTreeMap<ScopeId, FilingReader>)
    -> Result<Vec<WngsrForecastSource>> {
    let mut sources = Vec::new();
    for row in array(value, MAX_READERS)? {
        keys(row, &["reader", "question_id", "source_locator", "region", "previous_week_ending", "week_ending",
            "target_start_unix_secs", "target_end_unix_secs", "parser", "calendar_policy", "disclosure_policy"])?;
        let reader = readers.get(&id(get(row, "reader")?)?)
            .ok_or_else(|| bad("WNGSR forecast source references an unconfigured reader"))?;
        let source = WngsrForecastSource {
            scope: reader.scope.clone(), question_id: text(get(row, "question_id")?)?.into(),
            source_locator: text(get(row, "source_locator")?)?.into(),
            region: match text(get(row, "region")?)? {
                "east" => WngsrRegion::East, "midwest" => WngsrRegion::Midwest,
                "mountain" => WngsrRegion::Mountain, "pacific" => WngsrRegion::Pacific,
                "south_central" => WngsrRegion::SouthCentral, "south_central_salt" => WngsrRegion::SouthCentralSalt,
                "south_central_nonsalt" => WngsrRegion::SouthCentralNonsalt, "lower48" => WngsrRegion::Lower48,
                _ => return Err(bad("WNGSR forecast source requires one exact supported region")),
            },
            previous_week_ending: text(get(row, "previous_week_ending")?)?.parse()
                .map_err(|_| bad("WNGSR previous week requires a valid ISO civil date"))?,
            week_ending: text(get(row, "week_ending")?)?.parse()
                .map_err(|_| bad("WNGSR target week requires a valid ISO civil date"))?,
            target_start_unix_secs: integer(get(row, "target_start_unix_secs")?)?,
            target_end_unix_secs: integer(get(row, "target_end_unix_secs")?)?,
            parser: digest(get(row, "parser")?)?, calendar_policy: digest(get(row, "calendar_policy")?)?,
            disclosure_policy: digest(get(row, "disclosure_policy")?)?,
        };
        source.validate().map_err(bad)?;
        if EiaParserVersion::from_fingerprint(source.parser).is_none() {
            return Err(bad("WNGSR forecast parser pin has no retained implementation in this build"));
        }
        sources.push(source);
    }
    crate::forecast_wngsr::validate_sources(&sources, readers).map_err(bad)?;
    Ok(sources)
}
