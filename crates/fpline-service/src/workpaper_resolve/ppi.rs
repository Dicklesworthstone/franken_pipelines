//! Report-only comparison with two owner-installed calendar-year releases.
//! The caller has already authorized and calculated the workbook result.
use fpline_claim::{DisclosureForm, Label, Projected, Restriction, RightsManifest, SourceRestrictions, ViewContext};
use fpline_core::{Digest, hash::sha256_bytes};
use fpline_envelope::JsonValue;
use fpline_filing::bls::{PARSER_ID, decode_bls_year};
use fpline_ledger::Anchor;
use fpline_ratebase::workpaper::{WorkbookDecimal, WorkpaperPpi};
use fpline_units::Rational;

use crate::ServiceNode;
use crate::filing_access::permitted;
use crate::fuel_inputs::codec::atoms::{availability, number, object, text};
use crate::harvest_store::{VerifiedSourceInput, guard_source_inputs, project_source_inputs, source_at_cut};
use crate::notice_inputs::{NoticeCapture, workpaper_release};
use crate::workpaper_capture::WorkpaperKnownAnswer;

fn exact(value: Rational) -> JsonValue {
    text(format!("{}/{}", value.numerator(), value.denominator()))
}

pub(super) fn compare(node: &ServiceNode, input: &WorkpaperKnownAnswer, original: &Anchor,
    context: &ViewContext<'_>, ppi: &WorkpaperPpi) -> Option<JsonValue> {
    let [base, end] = input.ppi_releases.as_deref()?;
    let sources = [&base.input, &end.input];
    let mut combined = SourceRestrictions {
        label: Label::new([Restriction::Internal]).ok()?,
        rights: RightsManifest::new([]).ok()?,
    };
    for source in input.sources.iter().chain(sources) {
        combined = combined.join(&source.restrictions).ok()?;
    }
    let mut usage = context.usage.clone();
    usage.sources.retain(|right, _| combined.rights.sources().contains(right));
    // Never publish a difference that the viewer cannot see in combination.
    let aggregate = ViewContext { usage: &usage, ..*context };
    if !permitted(&input.scope, &combined, &aggregate) { return None; }
    usage.sources.retain(|right, _| sources.iter().any(|s| s.restrictions.rights.sources().contains(right)));
    usage.form = DisclosureForm::TypedValue;
    let selected = ViewContext { usage: &usage, ..*context };
    let Projected::Visible(()) = guard_source_inputs(&node.ledger, &sources, &selected).ok()? else { return None; };
    let mut ready = std::collections::BTreeMap::new();
    for source in sources {
        if !source_at_cut(&node.ledger, source, original, input.cut.at(), &mut ready).ok()? { return None; }
    }
    let Projected::Visible(verified) =
        project_source_inputs(&node.ledger, &node.cas, &sources, &selected).ok()? else { return None; };
    let [base_source, end_source] = verified.as_slice() else { return None; };
    let endpoint = |release: &NoticeCapture, source: &VerifiedSourceInput,
                    year: i32, cell: &WorkbookDecimal| -> Option<JsonValue> {
        let (pin, bytes) = workpaper_release(&node.ledger, &node.cas, release, source,
            original, input.cut.at()).ok()?;
        let series = decode_bls_year(&bytes, pin.spec().source_sha256, ppi.series.raw(), year).ok()?;
        let delta = cell.value().checked_sub(series.raw_monthly_mean).ok()?;
        let preliminary = series.observations.iter().filter(|m| m.preliminary)
            .map(|m| number(m.period.month())).collect();
        Some(object([
            ("year", number(year)), ("month_count", number(series.observations.len())),
            ("preliminary_months", JsonValue::Array(preliminary)),
            ("cell_exact", exact(cell.value())), ("raw_monthly_mean_exact", exact(series.raw_monthly_mean)),
            ("cell_minus_mean_exact", exact(delta)), ("matches", JsonValue::Bool(delta == Rational::ZERO)),
            ("sha256", text(release.spec.source.to_hex())), ("release_pin", text(pin.fingerprint())),
            ("receipt_digest", text(pin.spec().receipt_digest)), ("sequence", number(pin.spec().sequence)),
            ("vintage_sha256", text(Digest::from_bytes(sha256_bytes(release.spec.vintage.as_bytes())))),
            ("publication", availability(release.spec.publication)),
            ("available_to_decider", availability(pin.spec().available_to_decider)),
        ]))
    };
    Some(object([
        ("status", text("compared")), ("role", text("report_only")),
        ("affects_arithmetic", JsonValue::Bool(false)),
        ("parser_id", text(PARSER_ID)), ("calendar", text("calendar_year")),
        ("base", endpoint(base, base_source, ppi.base_year, &ppi.base)?),
        ("end", endpoint(end, end_source, ppi.end_year, &ppi.end)?),
    ]))
}
