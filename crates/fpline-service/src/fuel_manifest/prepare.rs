//! Turn explicit record choices into a draft. Never read filing values or
//! infer a service, a recovery basis, a legal conclusion or a missing reason.
use super::*;
use fpline_time::CivilDate;

const INVALID: Error = Error::Invalid("invalid fuel record choice");

fn selector(choice: &Value, pin: &Value, from: CivilDate, until: CivilDate) -> Result<Value> {
    let status = get(pin, "status")?;
    let span = match field(choice, "field")? {
        "plain" => "plain_sha256",
        "rtf" => "rtf_sha256",
        _ => return Err(INVALID),
    };
    let mut values = BTreeMap::new();
    for key in [
        "root",
        "raw_sha256",
        "source",
        "tariff_id",
        "record_id",
        "option_code",
        "title_sha256",
    ] {
        values.insert(key.into(), text(field(pin, key)?));
    }
    for key in ["service", "field", "unit", "basis"] {
        values.insert(key.into(), text(field(choice, key)?));
    }
    values.insert(
        "version".into(),
        text(field(status, "version").map_err(|_| Error::Refusal(221))?),
    );
    values.insert("filing_id".into(), text(field(status, "filing_id")?));
    values.insert("span_sha256".into(), text(field(pin, span)?));
    values.insert("from".into(), text(from));
    values.insert("until".into(), text(until));
    Ok(Value::Object(values))
}

// Only versions explicitly chosen by the reviewer can contribute dates.
// The ordinary replay below checks those dates against all cited exports.
fn timeline<'a>(choice: &'a Value, cid: &str) -> Result<BTreeMap<CivilDate, &'a Value>> {
    let mut dates = BTreeMap::new();
    let Some(records) = choice.get("records") else {
        fields(choice, &["cid", "years", "disposition"])?;
        return Ok(dates);
    };
    fields(
        choice,
        &[
            "cid",
            "years",
            "disposition",
            "records",
            "field",
            "service",
            "unit",
            "basis",
        ],
    )?;
    let mut family = None;
    for pin in array(records, 128)? {
        let key = (
            field(pin, "tariff_id")?,
            field(pin, "record_id")?,
            field(pin, "option_code")?,
        );
        require(
            field(pin, "cid")? == cid && family.replace(key).is_none_or(|old| old == key),
            "choose one CID, tariff, record and option per timeline",
        )?;
        let day = clause::date(field(get(pin, "status")?, "effective_date")?)?;
        if dates.insert(day, pin).is_some_and(|prior| prior != pin) {
            return Err(Error::Refusal(108));
        }
    }
    require(!dates.is_empty(), "expected reviewed import records")?;
    Ok(dates)
}

pub(super) fn draft(
    inventory: &Inventory,
    start: i32,
    choices: &Value,
    mut intake: clause::Intake<'_>,
) -> Result<Value> {
    let Value::Object(mut plan) = inventory.template(start)? else {
        return Err(INVALID);
    };
    let mut selected = BTreeMap::new();
    for choice in array(choices, MAX_ROWS)? {
        let cid = field(choice, "cid")?;
        let disposition = field(choice, "disposition")?;
        let years = unique(get(choice, "years")?, 5, i32_value)?;
        require(!years.is_empty(), "expected one or more filing years")?;
        let dates = timeline(choice, cid)?;
        let mut used = BTreeSet::new();
        for year in years {
            let key = (cid.to_owned(), year);
            require(
                inventory.systems.contains_key(&key),
                "choice outside the Page 520 roster",
            )?;
            let begin = CivilDate::new(year, 1, 1).map_err(|_| INVALID)?;
            let end = CivilDate::new(year + 1, 1, 1).map_err(|_| INVALID)?;
            let mut clauses = Vec::new();
            let mut pins = Vec::new();
            if !dates.is_empty() {
                let (&first, _) = dates
                    .range(..=begin)
                    .next_back()
                    .ok_or(Error::Invalid("no reviewed record covering January 1"))?;
                let mut versions = dates.range(first..end).peekable();
                while let Some((&day, &pin)) = versions.next() {
                    let until = versions.peek().map_or(end, |(next, _)| **next);
                    clauses.push(selector(choice, pin, day.max(begin), until)?);
                    pins.push(pin);
                    used.insert(day);
                }
            }
            let row = object([
                ("cid", text(cid)),
                ("year", number(year)),
                ("disposition", text(disposition)),
                ("clauses", Value::Array(clauses)),
                ("cash", object(CASH.map(|k| (k, Value::Null)))),
            ]);
            intake.watch(&row)?;
            let entry = (row, pins);
            if let Some(prior) = selected.get(&key) {
                if prior != &entry {
                    return Err(Error::Refusal(108));
                }
            } else {
                selected.insert(key, entry);
            }
        }
        require(
            used.len() == dates.len(),
            "unused version outside the chosen years",
        )?;
    }
    require(!selected.is_empty(), "expected at least one review choice")?;
    let Some(Value::Array(rows)) = plan.get_mut("rows") else {
        return Err(INVALID);
    };
    for row in rows {
        let key = (field(row, "cid")?.to_owned(), i32_value(get(row, "year")?)?);
        let Some((draft, pins)) = selected.remove(&key) else {
            continue;
        };
        let single = inventory.systems.get(&key).ok_or(INVALID)?.len() == 1;
        intake.clauses(&draft, &key.0, key.1, single, Some(&pins))?;
        *row = draft;
    }
    intake.check_intervals()?;
    Ok(Value::Object(plan))
}
