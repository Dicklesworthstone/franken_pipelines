//! Join the reviewed read-only Books steps at one approved workpaper.
//! Keep the full register, task and calculation evidence in the step envelopes.
use fpline_envelope::JsonValue as J;
use fpline_registry::canonical::QuestionCard;
use std::collections::BTreeMap;
use std::fmt::Write;

type Fields = BTreeMap<String, J>;

fn select(row: &J, keys: &[&str]) -> Option<Fields> {
    keys.iter()
        .map(|&k| Some((k.to_owned(), row.get(k)?.clone())))
        .collect()
}

fn array<'a>(row: &'a J, key: &str) -> Option<&'a [J]> {
    match row.get(key)? {
        J::Array(values) => Some(values),
        _ => None,
    }
}

fn cents(row: &J, field: &str) -> Option<i128> {
    row.get(field)?.as_str()?.parse().ok()
}

// Tie the question to the active receipts. A replacement and the reversal
// of its predecessor share a posting key but have different source keys.
fn check_collections(row: &J, detail: &J) -> Option<()> {
    let (J::Object(keys), J::Object(bills)) = (row.get("active_keys")?, row.get("by_agreement")?)
    else {
        return None;
    };
    let receipts = array(detail, "receipts")?;
    let mut live = 0;
    for (slot, field) in [("rev-firm", "firm_cents"), ("rev-usage", "usage_cents")] {
        let mut total = 0_i128;
        let mut expected = Fields::new();
        for (agreement, bill) in bills {
            let n = cents(bill, field)?;
            if n < 0 {
                return None;
            }
            total = total.checked_add(n)?;
            expected.insert(agreement.clone(), bill.get(field)?.clone());
        }
        if total != cents(row, field)? {
            return None;
        }
        if total == 0 {
            continue;
        }
        live += 1;
        let key = keys.get(slot)?;
        let split = J::Object(expected);
        let mut sources = receipts.iter().filter(|r| r.get("key") == Some(key));
        let source = sources.next()?;
        if sources.next().is_some()
            || source.get("slot")?.as_str()? != slot
            || source.get("by_agreement_cents")? != &split
            || cents(source, "amount_cents")? != total
        {
            return None;
        }
        if let Some(account) = detail.get("account") {
            let side = match account.as_str()? {
                "131" => "debit",
                "489.2" => "credit",
                _ => return None,
            };
            let mut originals = array(detail, "lines")?
                .iter()
                .filter(|l| l.get("source_key") == Some(key));
            let line = originals.next()?;
            if originals.next().is_some()
                || line.get("key")? != key
                || line.get("reversed")? != &J::Bool(false)
                || line.get("side")?.as_str()? != side
                || cents(line, "amount_cents")? != total
                || line.get("by_agreement_cents")? != &split
                || line.get("source_workpaper_digest")? != source.get("workpaper_digest")?
            {
                return None;
            }
        } else if !array(detail, "active_keys")?.contains(key) {
            return None;
        }
    }
    (live == keys.len()).then_some(())
}

fn revenue_answer(
    first: &J,
    second: &J,
    net_revenue: Option<i128>,
    fields: &mut Fields,
    summary: &mut String,
) -> Option<()> {
    let statement = first.get("transport_revenue");
    let approved = second
        .get("transport")
        .and_then(|v| v.get("settlement_state"))
        .and_then(J::as_str)
        == Some("approved");
    if statement != second.get("transport_revenue") || approved != statement.is_some() {
        return None;
    }
    if let Some(row) = statement {
        let total = cents(row, "total_cents")?;
        if total <= 0
            || cents(row, "firm_cents")?.checked_add(cents(row, "usage_cents")?)? != total
            || cents(row, "original_cents")?.checked_add(cents(row, "adjustment_cents")?)? != total
            || net_revenue.is_some_and(|n| n != -total)
        {
            return None;
        }
        check_collections(row, second)?;
        summary.push_str(&crate::books::transport::describe(row)?);
        fields.insert("transport_revenue".into(), row.clone());
    }
    Some(())
}

fn reserve_answer(first: &J, second: &J, fields: &mut Fields, summary: &mut String) -> Option<()> {
    let reserve = first.get("refund_reserve");
    let exposure = first.get("refund_exposure");
    if reserve != second.get("refund_reserve") || exposure != second.get("refund_exposure") {
        return None;
    }
    if let Some(transport) = second.get("transport") {
        crate::books::refund::check_exposure(exposure, transport, reserve)?;
        if let Some(other) = first.get("transport")
            && other.get("input_digest")? != transport.get("input_digest")?
        {
            return None;
        }
    } else if exposure.is_some() || reserve.is_some() || first.get("transport").is_some() {
        return None;
    }
    if let Some(row) = exposure {
        if row.get("world")? != first.get("world")?
            || row.get("production_month")?.as_str()?
                != format!("PM{}", first.get("period")?.as_str()?)
        {
            return None;
        }
        summary.push_str(&crate::books::refund::describe_exposure(row)?);
        fields.insert("refund_exposure".into(), row.clone());
    }
    if let Some(row) = reserve {
        summary.push_str(&crate::books::refund::describe(row)?);
        fields.insert("refund_reserve".into(), row.clone());
    }
    Some(())
}

// A moved deadline leaves the trial balance unchanged. Check the dates
// and running totals against the individual obligations before citing them.
fn check_deadlines(row: &J) -> Option<()> {
    let J::Object(accounts) = row.get("by_account")? else {
        return None;
    };
    let mut days = BTreeMap::<&str, i128>::new();
    for bucket in accounts.values() {
        let mut subtotal = 0i128;
        for item in array(bucket, "obligations")? {
            let amount = cents(item, "amount_cents")?;
            let date = item.get("due")?.as_str()?;
            if amount <= 0 || date <= row.get("as_of")?.as_str()? {
                return None;
            }
            let day = days.entry(date).or_default();
            *day = day.checked_add(amount)?;
            subtotal = subtotal.checked_add(amount)?;
        }
        if subtotal == 0 || subtotal != cents(bucket, "amount_cents")? {
            return None;
        }
    }
    let schedule = array(row, "by_due")?;
    if days.is_empty() || days.len() != schedule.len() {
        return None;
    }
    let mut running = 0i128;
    for ((due, amount), day) in days.into_iter().zip(schedule) {
        running = running.checked_add(amount)?;
        if due != day.get("due")?.as_str()?
            || amount != cents(day, "amount_cents")?
            || running != cents(day, "cumulative_cents")?
        {
            return None;
        }
    }
    (running == cents(row, "total_cents")?).then_some(())
}

fn payable_answer(
    first: &J,
    second: &J,
    account: Option<(&str, i128)>,
    fields: &mut Fields,
    summary: &mut String,
) -> Option<()> {
    let full = first.get("operating_payables");
    let selected = second.get("operating_payables");
    if first.get("operating_accruals") != second.get("operating_accruals")
        || first.get("operating_accruals").is_some() != full.is_some()
    {
        return None;
    }
    let Some(full) = full else {
        return selected.is_none().then_some(());
    };
    if cents(full, "total_cents")? != cents(first.get("operating_accruals")?, "expense_cents")? {
        return None;
    }
    check_deadlines(full)?;
    if let Some((id, net)) = account {
        let Some(bucket) = full.get("by_account")?.get(id) else {
            return selected.is_none().then_some(());
        };
        let row = selected?;
        let J::Object(accounts) = row.get("by_account")? else {
            return None;
        };
        if accounts.len() != 1
            || accounts.get(id) != Some(bucket)
            || row.get("as_of")? != full.get("as_of")?
            || cents(row, "total_cents")? != net.checked_neg()?
        {
            return None;
        }
        check_deadlines(row)?;
    } else if Some(full) != selected {
        return None;
    }
    let row = selected?;
    summary.push_str(&crate::books::accruals::describe(row)?);
    fields.insert("operating_payables".into(), row.clone());
    Some(())
}

fn adit_answer(first: &J, second: &J, fields: &mut Fields, summary: &mut String) -> Option<()> {
    let balance = first.get("excess_adit");
    let schedule = first.get("excess_adit_schedule");
    if balance != second.get("excess_adit") || schedule != second.get("excess_adit_schedule") {
        return None;
    }
    let Some(balance) = balance else {
        return schedule.is_none().then_some(());
    };
    let schedule = schedule?;
    let (J::Object(amounts), J::Object(items)) = (balance.get("closing_by_item_cents")?, schedule)
    else {
        return None;
    };
    if items.is_empty() || items.len() != amounts.len() {
        return None;
    }
    let mut total = 0i128;
    for (key, item) in items {
        if amounts.get(key)? != item.get("remaining_cents")? {
            return None;
        }
        total = total.checked_add(cents(item, "remaining_cents")?)?;
    }
    if total != cents(balance, "closing_cents")? {
        return None;
    }
    summary.push_str(&crate::books::regulatory::describe(schedule)?);
    fields.insert("excess_adit".into(), balance.clone());
    fields.insert("excess_adit_schedule".into(), schedule.clone());
    Some(())
}

fn account_answer(
    trial: &J,
    detail: &J,
    account: &str,
    fields: &mut Fields,
    summary: &mut String,
) -> Option<()> {
    if detail.get("account")?.as_str()? != account {
        return None;
    }
    let mut rows = array(trial, "accounts")?
        .iter()
        .filter(|v| v.get("account").and_then(J::as_str) == Some(account));
    let balance = rows.next()?;
    let lines = array(detail, "lines")?;
    if rows.next().is_some() || lines.is_empty() {
        return None;
    }
    // An omitted reversal and its original can cancel in the net.
    let (mut debit, mut credit, mut reversals) = (0i128, 0i128, 0usize);
    for line in lines {
        match line.get("reversed")? {
            J::Bool(true) => reversals += 1,
            J::Bool(false) => (),
            _ => return None,
        }
        let n = cents(line, "amount_cents")?;
        if n <= 0 {
            return None;
        }
        match line.get("side")?.as_str()? {
            "debit" => debit = debit.checked_add(n)?,
            "credit" => credit = credit.checked_add(n)?,
            _ => return None,
        }
    }
    let net = debit.checked_sub(credit)?;
    if debit != cents(balance, "debit_cents")?
        || credit != cents(balance, "credit_cents")?
        || net != cents(balance, "net_debit_cents")?
    {
        return None;
    }
    if matches!(account, "131" | "489.2") {
        revenue_answer(
            trial,
            detail,
            (account == "489.2").then_some(net),
            fields,
            summary,
        )?;
    }
    if matches!(account, "229" | "496") {
        reserve_answer(trial, detail, fields, summary)?;
    }
    payable_answer(trial, detail, Some((account, net)), fields, summary)?;
    if matches!(account, "254" | "407.4") {
        adit_answer(trial, detail, fields, summary)?;
    }
    fields.insert("account_balance".into(), balance.clone());
    fields.insert("register_lines".into(), J::unsigned(lines.len() as u64));
    fields.insert("reversal_lines".into(), J::unsigned(reversals as u64));
    write!(summary, "\nAccount {account} · {debit} debit · {credit} credit · {net} net debit in USD cents · {} lines ({reversals} reversing)", lines.len()).ok()?;
    Some(())
}

fn close_answer(status: &J, slots: &J, fields: &mut Fields, summary: &mut String) -> Option<()> {
    let missing: Vec<_> = array(status, "missing_inputs")?
        .iter()
        .map(J::as_str)
        .collect::<Option<_>>()?;
    let active = array(slots, "active_keys")?;
    let change = status.get("adjustment_close");
    if change != slots.get("adjustment_close")
        || (status.get("stage")?.as_str()? == "adjustment") != change.is_some()
    {
        return None;
    }
    if let Some(change) = change {
        let evidence = change.get("evidence")?;
        let latest = array(status, "corrections")?.last()?;
        if latest.get("adjustment_digest")? != change.get("delta_digest")?
            || latest.get("replaces")? != evidence.get("previous_workpaper_digest")?
            || status.get("workpaper_digest")? != evidence.get("workpaper_digest")?
            || slots.get("transport")?.get("approved_input_digest")?
                != evidence.get("input_digest")?
            || slots.get("transport_revenue")?.get("total_cents")? != evidence.get("after_cents")?
        {
            return None;
        }
        summary.push_str(&crate::books::adjustment::describe(change)?);
        fields.insert("adjustment_close".into(), change.clone());
    }
    revenue_answer(status, slots, None, fields, summary)?;
    reserve_answer(status, slots, fields, summary)?;
    payable_answer(status, slots, None, fields, summary)?;
    adit_answer(status, slots, fields, summary)?;
    fields.extend(select(
        status,
        &["close_run", "stage", "status", "missing_inputs"],
    )?);
    fields.extend(select(slots, &["active_keys"])?);
    write!(
        summary,
        "\n{} close {} · {} active slots",
        status.get("stage")?.as_str()?,
        status.get("status")?.as_str()?,
        active.len()
    )
    .ok()?;
    if !missing.is_empty() {
        write!(summary, "\nMissing inputs · {}", missing.join(", ")).ok()?;
    }
    if let Some(review) = status.get("correction_windows") {
        summary.push_str(&crate::books::windows::describe(review)?);
        fields.insert("correction_windows".into(), review.clone());
    }
    if let Some(diff) = status
        .get("basis_bridge")
        .and_then(|b| b.get("first_difference"))
    {
        fields.insert("first_difference".into(), diff.clone());
        write!(
            summary,
            "\nFPLINE-REF-514 · FERC and GAAP · {}",
            diff.get("kind")?.as_str()?
        )
        .ok()?;
    }
    Some(())
}

fn financial_answer(
    steps: &[&J],
    card: &QuestionCard,
    version: &str,
    fields: &mut Fields,
    summary: &mut String,
) -> Option<()> {
    let (bridge, values) = steps.split_last()?;
    let first = *values.first()?;
    fields.extend(select(first, &["rules_version", "rules_digest"])?);
    let mut metrics = Fields::new();
    for (value, step) in values.iter().zip(&card.recipe) {
        let id = value.get("metric")?.as_str()?;
        if id != step.args.get("metric")?
            || value.get("definition")?.as_str()? != step.args.get("definition")?
            || value.get("rules_version")?.as_str()? != version
            || value.get("rules_digest")? != first.get("rules_digest")?
            || value.get("financials")? != first.get("financials")?
        {
            return None;
        }
        let mut metric = select(value, &["definition", "numerator", "denominator", "unit"])?;
        write!(
            summary,
            "\n{id} {}/{} {}",
            value.get("numerator")?.as_str()?,
            value.get("denominator")?.as_str()?,
            value.get("unit")?.as_str()?
        )
        .ok()?;
        if let Some(status) = value.get("dcf_status") {
            metric.insert("dcf_status".into(), status.clone());
            if id == "DCF" {
                write!(summary, " · {}", status.as_str()?).ok()?;
            }
        }
        if metrics.insert(id.to_owned(), J::Object(metric)).is_some() {
            return None;
        }
    }
    fields.insert("metrics".into(), J::Object(metrics));
    revenue_change(bridge, fields, summary)
}

// Use the posted display cents, including additive cases and rounding. The
// contract observations are a separate comparison from the DCF calculation.
fn revenue_change(bridge: &J, fields: &mut Fields, summary: &mut String) -> Option<()> {
    let before = cents(bridge, "base_cents")?;
    let after = cents(bridge, "current_cents")?;
    let delta = cents(bridge, "delta_cents")?;
    let rounding = cents(bridge, "rounding_cents")?;
    let J::Object(effects) = bridge.get("effects_cents")? else {
        return None;
    };
    let additive = array(bridge, "additive")?
        .iter()
        .try_fold(0i128, |total, line| {
            total.checked_add(cents(line, "delta_cents")?)
        })?;
    let mut explained = additive.checked_add(rounding)?;
    write!(
        summary,
        "\nContract revenue change · {delta} USD cents ({before} to {after})"
    )
    .ok()?;
    for (factor, value) in effects {
        let amount = value.as_str()?.parse::<i128>().ok()?;
        explained = explained.checked_add(amount)?;
        write!(summary, " · {factor} {amount}").ok()?;
    }
    if additive != 0 {
        write!(summary, " · additive {additive}").ok()?;
    }
    if rounding != 0 {
        write!(summary, " · rounding {rounding}").ok()?;
    }
    if after.checked_sub(before)? != delta || explained != delta {
        return None;
    }
    fields.insert(
        "revenue_change_cents".into(),
        bridge.get("delta_cents")?.clone(),
    );
    Some(())
}

pub(super) fn answer(
    card: &QuestionCard,
    data: &Fields,
    slots: &BTreeMap<String, String>,
) -> Option<(Fields, String)> {
    let J::Array(steps) = data.get("steps")? else {
        return None;
    };
    if steps.len() != card.recipe.len() || data.get("authority_unchanged")? != &J::Bool(true) {
        return None;
    }
    let values = steps
        .iter()
        .zip(&card.recipe)
        .map(|(step, spec)| {
            let env = step.get("envelope")?;
            if env.get("verb")?.as_str()? != spec.verb || step.get("ok")? != &J::Bool(true) {
                return None;
            }
            env.get("data")
        })
        .collect::<Option<Vec<_>>>()?;
    let first = *values.first()?;
    let book = slots.get("book")?;
    let period = slots.get("period")?;
    if first.get("scope")?.get("book")?.as_str()? != book
        || first.get("period")?.as_str()? != period
        || first.get("synthetic")? != &J::Bool(true)
        || first.get("currency")?.as_str()? != "USD"
        || first.get("basis_state")?.as_str()? != "ShadowUncertified"
    {
        return None;
    }
    let mut fields = select(
        first,
        &[
            "world",
            "scope",
            "scope_kind",
            "period",
            "currency",
            "basis_state",
            "synthetic",
            "package_digest",
            "chart_digest",
            "workpaper",
            "workpaper_digest",
            "approval",
            "ledger",
            "fold_digest",
        ],
    )?;
    if values
        .iter()
        .skip(1)
        .any(|v| fields.iter().any(|(k, value)| v.get(k) != Some(value)))
    {
        return None;
    }
    let mut summary = format!(
        "ShadowUncertified · {book} {period} · {} {} · no certificate\nWorkpaper {} · {}",
        first.get("scope")?.get("basis")?.as_str()?,
        first.get("scope_kind")?.as_str()?,
        first.get("workpaper")?.as_str()?,
        first.get("workpaper_digest")?.as_str()?
    );
    match card.id.as_str() {
        "Q-FA-01" => account_answer(
            first,
            values.get(1)?,
            slots.get("account")?,
            &mut fields,
            &mut summary,
        )?,
        "Q-FA-03" => close_answer(first, values.get(1)?, &mut fields, &mut summary)?,
        "Q-FA-04" => financial_answer(
            &values,
            card,
            slots.get("definition")?,
            &mut fields,
            &mut summary,
        )?,
        _ => return None,
    }
    Some((fields, summary))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CallerSurface, ProcessRole, ServiceNode, ServiceRequest, ServiceRoleCap};
    use fpline_core::{WorldId, hash::hash};
    use fpline_envelope::ExitCode;
    use fpline_registry::canonical::CanonicalQuestions;

    #[test]
    fn refund_steps_must_cite_the_original_filing_and_only_exposure() {
        use crate::books::refund::open_exposures;
        let world = WorldId::parse("shp.books").unwrap();
        let bill = format!("bil_{}", hash(b"retained bill").to_hex());
        let root = hash(b"original").to_hex();
        let input = hash(b"current billing inputs");
        let original = Fields::from([
            ("world".into(), J::string(world.to_string())),
            ("production_month".into(), J::string("PM2027-03")),
            ("system".into(), J::string("SYS-A")),
            ("agreement".into(), J::string("sa_A")),
            ("shipper".into(), J::string("ship_one")),
            ("reference".into(), J::string(&bill)),
            ("cas_root".into(), J::string(&root)),
            (
                "refund_exposures".into(),
                J::Array(vec![J::string("TRF-FT-1")]),
            ),
        ]);
        let prepare = |data: &Fields| {
            open_exposures(
                &world,
                "SYS-A",
                "2027-03",
                input,
                &[(data, "2027-03-31".into())],
            )
        };
        let exposure = prepare(&original).unwrap().unwrap();
        let mut unexposed = original.clone();
        unexposed.insert("refund_exposures".into(), J::Array(Vec::new()));
        assert_eq!(prepare(&unexposed).unwrap(), None);
        let mut duplicate = original.clone();
        duplicate.insert(
            "refund_exposures".into(),
            J::Array(vec![J::string("TRF-FT-1"); 2]),
        );
        assert!(prepare(&duplicate).is_err());
        duplicate.insert(
            "refund_exposures".into(),
            J::Array(vec![J::string("B"), J::string("A")]),
        );
        let both = prepare(&duplicate).unwrap().unwrap();
        let rows = array(&both, "claims").unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].get("filing"), Some(&J::string("A")));
        assert_eq!(rows[1].get("filing"), Some(&J::string("B")));
        let mut adjusted = original.clone();
        adjusted.insert("adjustment_of".into(), J::string(&bill));
        assert!(prepare(&adjusted).is_err());

        let transport = fpline_envelope::json::parse(format!(r#"{{
            "world":"shp.books","production_month":"PM2027-03","system":"SYS-A","input_digest":"{}",
            "agreements":[{{"agreement":"sa_A","refund_exposures":["TRF-FT-1"],
            "bills":[{{"reference":"{bill}","cas_root":"{root}"}}]}}],
            "refund_candidate":{{"items":{{"sa_A":{{"shipper":"ship_one","bill_root":"{root}","filing":"TRF-FT-1"}}}}}}
        }}"#, input.to_hex()).as_bytes()).unwrap();
        let answer = |first: Option<&J>, second: Option<&J>| {
            let mut trial = Fields::from([
                ("world".into(), J::string(world.to_string())),
                ("period".into(), J::string("2027-03")),
            ]);
            let mut detail = trial.clone();
            detail.insert("transport".into(), transport.clone());
            if let Some(row) = first {
                trial.insert("refund_exposure".into(), row.clone());
            }
            if let Some(row) = second {
                detail.insert("refund_exposure".into(), row.clone());
            }
            let mut fields = Fields::new();
            let mut summary = String::new();
            reserve_answer(
                &J::Object(trial),
                &J::Object(detail),
                &mut fields,
                &mut summary,
            )?;
            fields.get("refund_exposure").cloned()
        };
        assert_eq!(
            answer(Some(&exposure), Some(&exposure)),
            Some(exposure.clone())
        );
        assert_eq!(answer(None, Some(&exposure)), None);
        assert_eq!(answer(Some(&exposure), None), None);
        assert_eq!(answer(Some(&both), Some(&both)), None);
        for key in [
            "bill_root",
            "bill",
            "shipper",
            "filing",
            "uncertainty",
            "due",
            "total_cents",
        ] {
            let J::Object(mut bad) = exposure.clone() else {
                panic!()
            };
            let Some(J::Array(items)) = bad.get_mut("claims") else {
                panic!()
            };
            let J::Object(row) = &mut items[0] else {
                panic!()
            };
            row.insert(key.into(), J::string("other"));
            let wrong = J::Object(bad);
            // Agreement between the two step envelopes alone is insufficient.
            assert_eq!(answer(Some(&wrong), Some(&wrong)), None, "{key}");
        }
        for key in [
            "input_digest",
            "system",
            "production_amount",
            "payment_due",
            "interest_cents",
        ] {
            let J::Object(mut bad) = exposure.clone() else {
                panic!()
            };
            bad.insert(key.into(), J::string("0"));
            let wrong = J::Object(bad);
            assert_eq!(answer(Some(&wrong), Some(&wrong)), None, "{key}");
        }
    }

    #[test]
    fn equal_transport_totals_do_not_prove_agreement_allocations_or_active_sources() {
        let statement = fpline_envelope::json::parse(
            br#"{
            "firm_cents":"60", "usage_cents":"0", "active_keys":{"rev-firm":"firm"},
            "by_agreement":{"sa_A":{"firm_cents":"40","usage_cents":"0"},
                            "sa_B":{"firm_cents":"20","usage_cents":"0"}}
        }"#,
        )
        .unwrap();
        let input = r#"{
            "receipts":[{"slot":"rev-firm","key":"firm","amount_cents":"60",
                         "workpaper_digest":"current","by_agreement_cents":{"sa_A":"40","sa_B":"20"}}],
            "account":"489.2","lines":[
                {"key":"firm","source_key":"old","reversed":true,"amount_cents":"60","side":"debit"},
                {"key":"firm","source_key":"firm","reversed":false,"amount_cents":"60","side":"credit",
                 "source_workpaper_digest":"current","by_agreement_cents":{"sa_A":"40","sa_B":"20"}}
            ]
        }"#;
        let valid = |s: &str| {
            check_collections(
                &statement,
                &fpline_envelope::json::parse(s.as_bytes()).unwrap(),
            )
            .is_some()
        };
        assert!(valid(input));
        assert!(!valid(&input.replace("40", "39").replace("20", "21")));
        assert!(!valid(&input.replacen("current", "old", 1)));
        assert!(!valid(&input.replace("old", "firm")));
        assert!(!valid(&input.replace("489.2", "131")));
        let slots = format!(
            r#"{}"active_keys":["firm"]}}"#,
            input.split_once(r#""account""#).unwrap().0
        );
        assert!(valid(&slots));
        assert!(!valid(&slots.replace(r#"["firm"]"#, r#"["old"]"#)));
    }

    #[test]
    fn equal_net_payables_do_not_prove_the_due_dates_or_running_total() {
        let input = r#"{
            "as_of":"2027-03-31", "total_cents":"3002",
            "by_account":{"242":{"amount_cents":"3002","obligations":[
                {"amount_cents":"1502","due":"2027-04-01"},
                {"amount_cents":"1500","due":"2027-04-08"}
            ]}},
            "by_due":[
                {"due":"2027-04-01","amount_cents":"1502","cumulative_cents":"1502"},
                {"due":"2027-04-08","amount_cents":"1500","cumulative_cents":"3002"}
            ]
        }"#;
        let valid = |s: &str| {
            check_deadlines(&fpline_envelope::json::parse(s.as_bytes()).unwrap()).is_some()
        };
        assert!(valid(input));
        assert!(!valid(&input.replacen("2027-04-08", "2027-04-01", 1)));
        assert!(!valid(&input.replace("2027-04-01", "2027-03-31")));
        assert!(!valid(
            &input
                .replacen("1502", "1501", 1)
                .replacen("1500", "1501", 1)
        ));
        assert!(!valid(&input.replace(
            r#""cumulative_cents":"1502""#,
            r#""cumulative_cents":"3002""#
        )));
    }

    #[test]
    fn signed_lines_and_display_rounding_must_explain_the_observed_change() {
        let mut row = BTreeMap::from([
            ("base_cents".into(), J::string("900")),
            ("current_cents".into(), J::string("880")),
            ("delta_cents".into(), J::string("-20")),
            (
                "effects_cents".into(),
                J::Object(BTreeMap::from([
                    ("rate".into(), J::string("10")),
                    ("mdq".into(), J::string("-6")),
                    ("days".into(), J::string("0")),
                ])),
            ),
            (
                "additive".into(),
                J::Array(vec![J::Object(BTreeMap::from([(
                    "delta_cents".into(),
                    J::string("-25"),
                )]))]),
            ),
            ("rounding_cents".into(), J::string("1")),
        ]);
        let mut fields = Fields::new();
        let mut human = String::new();
        revenue_change(&J::Object(row.clone()), &mut fields, &mut human).unwrap();
        assert_eq!(fields["revenue_change_cents"], J::string("-20"));
        assert!(human.contains("additive -25 · rounding 1"));
        for key in [
            "base_cents",
            "current_cents",
            "delta_cents",
            "rounding_cents",
        ] {
            let old = row.insert(key.into(), J::string("0")).unwrap();
            let mut result = Fields::new();
            assert!(
                revenue_change(&J::Object(row.clone()), &mut result, &mut String::new()).is_none()
            );
            assert!(result.is_empty());
            row.insert(key.into(), old);
        }
    }

    #[test]
    fn corrected_account_requires_authority_and_one_gross_register_at_one_cut() {
        let root = std::env::temp_dir().join(format!(
            "books-question-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let mut directory = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut directory, 0o700);
        directory.create(&root).unwrap();
        let mut node = ServiceNode::open(
            ProcessRole::Daemon,
            &root,
            WorldId::parse("sho.deplocal.1").unwrap(),
            *hash(b"question host").as_bytes(),
            None,
        )
        .unwrap();
        let raw = include_bytes!("../../../../fixtures/fa_bridge/books_questions.json");
        let pin = hash(raw);
        assert_eq!(
            pin.to_hex(),
            "93e52478a6b13813d6b5cd3d2b3418bff7f136866b9bfb43bf1f65e80962028a"
        );
        node.install_books_replay(raw, pin, *hash(b"question sign").as_bytes())
            .unwrap();
        let card = CanonicalQuestions::embedded().get("Q-FA-01").unwrap();
        let slots = BTreeMap::from([
            ("book".to_owned(), "bk_gas".to_owned()),
            ("period".to_owned(), "2024-08".to_owned()),
            ("account".to_owned(), "254".to_owned()),
        ]);
        for operator in [false, true] {
            let mut roles = std::collections::BTreeSet::from([ServiceRoleCap::PublicRead]);
            if operator {
                roles.insert(ServiceRoleCap::OperatorRead);
            }
            let credential = node.sessions_mut().issue(
                if operator { "operator" } else { "public" },
                roles,
                CallerSurface::InteractiveHuman,
                "fplined",
                501,
            );
            let mut args: Fields = slots
                .iter()
                .map(|(k, v)| (k.clone(), J::string(v)))
                .collect();
            args.insert("question_id".into(), J::string(&card.id));
            let reply = node.dispatch(ServiceRequest {
                credential,
                peer_uid: 501,
                audience: "fplined".into(),
                verb: "question.run".into(),
                args,
                idempotency_key: None,
            });
            if !operator {
                assert_eq!(reply.exit, ExitCode::Authorization);
                assert!(!reply.envelope.data().contains_key("steps"));
                continue;
            }
            assert_eq!(reply.exit, ExitCode::Ok, "{}", reply.human);
            let data = reply.envelope.data();
            assert_eq!(data["register_lines"], J::unsigned(3));
            assert_eq!(data["reversal_lines"], J::unsigned(1));
            assert_eq!(
                data["account_balance"].get("credit_cents"),
                Some(&J::string("9800000000"))
            );
            assert!(answer(card, data, &slots).is_some());
            for wrong in [
                "scope",
                "scope_kind",
                "workpaper_digest",
                "ledger",
                "approval",
                "fold_digest",
                "period",
                "basis_state",
                "lines",
            ] {
                let mut mixed = data.clone();
                let Some(J::Array(steps)) = mixed.get_mut("steps") else {
                    panic!("missing trace")
                };
                let J::Object(step) = &mut steps[1] else {
                    panic!("missing explanation")
                };
                let Some(J::Object(env)) = step.get_mut("envelope") else {
                    panic!("missing envelope")
                };
                let Some(J::Object(fields)) = env.get_mut("data") else {
                    panic!("missing fields")
                };
                if wrong == "lines" {
                    let Some(J::Array(lines)) = fields.get_mut(wrong) else {
                        panic!("missing lines")
                    };
                    // Drop equal and offsetting activity. Net debit remains unchanged.
                    lines.drain(..2);
                } else {
                    assert!(fields.insert(wrong.into(), J::string("wrong")).is_some());
                }
                assert!(answer(card, &mixed, &slots).is_none(), "{wrong}");
            }
        }
    }
}
