use super::*;

type Fields = BTreeMap<String, J>;
fn text(s: impl ToString) -> J {
    J::string(s.to_string())
}
fn number(s: impl ToString) -> J {
    J::Number(s.to_string())
}
fn string<'a>(args: &'a Fields, name: &str) -> Result<Option<&'a str>> {
    match args.get(name) {
        None | Some(J::Null) => Ok(None),
        Some(J::String(s)) if !s.is_empty() => Ok(Some(s)),
        _ => Err(Error::Support),
    }
}
fn positive(args: &Fields, name: &str, default: usize) -> Result<usize> {
    match args.get(name) {
        None | Some(J::Null) => Ok(default),
        Some(J::Number(s)) => s
            .parse::<usize>()
            .ok()
            .filter(|n| n.to_string() == *s)
            .ok_or(Error::Support),
        _ => Err(Error::Support),
    }
}
enum Read<'a> {
    Right(RuntimeId),
    Ladder {
        cid: &'a str,
        quarter: CivilDate,
        policy: Option<Vintage>,
    },
    Events {
        cid: &'a str,
        months: u16,
        policy: Option<Vintage>,
        offset: usize,
        limit: usize,
    },
}
impl<'a> Read<'a> {
    fn parse(verb: &str, args: &'a Fields) -> Result<Self> {
        let as_of = string(args, "as_of")?;
        if verb == "firm.ladder.show" {
            if args
                .keys()
                .any(|key| !matches!(key.as_str(), "cid" | "as_of" | "anchor" | "vintage_policy"))
            {
                return Err(Error::Support);
            }
            let cid = string(args, "cid")?
                .filter(|s| cid_valid(s))
                .ok_or(Error::Support)?;
            let quarter = ladder::quarter(as_of.ok_or(Error::Support)?)?;
            let policy = match string(args, "vintage_policy")? {
                None => None,
                Some("latest-at-cut") => Some(Vintage::LatestAtCut),
                Some("originally-filed") => Some(Vintage::OriginallyFiled),
                Some(_) => return Err(Error::Support),
            };
            return Ok(Self::Ladder {
                cid,
                quarter,
                policy,
            });
        }
        if verb == "firm.right.show" {
            if args
                .keys()
                .any(|k| !matches!(k.as_str(), "right_id" | "as_of"))
            {
                return Err(Error::Support);
            }
            let raw = string(args, "right_id")?.ok_or(Error::Support)?;
            if !raw
                .strip_prefix("cr_")
                .is_some_and(|d| Digest::parse_hex(d).is_ok())
            {
                return Err(Error::Support);
            }
            return Ok(Self::Right(
                RuntimeId::parse(raw).map_err(|_| Error::Support)?,
            ));
        }
        if verb != "firm.event.list"
            || args.keys().any(|k| {
                !matches!(
                    k.as_str(),
                    "cid" | "as_of" | "horizon" | "vintage_policy" | "limit" | "row_offset"
                )
            })
        {
            return Err(Error::Support);
        }
        let cid = string(args, "cid")?
            .filter(|s| cid_valid(s))
            .ok_or(Error::Support)?;
        let value = string(args, "horizon")?.ok_or(Error::Support)?;
        let months = value
            .strip_suffix('m')
            .and_then(|s| s.parse::<u16>().ok())
            .filter(|m| *m > 0 && format!("{m}m") == value)
            .ok_or(Error::Support)?;
        let policy = match string(args, "vintage_policy")? {
            None => None,
            Some("latest-at-cut") => Some(Vintage::LatestAtCut),
            Some("originally-filed") => Some(Vintage::OriginallyFiled),
            Some(s) => {
                let d = s.parse::<CivilDate>().map_err(|_| Error::Support)?;
                if d.day() != 1 || !matches!(d.month(), 1 | 4 | 7 | 10) {
                    return Err(Error::Support);
                }
                Some(Vintage::Quarter(d))
            }
        };
        let limit = positive(args, "limit", 128)?;
        let offset = positive(args, "row_offset", 0)?;
        if !(1..=256).contains(&limit) || (offset > 0 && as_of.is_none()) {
            return Err(Error::Support);
        }
        Ok(Self::Events {
            cid,
            months,
            policy,
            offset,
            limit,
        })
    }
}

impl History {
    fn select(
        &self,
        node: &ServiceNode,
        view: &ViewContext<'_>,
        cut: &QueryCut,
        policy: Option<Vintage>,
        includes: impl Fn(&Edition) -> bool,
    ) -> Result<&Edition> {
        let mut candidate: Option<&Edition> = None;
        let mut future = None;
        for e in &self.editions {
            if !includes(e)
                || matches!(policy,Some(Vintage::Quarter(q)) if e.quarter!=q)
                || policy == Some(Vintage::OriginallyFiled) && !e.original
            {
                continue;
            }
            if e.cut.sequence() > cut.sequence() || e.cut.at() > cut.at() {
                future.get_or_insert(e);
                continue;
            }
            if let Some(previous) = candidate
                && policy.is_none()
            {
                // Even ambiguity discloses that two editions exist. Check
                // both metadata grants before reporting that distinction.
                previous.guard_metadata(node, view)?;
                e.guard_metadata(node, view)?;
                return Err(Error::Vintage);
            }
            candidate = Some(e);
        }
        if let Some(visible) = candidate {
            return Ok(visible);
        }
        if let Some(later) = future {
            later.guard_metadata(node, view)?;
            return Err(Error::Future);
        }
        Err(Error::Unavailable)
    }
}
impl Edition {
    fn guard_metadata(&self, node: &ServiceNode, view: &ViewContext<'_>) -> Result<()> {
        fpline_firm::access(
            node.sessions.active_world(),
            &self.material,
            self.digest,
            view,
        )?;
        let sources = self.inputs.iter().collect::<Vec<_>>();
        if !matches!(
            harvest_store::guard_source_inputs(&node.ledger, &sources, view),
            Ok(Projected::Visible(()))
        ) {
            return Err(Error::Grant);
        }
        Ok(())
    }
    pub(super) fn checked(&self, node: &ServiceNode, view: &ViewContext<'_>) -> Result<()> {
        self.guard_metadata(node, view)?;
        let anchor = node
            .anchor_at(self.cut.anchor().as_str())
            .ok_or(Error::Replay)?;
        let sources = self.inputs.iter().collect::<Vec<_>>();
        let mut ready = BTreeMap::new();
        for input in &sources {
            if !harvest_store::source_at_cut(&node.ledger, input, anchor, self.cut.at(), &mut ready)
                .map_err(|_| Error::Replay)?
            {
                return Err(Error::Future);
            }
        }
        let Projected::Visible(verified) =
            harvest_store::project_source_inputs(&node.ledger, &node.cas, &sources, view)
                .map_err(|_| Error::Replay)?
        else {
            return Err(Error::Grant);
        };
        if verified.len() != sources.len()
            || verified
                .first()
                .is_none_or(|v| v.source_key != fpline_harvest::ebb_ioc::SOURCE)
        {
            return Err(Error::Replay);
        }
        if let Data::Assembled(cal) = &self.data {
            cal.check_inv_trf_04(&self.rights, self.cut.at().unix_seconds())
                .map_err(event_error)?;
        }
        Ok(())
    }
    fn info(&self) -> Fields {
        let mut gaps = BTreeMap::<String, usize>::new();
        for reason in self.refused.values() {
            *gaps.entry(reason.code().to_string()).or_default() += 1;
        }
        BTreeMap::from([
            ("snapshot".into(), text(self.digest)),
            ("source_anchor".into(), text(self.cut.anchor().as_str())),
            ("source_sequence".into(), number(self.cut.sequence())),
            ("as_known".into(), number(self.cut.at().unix_seconds())),
            ("quarter".into(), text(self.quarter)),
            (
                "at_admission".into(),
                text(if self.historical {
                    "historical"
                } else {
                    "current"
                }),
            ),
            ("rejected_details".into(), number(self.refused.len())),
            (
                "refusals".into(),
                J::Object(gaps.into_iter().map(|(key, n)| (key, number(n))).collect()),
            ),
        ])
    }
}
pub(super) fn render(event: &PositionEvent) -> Result<J> {
    let fields = crate::domain_verbs::encode_position_event_map(event);
    if fields.get("event_id").and_then(J::as_str) != Some(&event.event_id) {
        return Err(Error::Replay);
    }
    Ok(J::Object(fields))
}
fn title(e: Error) -> &'static str {
    match e {
        Error::Support => "SupportMismatch",
        Error::Oversubscribed => "RightsOversubscribed",
        Error::Basis => "BasisMismatch",
        Error::DayBoundary => "GasDayBoundaryMismatch",
        Error::OutsideEnvelope => "OutsideValidity",
        Error::KeyConflict => "KeyConflict",
        Error::AboveCap => "ReleaseAboveCap",
        Error::NotHighestBid => "AwardNotHighestBid",
        Error::Unposted => "ReleaseWithoutPosting",
        Error::Hiatus => "RolloverWithin28Days",
        Error::RofrRefused => "RofrRefused",
        Error::RofrIneligible => "RofrIneligible",
        Error::SegmentationRefused => "SegmentationRefused",
        Error::Withholding => "CapacityWithholding",
        Error::BeforeCertificate => "ServiceBeforeCertificate",
        Error::BelowEpsq => "BelowEpsq",
        Error::Supersession => "EditNotSupersede",
        Error::Orphan => "OrphanRight",
        Error::Unavailable => "NoClaimInDomain",
        Error::Future => "AvailabilityLookahead",
        Error::Vintage => "VintageUnspecified",
        Error::Authority => "LegalStatusInsufficient",
        Error::Stale => "StaleSource",
        Error::Schema => "SchemaDrift",
        Error::World => "WorldMismatch",
        Error::Terms => "TermsUnresolved",
        Error::Robots => "RobotsDisallowed",
        Error::Wall => "AccessControlPresent",
        Error::Grant => "GrantConditionsExceeded",
        Error::Cease => "CeaseActive",
        Error::Quarantine => "ToolRoutingInData",
        Error::Replay => "ReplayMismatch",
        Error::Grammar => "TermInadmissible",
    }
}

impl Pilot {
    fn read(
        &self,
        node: &ServiceNode,
        read: Read<'_>,
        cut: &QueryCut,
        view: &ViewContext<'_>,
    ) -> Result<(Fields, String)> {
        if view.viewer.world() != &self.world {
            return Err(Error::World);
        }
        if cut.at() > view.viewer.at() {
            return Err(Error::Future);
        }
        match read {
            Read::Right(id) => {
                let history = self
                    .issuers
                    .values()
                    .find(|h| h.editions.iter().any(|e| e.rights.contains(id.as_str())))
                    .ok_or(Error::Unavailable)?;
                let edition =
                    history.select(node, view, cut, None, |e| e.rights.contains(id.as_str()))?;
                let mut data = Fields::new();
                let mut last = None;
                let mut count = 0;
                edition.visit(node, history, view, Some(&id), |row| {
                    let events = store::events(&row)?;
                    count = events.len();
                    last = events.iter().find(|e| e.kind == "expiry").map(|e| e.start);
                    let J::Object(fields) = row else {
                        return Err(Error::Replay);
                    };
                    data.extend(fields);
                    Ok(())
                })?;
                let last = last.ok_or(Error::Orphan)?;
                data.extend(edition.info());
                Ok((
                    data,
                    format!(
                        "{} • reported last service day {last} • {count} dated event(s)",
                        id.as_str()
                    ),
                ))
            }
            Read::Ladder {
                cid,
                quarter,
                policy,
            } => {
                let history = self.issuers.get(cid).ok_or_else(|| {
                    self.gap(cid, Route::PostedIndex)
                        .unwrap_or(Error::Unavailable)
                })?;
                // A quarter constrains the reporting period. An amendment
                // within that quarter still needs a vintage selection.
                let edition = history.select(node, view, cut, policy, |e| e.quarter == quarter)?;
                let (fields, summary) = edition.ladder(node, history, view, cid, cut)?;
                let mut data = edition.info();
                data.extend(fields);
                Ok((data, summary))
            }
            Read::Events {
                cid,
                months,
                policy,
                offset,
                limit,
            } => {
                let history = self.issuers.get(cid).ok_or_else(|| {
                    self.gap(cid, Route::PostedIndex)
                        .unwrap_or(Error::Unavailable)
                })?;
                let edition = history.select(node, view, cut, policy, |_| true)?;
                // Re-authorize all material, including joins and predecessor
                // restrictions, before opening any source bytes or reporting a count.
                let start = cut.at().to_utc().map_err(|_| Error::Support)?.date();
                let end = fpline_firm::horizon_end(start, months)?;
                let mut events = Vec::new();
                edition.visit(node, history, view, None, |row| {
                    for event in store::events(&row)? {
                        if event.start < end && event.until > start {
                            events.push(event);
                        }
                    }
                    Ok(())
                })?;
                events.sort_by(|a, b| (a.start, &a.id).cmp(&(b.start, &b.id)));
                if offset > events.len() {
                    return Err(Error::Support);
                }
                let finish = offset.saturating_add(limit).min(events.len());
                let mut summary = format!(
                    "{} dated event(s) from {start} through {end} (exclusive), {} rejected detail(s)",
                    events.len(),
                    edition.refused.len()
                );
                let page = events[offset..finish]
                    .iter()
                    .map(|e| {
                        summary.push_str(&format!("\n{}  {}  {}", e.start, e.kind, e.right));
                        e.value.clone()
                    })
                    .collect::<Vec<_>>();
                let mut data = edition.info();
                data.extend([
                    ("cid".into(), text(cid)),
                    ("from".into(), text(start)),
                    ("until_exclusive".into(), text(end)),
                    ("total".into(), number(events.len())),
                    ("offset".into(), number(offset)),
                    (
                        "next_offset".into(),
                        if finish < events.len() {
                            number(finish)
                        } else {
                            J::Null
                        },
                    ),
                    ("events".into(), J::Array(page)),
                ]);
                Ok((data, summary))
            }
        }
    }
}

impl ServiceNode {
    pub(crate) fn handle_firm(
        &self,
        session: &VerifiedSession,
        verb: &str,
        args: &Fields,
    ) -> ServiceReply {
        if let Err(e) = self
            .sessions
            .require_role(session, ServiceRoleCap::OperatorRead)
        {
            return self.reply_auth_err(verb, &e);
        }
        // Ladder --as-of is a filing quarter. Only --anchor is a retained
        // knowledge cut. Never use the start of the quarter as a ledger clock.
        let mut knowledge = Fields::new();
        let cut_args = if verb == "firm.ladder.show" {
            if let Some(anchor) = args.get("anchor") {
                knowledge.insert("as_of".into(), anchor.clone());
            }
            &knowledge
        } else {
            args
        };
        let cut = match self.filing_read_cut(session, verb, cut_args, false) {
            Ok(c) => c,
            Err(e) => return *e,
        };
        let fail = |e: Error| {
            let reason = match e {
                Error::Vintage if verb == "firm.ladder.show" => {
                    "Several filings cover this quarter. Supply --vintage-policy latest-at-cut or originally-filed."
                }
                Error::Support if verb == "firm.ladder.show" => {
                    "Use --cid C followed by six digits and --as-of YYYYQn. Only compatible posted daily transport quantities can be combined."
                }
                Error::Vintage => {
                    "Multiple editions are visible. Supply --vintage-policy latest-at-cut, originally-filed or a quarter start."
                }
                Error::Future => "The source was unavailable at this knowledge cut.",
                Error::Unavailable => {
                    "No admitted right or posting is available for that selection."
                }
                Error::Grant => "The current disclosure grant does not permit this read.",
                Error::Support => {
                    "Use a single right ID or a CID and positive month horizon. Pin the anchor for continuation pages."
                }
                _ => "The requested source or commercial term could not be admitted.",
            };
            let exit = if matches!(e.code(),300..=499|600..=699) {
                ExitCode::Authorization
            } else {
                ExitCode::DomainLaw
            };
            self.filing_reply_at_cut(
                self.reply_refusal_for(
                    Some(session),
                    Some("CELL-SRC"),
                    verb,
                    e.code(),
                    title(e),
                    reason,
                    exit,
                    vec![],
                ),
                &cut,
            )
        };
        let result = self.with_filing_read_context(session, verb, |_, _, view, _, _| {
            let read = Read::parse(verb, args)?;
            let pilot = self.firm.as_ref().ok_or(Error::Unavailable)?;
            let anchor = self.anchor_at(&cut.anchor_id).ok_or(Error::Replay)?;
            let cap = anchor
                .contexts
                .get(&ContextId::CellSrc)
                .map_or(0, |head| head.seq);
            let at = Instant::from_unix_seconds(
                self.anchor_observed_at(&cut.anchor_id)
                    .ok_or(Error::Replay)?,
            );
            let query = QueryCut::new(
                RuntimeId::parse(&cut.anchor_id).map_err(|_| Error::Replay)?,
                cap,
                at,
            )
            .map_err(|_| Error::Replay)?;
            pilot.read(self, read, &query, view)
        });
        match result {
            Err(r) => self.filing_reply_at_cut(*r, &cut),
            Ok(Err(e)) => fail(e),
            Ok(Ok((data, human))) => {
                if json::encode_object(&data).map_or(true, |bytes| bytes.len() > 768 * 1024) {
                    return fail(Error::Support);
                }
                self.reply_ok(verb, Some(cut.anchor_id.clone()), data, human)
            }
        }
    }
}
