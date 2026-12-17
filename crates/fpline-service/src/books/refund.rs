//! One synthetic provision per gas month. The tariff writer owns every cent.
use super::replay::{array, cents, digest, fields, id, text};
use super::*;
use fpline_books::transport::{Charge, RefundExposure, RefundProvision, reconcile_refunds};

pub(crate) struct RefundQuote {
    pub(super) document: J,
    pub(super) provision: RefundProvision,
}

impl RefundQuote {
    /// Read only original, scoped bill records from the retained journal.
    /// An illustration without a cutoff amount is not a zero provision.
    pub(crate) fn from_bills(charges: &[Charge], originals: &[(&Map, String)]) -> Checked<Self> {
        let mut items = Map::new();
        let mut exposures = Vec::new();
        for (bill, through) in originals {
            let get = |name: &str| bill.get(name).ok_or("incomplete refund bill");
            let filings = array(get("refund_exposures")?)?;
            if filings.is_empty() && !bill.contains_key("refund_provision") {
                continue;
            }
            if filings.len() != 1 {
                return Err("refund needs a single identified filing per exposed bill");
            }
            let amount = bill
                .get("refund_provision")
                .ok_or("missing service-month refund amount")?;
            let m = fields(
                amount,
                &[
                    "through",
                    "method",
                    "principal_cents",
                    "interest_cents",
                    "total_cents",
                ],
            )?;
            if text(&m["through"])? != through
                || text(&m["method"])? != "synthetic_act_365_inclusive"
            {
                return Err("wrong refund cutoff or method");
            }
            let exposure = RefundExposure {
                agreement: id(get("agreement")?)?,
                shipper: id(get("shipper")?)?,
                principal: cents(&m["principal_cents"])?,
                interest: cents(&m["interest_cents"])?,
                total: cents(&m["total_cents"])?,
            };
            let mut item = m.clone();
            item.extend([
                ("shipper".into(), J::string(exposure.shipper.to_string())),
                (
                    "bill_root".into(),
                    J::string(digest(get("cas_root")?)?.to_hex()),
                ),
                ("filing".into(), J::string(text(&filings[0])?)),
            ]);
            if items
                .insert(exposure.agreement.to_string(), J::Object(item))
                .is_some()
            {
                return Err("duplicate refund agreement");
            }
            exposures.push(exposure);
        }
        if exposures.is_empty() {
            return Err("no subject-to-refund bill");
        }
        let provision = reconcile_refunds(charges, &exposures).map_err(|err| match err {
            fpline_books::Error::EntryBudgetExceeded => "516 EntryBudgetExceeded",
            _ => "refund amounts do not reconcile to bills",
        })?;
        let document = obj([
            ("items", J::Object(items)),
            ("debit_citation", J::string("18 CFR Part 201 Account 496")),
            ("credit_citation", J::string("18 CFR Part 201 Account 229")),
        ]);
        Ok(Self {
            document,
            provision,
        })
    }

    pub(super) fn approve(
        quote: Checked<Self>,
        requested: Option<&J>,
        previously_approved: bool,
    ) -> Checked<Option<Self>> {
        let Some(value) = requested else {
            return if previously_approved {
                Err("cannot discard approved refund provision")
            } else {
                Ok(None)
            };
        };
        if value.get("withdraw") == Some(&J::Bool(true)) {
            fields(value, &["withdraw"])?;
            if !previously_approved || quote.is_ok() {
                return Err("refund withdrawal requires a superseded basis");
            }
            return Ok(None);
        }
        // Exact equality also rejects extra items and unknown fields. The
        // workpaper binds the entire document to the same cut as collections.
        let quote = quote?;
        if value != &quote.document {
            return Err("refund approval differs from retained bills");
        }
        Ok(Some(quote))
    }
}
