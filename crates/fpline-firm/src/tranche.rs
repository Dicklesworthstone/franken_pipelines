//! Monthly CER observations seed the liquids book only at their reported
//! grain. A volume is neither a contract quantity nor a dated legal right.
use super::*;
use fpline_claim::{FilingLocator, FilingValueView};

pub const CER_THROUGHPUT: &str = "Throughput (1000 m3/d)";
pub const CER_OIL_FIELD: &str = "cer.oil.series";

fn oil_access(
    world: &WorldId,
    restrictions: &SourceRestrictions,
    key: Digest,
    view: &ViewContext<'_>,
) -> Result<()> {
    access(world, restrictions, key, view)?;
    // A caller can narrow its requested field set after admission. The
    // generic disclosure guard only checks that the *requested* fields
    // are a subset of the grant, so insist on the material series as well.
    let field = id(CER_OIL_FIELD)?;
    if restrictions.rights.sources().iter().all(|source| {
        view.usage
            .sources
            .get(source)
            .is_some_and(|u| u.fields.contains(&field))
    }) {
        Ok(())
    } else {
        Err(Error::Grant)
    }
}

/// The source owner pins the complete series dimensions except service.
/// Two columns from the same row supply the classification and the value.
#[derive(Clone)]
pub struct OilVolume {
    series: Digest,
    month: Month,
    committed: bool,
    value: Rational,
    service: Filed,
    volume: Filed,
    restrictions: SourceRestrictions,
}
fn cell<'a>(f: &'a Filed, line: &str, column: &str) -> Result<&'a str> {
    let FilingLocator::PageLine {
        page,
        line: coordinate,
        column: Some(name),
    } = &f.fact.key().cell.locator
    else {
        return Err(Error::Support);
    };
    if page != "cer.oil" || coordinate != line || name != column {
        return Err(Error::Support);
    }
    let FilingValueView::Text(token) = f.fact.value() else {
        return Err(Error::Unavailable);
    };
    if f.fact.raw_token() != token && f.fact.raw_token() != format!("\"{token}\"") {
        return Err(Error::Replay);
    }
    Ok(token)
}
fn reported_rate(token: &str) -> Result<Rational> {
    if token.is_empty() {
        return Err(Error::Unavailable);
    }
    let Some((base, power)) = token.split_once(['e', 'E']) else {
        return decimal(token);
    };
    let exponent = power.parse::<i32>().map_err(|_| Error::Support)?;
    if !(-38..=38).contains(&exponent) {
        return Err(Error::Support);
    }
    let scale = Rational::from_integer(10i128.pow(exponent.unsigned_abs()));
    let amount = decimal(base)?;
    if exponent < 0 {
        amount.checked_div(scale)
    } else {
        amount.checked_mul(scale)
    }
    .map_err(|_| Error::Support)
}
impl OilVolume {
    pub fn locator(series: Digest, row: &str) -> Result<String> {
        nonzero(series)?;
        check_name(row)?;
        Ok(format!("{row};series={series}"))
    }
    pub fn reported(
        series: Digest,
        month: Month,
        row: &str,
        service: Filed,
        volume: Filed,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        let line = Self::locator(series, row)?;
        let span = period(month.start(), add_months(month.start(), 1)?)?;
        service.compatible(&volume, Route::CerOil)?;
        if volume.route != Route::CerOil
            || volume.scope.system.as_str() != "SYS-LIQ-1"
            || service.raw != volume.raw
            || service.known != volume.known
            || service.admitted != volume.admitted
            || service.act.id() != volume.act.id()
            || service.fact.key().cell.form != volume.fact.key().cell.form
            || [&volume, &service]
                .iter()
                .any(|f| f.fact.key().cell.period != FilingPeriod::Duration(span))
        {
            return Err(Error::Support);
        }
        let restrictions = service
            .restrictions
            .join(&volume.restrictions)
            .map_err(|_| Error::Grant)?;
        oil_access(
            &volume.scope.world,
            &restrictions,
            volume.fact.digest(),
            view,
        )?;
        let committed = match cell(&service, &line, "Service")? {
            "Committed" => true,
            "Uncommitted" | "Spot" => false,
            _ => return Err(Error::Unavailable),
        };
        let value = reported_rate(cell(&volume, &line, CER_THROUGHPUT)?)?;
        Ok(Self {
            series,
            month,
            committed,
            value,
            service,
            volume,
            restrictions,
        })
    }
    pub fn value(&self) -> Rational {
        self.value
    }
    fn observation(&self) -> V {
        object([
            ("class", text("Reported")),
            ("unit", text("1000 m3/d")),
            ("period", text(self.month)),
            ("reported_daily_rate", number(self.value)),
            ("service", self.service.citation()),
            ("throughput", self.volume.citation()),
        ])
    }
}

/// Missing spot disclosure stays unknown. No difference of capacity and
/// throughput can supply it. In particular this emits no cr_ without a term.
pub struct CommittedTranche {
    committed: OilVolume,
    spot: Option<OilVolume>,
    restrictions: SourceRestrictions,
}
impl CommittedTranche {
    pub fn new(
        committed: OilVolume,
        spot: Option<OilVolume>,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        if !committed.committed {
            return Err(Error::Support);
        }
        let mut restrictions = committed.restrictions.clone();
        if let Some(other) = &spot {
            other.volume.compatible(&committed.volume, Route::CerOil)?;
            if other.committed
                || other.series != committed.series
                || other.month != committed.month
                || other.volume.raw != committed.volume.raw
                || other.volume.admitted != committed.volume.admitted
                || other.volume.known != committed.volume.known
                || other.volume.act.id() != committed.volume.act.id()
                || other.volume.id() == committed.volume.id()
            {
                return Err(Error::Support);
            }
            restrictions = restrictions
                .join(&other.restrictions)
                .map_err(|_| Error::Grant)?;
        }
        oil_access(
            &committed.volume.scope.world,
            &restrictions,
            committed.volume.fact.digest(),
            view,
        )?;
        Ok(Self {
            committed,
            spot,
            restrictions,
        })
    }
    pub fn project(&self, cut: &QueryCut, view: &ViewContext<'_>) -> Result<V> {
        let primary = &self.committed.volume;
        oil_access(
            &primary.scope.world,
            &self.restrictions,
            primary.fact.digest(),
            view,
        )?;
        check_cut(&primary.known, cut)?;
        if cut.at() > view.viewer.at() {
            return Err(Error::Future);
        }
        Ok(object([
            ("schema", text("fpline.committed-tranche/1")),
            ("scope", primary.scope.value()),
            ("series", text(self.committed.series)),
            ("jurisdictional_basis", text("CrossBorderLiquids")),
            ("committed", self.committed.observation()),
            ("spot", opt(self.spot.as_ref(), OilVolume::observation)),
            ("contract", unknown()),
            ("holder", unknown()),
            ("term", unknown()),
            ("rate_basis", unknown()),
            ("disposition", unknown()),
            ("rofr", unknown()),
            ("as_known", cut_value(&primary.known)),
        ]))
    }
}
