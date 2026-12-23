//! One whole, authorized edition feeds a ladder. Replayed editions take
//! the same path as newly admitted ones, including the canonical cr_ check.
use super::*;
use fpline_core::hash::hash;
use fpline_firm::ladder::Builder;
use fpline_formats::json::encode_sorted;

pub(super) fn quarter(s: &str) -> Result<CivilDate> {
    let bytes = s.as_bytes();
    if bytes.len() != 6
        || !bytes[..4].iter().all(u8::is_ascii_digit)
        || bytes[4] != b'Q'
        || !matches!(bytes[5], b'1'..=b'4')
    {
        return Err(Error::Support);
    }
    let year = s[..4].parse::<i32>().map_err(|_| Error::Support)?;
    if year == 0 {
        return Err(Error::Support);
    }
    CivilDate::new(year, (bytes[5] - b'1') * 3 + 1, 1).map_err(|_| Error::Support)
}

fn field<'a>(row: &'a J, key: &str) -> Result<&'a str> {
    row.get(key).and_then(J::as_str).ok_or(Error::Replay)
}

impl Edition {
    pub(super) fn ladder(
        &self,
        node: &ServiceNode,
        history: &History,
        view: &ViewContext<'_>,
        cid: &str,
        cut: &QueryCut,
    ) -> Result<(BTreeMap<String, J>, String)> {
        let mut builder = Builder::new(
            node.sessions.active_world(),
            cid,
            self.quarter,
            &self.cut,
            self.digest,
        )?;
        self.visit(node, history, view, None, |row| {
            store::events(&row)?;
            let body =
                json::encode(row.get("right").ok_or(Error::Replay)?).map_err(|_| Error::Replay)?;
            builder.push(
                field(&row, "right_id")?,
                field(&row, "legal_fact_id")?,
                &body,
            )
        })?;
        for (ff, reason) in &self.refused {
            builder.rejected(ff, *reason)?;
        }
        let ladder = builder.finish()?;
        let original = self.inputs.first().ok_or(Error::Replay)?;
        if ladder.source_sha256() != original.raw.source_sha256
            || ladder.original() != self.original
        {
            return Err(Error::Replay);
        }
        let reference = self
            .parent
            .as_ref()
            .map(|doc| doc.observe(node, view, cut))
            .transpose()?
            .flatten();
        let comparison = ladder.compare(reference.as_ref())?;
        let report = ladder.value();
        let reported = encode_sorted(report).map_err(|_| Error::Support)?;
        let compared = encode_sorted(&comparison).map_err(|_| Error::Support)?;
        let summary = ladder.summary(&comparison);
        let data = BTreeMap::from([
            ("cid".into(), J::string(cid)),
            ("ladder_digest".into(), J::string(hash(&reported).to_hex())),
            (
                "ladder".into(),
                json::parse(&reported).map_err(|_| Error::Replay)?,
            ),
            (
                "comparison_digest".into(),
                J::string(hash(&compared).to_hex()),
            ),
            (
                "comparison".into(),
                json::parse(&compared).map_err(|_| Error::Replay)?,
            ),
        ]);
        Ok((data, summary))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reporting_quarter_never_parses_an_anchor_or_a_date() {
        for (q, first) in [
            ("2025Q1", "2025-01-01"),
            ("2025Q2", "2025-04-01"),
            ("2025Q3", "2025-07-01"),
            ("2025Q4", "2025-10-01"),
        ] {
            assert_eq!(quarter(q).unwrap().to_string(), first);
        }
        for q in [
            "",
            "0000Q1",
            "2025Q0",
            "2025Q5",
            "2025q2",
            "2025Q02",
            "2025Q2 ",
            "2025-04-01",
            "anc_0000000000000001",
            "２０Q1",
            "+025Q2",
        ] {
            assert_eq!(quarter(q), Err(Error::Support), "{q}");
        }
    }
}
