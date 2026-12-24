//! Resolve the immutable evidence behind a filing, screen or packet at a retained cut.
use super::*;

const VERB: &str = "explain.id";
type Fields = BTreeMap<String, JsonValue>;
type Archive = (ContextRef, Digest, Fields);

impl ServiceNode {
    fn evidence_missing(&self, anchor: Option<&str>) -> ServiceReply {
        let refusal = Refusal::new(
            201, "NoClaimInDomain",
            "RecordNotFound: Requested record was not found or is not visible at the served cut.",
            vec![], vec![],
        ).expect("registered missing-record refusal");
        ServiceReply {
            envelope: Envelope::from_outcome(VERB, anchor.map(str::to_owned), self.mode, Err(refusal))
                .expect("validated evidence cut"),
            exit: ExitCode::DomainLaw,
            human: "Requested record was not found or is not visible at the served cut.".into(),
        }
    }

    pub(super) fn explain_screen_evidence(
        &self, session: &VerifiedSession, args: &Fields, id: &str,
    ) -> ServiceReply {
        if !session.roles.contains(&ServiceRoleCap::OperatorRead) {
            return self.evidence_missing(self.latest_anchor_id.as_deref());
        }
        let requested = match optional_opt_str_arg(args, "as_of") {
            Ok(value) => value,
            Err(reason) => return self.reply_refusal(VERB, 201, "InvalidAsOf", reason, ExitCode::Usage, vec![]),
        };
        let selected = requested.as_deref().or(self.latest_anchor_id.as_deref());
        let Some(anchor) = selected.and_then(|anchor| self.anchor_at(anchor)) else {
            return self.reply_refusal(VERB, 201, "UnknownAnchor",
                "The requested evidence cut is unavailable.", ExitCode::DomainLaw, vec![]);
        };
        let missing = || self.evidence_missing(Some(&anchor.anchor_id));

        let cap = anchor.contexts.get(&ContextId::CellScr).map_or(0, |head| head.seq);
        let (kind, archive, inputs) = if id.starts_with("pkt_") {
            ("evidence_packet", self.find_committed_packet_at(session, id, cap), "facts")
        } else {
            ("ratebase_screen", self.find_committed_screen_at(session, id, cap), "filing_inputs")
        };
        let Some((commit, root, body)) = archive else { return missing(); };
        let mut data = BTreeMap::from([
            ("kind".into(), JsonValue::string(kind)),
            ("id".into(), JsonValue::string(id)),
            ("found_live".into(), JsonValue::Bool(true)),
            ("owning_context".into(), JsonValue::string("CELL-SCR (BD-092)")),
            ("cell_scr_seq".into(), JsonValue::unsigned(commit.seq)),
            ("batch_digest".into(), JsonValue::string(commit.digest.to_hex())),
            ("cas_blake3".into(), JsonValue::string(root.to_hex())),
        ]);
        for key in ["cut_anchor_id", "cut_anchor_digest", "cell_fil_seq", "company_id",
            "report_year", "recipe", "screen_ref", "screen_cell_scr_seq", "screen_cas_blake3"] {
            if let Some(value) = body.get(key) {
                data.insert(key.to_owned(), value.clone());
            }
        }
        if let Some(source_anchor) = body.get("anchor").filter(|_| kind == "evidence_packet") {
            data.insert("cut_anchor_id".into(), source_anchor.clone());
        }
        if let Some(JsonValue::Array(rows)) = body.get(inputs) {
            let ids: Option<BTreeSet<&str>> = rows.iter()
                .map(|row| row.get("fact_id")?.as_str()).collect();
            let Some(ids) = ids else { return missing(); };
            data.insert("filing_fact_ids".into(), JsonValue::Array(ids.into_iter().map(JsonValue::string).collect()));
        }
        #[cfg(feature = "m0")]
        if kind == "evidence_packet"
            && body.get("result_schema").and_then(JsonValue::as_str)
                == Some(crate::ror_compute::RETURN_PACKET_SCHEMA)
        {
            // The archive reader has checked both the current source scope and
            // the separate grant for these complete packet bytes. Expose the
            // immutable reviewer payload through the existing read verb.
            for key in ["state", "cause", "metric", "screen_only", "reporting"] {
                if let Some(value) = body.get(key) { data.insert(key.into(), value.clone()); }
            }
            data.insert("packet".into(), JsonValue::Object(body));
        }
        self.reply_ok(VERB, Some(anchor.anchor_id.clone()), data, format!("Evidence for {id}"))
    }

    /// Bind the packet, its preceding screen and their exact archived bytes before
    /// returning the receipt. Replay and explanation share this disclosure check.
    #[cfg(feature = "m0")]
    pub(super) fn find_committed_packet_at(
        &self, session: &VerifiedSession, id: &str, cap: u64,
    ) -> Option<Archive> {
        for batch in self.ledger.batches_for(ContextId::CellScr).iter().take_while(|batch| batch.seq <= cap) {
            if let Some(delta) = batch.deltas.iter().find(|delta| delta.kind == "packet.ratebase" && delta.subject == id) {
                return self.visible_packet_delta(session, batch, delta);
            }
        }
        None
    }

    #[cfg(feature = "m0")]
    pub(crate) fn visible_packet_delta(
        &self, session: &VerifiedSession, batch: &fpline_ledger::LedgerBatch, delta: &DeltaRecord,
    ) -> Option<Archive> {
        let suffix = delta.subject.strip_prefix("pkt_")?;
        if suffix.len() != 16 { return None; }
        let root = delta.cas_root?;
        if !root.to_hex().starts_with(suffix) { return None; }
        let JsonValue::Object(mut body) = json::parse(&delta.payload).ok()? else { return None; };
        body.retain(|key, _| !key.starts_with("_idem_"));
        let screen_id = body.get("screen_ref")?.as_str()?;
        let (screen_ref, screen_root, screen) = self.find_committed_screen_at(
            session, screen_id, batch.seq.checked_sub(1)?,
        )?;
        if delta.refs.as_slice() != [screen_ref]
            || json_u64(body.get("screen_cell_scr_seq")?)? != screen_ref.seq
            || Digest::parse_hex(body.get("screen_cas_blake3")?.as_str()?).ok()? != screen_root
            || body.get("anchor")? != screen.get("cut_anchor_id")?
            || body.get("cut_anchor_digest")? != screen.get("cut_anchor_digest")?
        { return None; }

        if body.contains_key("result_schema") {
            let result = crate::ror_compute::return_packet_fields(&screen)?;
            if result.iter().any(|(key, expected)| body.get(key) != Some(expected))
                || body.get("schema")?.as_str()? != "fpline.packet.ratebase/1"
                || body.get("status")?.as_str()? != "screen-only-internal-draft"
                || body.get("source_evidence_schema")? != screen.get("source_evidence_schema")?
                || body.get("company_id")? != screen.get("company_id")?
                || body.get("report_year")? != screen.get("report_year")?
                || body.get("cell_fil_seq")? != screen.get("cell_fil_seq")?
                || body.get("fact_scope")?.as_str()? != "declared_return_population"
                || body.get("facts")? != screen.get("filing_inputs")?
            { return None; }
            let JsonValue::Array(facts) = body.get("facts")? else { return None; };
            if json_u64(body.get("fact_count")?)? != facts.len() as u64 { return None; }
            // Older packets retain their original bytes and metadata-only
            // rendering. This version's full render accepts no extra claim or
            // rank field outside the exact source-derived contract.
            if body.keys().any(|key| !result.contains_key(key) && !matches!(key.as_str(),
                "schema" | "status" | "anchor" | "cut_anchor_digest" | "cell_fil_seq"
                | "company_id" | "report_year" | "prepared_by" | "summary_note"
                | "fact_count" | "facts" | "fact_scope" | "source_evidence_schema"
                | "title" | "screen_ref" | "screen_cell_scr_seq" | "screen_cas_blake3"
                | "write_key_digest" | "decision_header_id" | "decision_header_digest"
                | "decision_header"))
            { return None; }
        }

        let is_originator = body.get("prepared_by").and_then(JsonValue::as_str)
            == Some(session.principal_id.as_str());
        let bytes = json::encode_object(&body).ok()?;
        let source_packet = body.contains_key("source_evidence_schema")
            || screen.contains_key("source_evidence_schema")
            || self.has_filing_reads();
        if source_packet {
            self.reproject_packet_archive(session, screen_id, screen_ref, &screen, &bytes)?;
        } else if !is_originator {
            return None;
        }
        let (_, stored) = self.cas.get_verified(root).ok()?;
        if stored != bytes { return None; }
        Some((ContextRef { context: ContextId::CellScr, seq: batch.seq, digest: batch.digest() }, root, body))
    }

    #[cfg(not(feature = "m0"))]
    pub(super) fn find_committed_packet_at(&self, _: &VerifiedSession, _: &str, _: u64) -> Option<Archive> {
        None
    }

    pub(super) fn explain_filing_evidence(
        &self, session: &VerifiedSession, args: &Fields, id: &str,
    ) -> ServiceReply {
        if !session.roles.contains(&ServiceRoleCap::OperatorRead) {
            return self.evidence_missing(self.latest_anchor_id.as_deref());
        }
        let cut = match self.filing_read_cut(session, VERB, args, false) {
            Ok(cut) => cut,
            Err(reply) => return *reply,
        };
        let missing = || self.evidence_missing(Some(&cut.anchor_id));
        let mut data = BTreeMap::from([
            ("id".into(), JsonValue::string(id)),
            ("kind".into(), JsonValue::string("filing_fact")),
            ("owning_context".into(), JsonValue::string("CELL-FIL (BD-035)")),
            ("found_live".into(), JsonValue::Bool(true)),
        ]);
        #[cfg(feature = "m0")]
        if crate::filing_access::is_extracted_fact_id(id) {
            use fpline_claim::Projected;
            let view = match self.read_extracted_filing_at(session, id, &cut.anchor_id, None, None, VERB) {
                Ok(Projected::Visible(view)) => view,
                Ok(Projected::Redacted { digest, lane }) => {
                    let redacted = BTreeMap::from([
                        ("visibility".into(), JsonValue::string("redacted")),
                        ("digest".into(), JsonValue::string(digest.to_hex())),
                        ("lane".into(), JsonValue::string(lane.to_hex())),
                    ]);
                    return self.reply_ok(VERB, Some(cut.anchor_id), redacted, "Filing content is restricted.".into());
                }
                Err(reply) if reply.exit == ExitCode::Degraded => return self.filing_reply_at_cut(*reply, &cut),
                Ok(Projected::NotFound) | Err(_) => return missing(),
            };
            data.extend([
                ("record_kind".into(), JsonValue::string("source_extracted_filing")),
                ("form_kind".into(), crate::filing_wire::form(&view.fact.key().cell.form)),
                ("filing_id".into(), JsonValue::string(view.fact.filing_id().as_str())),
                ("filing_act".into(), JsonValue::string(view.fact.filing_act().to_string())),
                ("issuer_vintage".into(), crate::filing_wire::vintage(view.fact.key().vintage)),
                ("schedule".into(), JsonValue::string(&view.provenance.address.page)),
                ("line_code".into(), JsonValue::string(&view.provenance.address.line)),
                ("cell_fil_seq".into(), JsonValue::unsigned(view.committed.seq)),
                ("cell_src_seq".into(), JsonValue::unsigned(view.capture.seq)),
                ("source_sha256".into(), JsonValue::string(view.fact.source_sha256().to_hex())),
                ("source_cas_digest".into(), JsonValue::string(view.raw_cas_root.to_hex())),
                ("fact_cas_digest".into(), JsonValue::string(view.fact_cas_root.to_hex())),
                ("admission_cas_digest".into(), JsonValue::string(view.admission_cas_root.to_hex())),
                ("availability_witness_cas_digest".into(), JsonValue::string(view.witness_cas_root.to_hex())),
            ]);
            return self.reply_ok(VERB, Some(cut.anchor_id), data, format!("Source evidence for {id}"));
        }
        // Scalar identifiers can refer to several revisions. Resolve the last
        // revision at this exact cut using the same ledger/CAS checks as filing.get.
        let args = BTreeMap::from([
            ("fact_id".into(), JsonValue::string(id)),
            ("as_of".into(), JsonValue::string(&cut.anchor_id)),
            ("vintage".into(), JsonValue::string("latest-at-cut")),
        ]);
        let reply = self.handle_filing_get(session, &args);
        if reply.exit == ExitCode::Degraded {
            let refusal = self.reply_refusal(VERB, 542, "FilingEvidenceUnavailable",
                "The filing evidence could not be verified at the served cut.", ExitCode::Degraded, vec![]);
            return self.filing_reply_at_cut(refusal, &cut);
        }
        if reply.exit != ExitCode::Ok { return missing(); }
        for key in ["company_id", "form_kind", "report_year", "amount_unit", "cell_fil_seq",
            "schedule", "line_code", "source_cas_digest"] {
            if let Some(value) = reply.envelope.data().get(key) {
                data.insert(key.to_owned(), value.clone());
            }
        }
        self.reply_ok(VERB, Some(cut.anchor_id), data, format!("Filing evidence for {id}"))
    }
}
