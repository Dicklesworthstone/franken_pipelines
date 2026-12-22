//! Consume the canonical BD-138 record at the calendar boundary. This
//! crate does not depend on the customer-index parser or the Firm kernel.
use super::{
    CivilDate, Instant, LegalPayloadView, LegalView, PositionEvent, PositionEventCalendar,
    PositionEventError as Error,
};
use fpline_core::{ClauseId, Digest, hash::hash};
use fpline_formats::json::{Value, encode_sorted};

fn invalid() -> Error {
    Error::InvalidEvent("capacity event differs from its source commitment")
}
fn get<'a>(body: &'a Value, k: &str) -> Result<&'a Value, Error> {
    body.get(k).ok_or_else(invalid)
}
fn field<'a>(body: &'a Value, k: &str) -> Result<&'a str, Error> {
    get(body, k)?.as_str().ok_or_else(invalid)
}
fn digest(body: &Value) -> Result<Digest, Error> {
    Ok(hash(&encode_sorted(body).map_err(|_| invalid())?))
}

impl PositionEventCalendar {
    /// Append the entire dated projection or none of it. The caller
    /// supplies the guarded right and, for an eligible notice, the
    /// controlling agreement. No free-standing system, date or clause
    /// can be substituted for a field committed by the issuer.
    pub fn append_firm_right(
        &mut self,
        right: &LegalView,
        body: &Value,
        notice: Option<&LegalView>,
    ) -> Result<Vec<PositionEvent>, Error> {
        let LegalPayloadView::Right { subject, terms } = right.payload() else {
            return Err(invalid());
        };
        if digest(body)? != *terms || field(body, "schema")? != "fpline.capacity-right/1" {
            return Err(invalid());
        }
        let rid = right.instrument().version.as_str();
        let orphan = || Error::OrphanRight {
            right_id: rid.to_owned(),
        };
        let scope = get(body, "scope")?;
        let system = field(scope, "system")?;
        let instrument = get(body, "terms")?;
        let term = get(instrument, "term")?;
        let Value::Number(at) = get(get(body, "as_known")?, "at")? else {
            return Err(invalid());
        };
        let available = Instant::from_unix_seconds(at.parse().map_err(|_| invalid())?);
        if field(scope, "world")? != right.world().to_string()
            || field(instrument, "contract")? != subject.as_str()
            || field(body, "legal_status")? != "filed"
        {
            return Err(invalid());
        }

        // Stage at most two entries. A missing or invalid agreement must
        // never leave a valid-looking expiry in the destination calendar.
        let mut staged = Self::new();
        let expiry = staged.append_firm_date(right, system, available, None)?;
        let last = expiry.event_date.ok_or_else(orphan)?;
        if field(term, "last_service_date")? != last.iso()
            || field(term, "end_exclusive")?
                != right
                    .time()
                    .effective()
                    .end()
                    .to_utc()
                    .map_err(|_| invalid())?
                    .date()
                    .to_string()
        {
            return Err(orphan());
        }
        let mut events = vec![expiry];
        let findings = get(body, "findings")?;
        let rofr = get(findings, "rofr")?;
        if (rofr.get("eligible") == Some(&Value::Bool(true))) != notice.is_some() {
            return Err(orphan());
        }
        if let Some(authority) = notice {
            let agreement = get(findings, "agreement")?;
            let signed = get(agreement, "terms")?;
            let window = get(rofr, "notice_window")?;
            let clause = field(rofr, "clause")?;
            let LegalPayloadView::Right {
                terms: commitment, ..
            } = authority.payload()
            else {
                return Err(orphan());
            };
            let committed = Value::Object(vec![
                (
                    "schema".into(),
                    Value::string("fpline.capacity-agreement/1"),
                ),
                ("scope".into(), scope.clone()),
                ("instrument".into(), instrument.clone()),
                ("schedule".into(), get(findings, "schedule")?.clone()),
                ("terms".into(), signed.clone()),
            ]);
            if field(agreement, "lf")? != authority.id().to_string()
                || *commitment != digest(&committed)?
                || field(signed, "rofr_clause")? != clause
                || get(signed, "window")? != window
            {
                return Err(orphan());
            }
            let clause = ClauseId::parse(clause).map_err(|_| orphan())?;
            let date = |k| field(window, k)?.parse::<CivilDate>().map_err(|_| orphan());
            let span = (
                authority,
                &clause,
                date("opens")?,
                date("closes_exclusive")?,
            );
            events.push(staged.append_firm_date(right, system, available, Some(span))?);
        }
        for e in &events {
            if let Some(prior) = self.chains.get(&e.event_key).and_then(|c| c.last()) {
                return Err(Error::EditNotSupersede {
                    event_key: e.event_key.clone(),
                    existing_version: prior.version,
                    attempted_version: e.version,
                });
            }
        }
        self.chains.extend(staged.chains);
        Ok(events)
    }
}
