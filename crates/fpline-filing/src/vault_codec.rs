//! Pure wire codecs for the private forecast vault and position-event records (`BD-954`).

use fpline_core::Digest;
use fpline_formats::json::{Value, encode_sorted, parse};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MixtureCompWire {
    Atom { v_bits: u64, w_bits: u64 },
    Gauss { m_bits: u64, s_bits: u64, w_bits: u64 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ForecastLawWire {
    Gaussian { quantity: String, unit: String, mean_bits: u64, std_dev_bits: u64 },
    Interval { quantity: String, unit: String, lower_bits: u64, upper_bits: u64, alpha_bits: u64 },
    Bernoulli { event: String, probability_bits: u64 },
    Mixture { quantity: String, unit: String, components: Vec<MixtureCompWire>, atoms_bits: Vec<u64> },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ForecastVaultEntryWire {
    pub registration_id: Option<String>,
    pub question_id: String,
    pub respondent_id: String,
    pub anchor_id: String,
    pub author_principal: String,
    pub estimand: String,
    pub target_start_unix_secs: i64,
    pub disclosure_search_rule: String,
    pub law: ForecastLawWire,
    pub source_digests: Vec<Digest>,
    pub is_nowcast_at_issue: bool,
    pub nonce_bytes: [u8; 32],
    pub commitment_digest: Option<Digest>,
    pub registrar_principal: String,
    pub resolved: bool,
    pub resolution_digest: Option<Digest>,
}

fn parse_bits_u64(obj: &Value, key: &str) -> Result<u64, String> {
    obj.get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("vault entry missing {key}"))?
        .parse::<u64>()
        .map_err(|_| format!("invalid u64 bits for {key}"))
}

fn parse_u64_num(v: &Value) -> Option<u64> {
    let raw = match v {
        Value::Number(s) => s.trim(),
        _ => return None,
    };
    if raw.is_empty()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || (raw.len() > 1 && raw.starts_with('0'))
    {
        return None;
    }
    raw.parse().ok()
}

fn parse_i64_field(v: &Value, key: &str) -> Option<i64> {
    let raw = match v.get(key)? {
        Value::Number(s) | Value::String(s) => s.trim(),
        _ => return None,
    };
    let rest = raw.strip_prefix('-').unwrap_or(raw);
    if rest.is_empty()
        || !rest.bytes().all(|b| b.is_ascii_digit())
        || (rest.len() > 1 && rest.starts_with('0'))
        || raw == "-0"
    {
        return None;
    }
    raw.parse().ok()
}

pub fn encode_forecast_vault_json(entries: &[ForecastVaultEntryWire]) -> Result<Vec<u8>, String> {
    let mut items = Vec::with_capacity(entries.len());
    for e in entries {
        let law_obj = match &e.law {
            ForecastLawWire::Gaussian { quantity, unit, mean_bits, std_dev_bits } => Value::Object(vec![
                ("kind".into(), Value::string("gaussian")),
                ("quantity".into(), Value::string(quantity)),
                ("unit".into(), Value::string(unit)),
                ("mean_bits".into(), Value::string(mean_bits.to_string())),
                ("std_dev_bits".into(), Value::string(std_dev_bits.to_string())),
            ]),
            ForecastLawWire::Interval { quantity, unit, lower_bits, upper_bits, alpha_bits } => Value::Object(vec![
                ("kind".into(), Value::string("interval")),
                ("quantity".into(), Value::string(quantity)),
                ("unit".into(), Value::string(unit)),
                ("lower_bits".into(), Value::string(lower_bits.to_string())),
                ("upper_bits".into(), Value::string(upper_bits.to_string())),
                ("alpha_bits".into(), Value::string(alpha_bits.to_string())),
            ]),
            ForecastLawWire::Bernoulli { event, probability_bits } => Value::Object(vec![
                ("kind".into(), Value::string("bernoulli")),
                ("event".into(), Value::string(event)),
                ("probability_bits".into(), Value::string(probability_bits.to_string())),
            ]),
            ForecastLawWire::Mixture { quantity, unit, components, atoms_bits } => {
                let comps = components
                    .iter()
                    .map(|c| match c {
                        MixtureCompWire::Atom { v_bits, w_bits } => Value::Object(vec![
                            ("t".into(), Value::string("atom")),
                            ("v".into(), Value::string(v_bits.to_string())),
                            ("w".into(), Value::string(w_bits.to_string())),
                        ]),
                        MixtureCompWire::Gauss { m_bits, s_bits, w_bits } => Value::Object(vec![
                            ("t".into(), Value::string("gauss")),
                            ("m".into(), Value::string(m_bits.to_string())),
                            ("s".into(), Value::string(s_bits.to_string())),
                            ("w".into(), Value::string(w_bits.to_string())),
                        ]),
                    })
                    .collect();
                let atoms = atoms_bits.iter().map(|b| Value::string(b.to_string())).collect();
                Value::Object(vec![
                    ("kind".into(), Value::string("mixture")),
                    ("quantity".into(), Value::string(quantity)),
                    ("unit".into(), Value::string(unit)),
                    ("components".into(), Value::Array(comps)),
                    ("atoms".into(), Value::Array(atoms)),
                ])
            }
        };
        let mut obj = vec![
            ("question_id".into(), Value::string(&e.question_id)),
            ("respondent_id".into(), Value::string(&e.respondent_id)),
            ("anchor_id".into(), Value::string(&e.anchor_id)),
            ("author_principal".into(), Value::string(&e.author_principal)),
            ("estimand".into(), Value::string(&e.estimand)),
            (
                "target_start_unix_secs".into(),
                Value::unsigned(u64::try_from(e.target_start_unix_secs).unwrap_or(0)),
            ),
            ("disclosure_search_rule".into(), Value::string(&e.disclosure_search_rule)),
            ("law".into(), law_obj),
            (
                "source_digests".into(),
                Value::Array(e.source_digests.iter().map(|d| Value::string(d.to_hex())).collect()),
            ),
            ("is_nowcast_at_issue".into(), Value::Bool(e.is_nowcast_at_issue)),
            ("nonce_hex".into(), Value::string(fpline_formats::hex::encode(&e.nonce_bytes))),
            ("registrar_principal".into(), Value::string(&e.registrar_principal)),
            ("resolved".into(), Value::Bool(e.resolved)),
        ];
        if let Some(ref rid) = e.registration_id {
            obj.push(("registration_id".into(), Value::string(rid)));
        }
        if let Some(cd) = e.commitment_digest {
            obj.push(("commitment_digest".into(), Value::string(cd.to_hex())));
        }
        if let Some(rd) = e.resolution_digest {
            obj.push(("resolution_digest".into(), Value::string(rd.to_hex())));
        }
        items.push(Value::Object(obj));
    }
    let doc = Value::Object(vec![
        ("schema".into(), Value::string("fpline.forecast_vault/1")),
        ("entries".into(), Value::Array(items)),
    ]);
    let mut bytes = encode_sorted(&doc).map_err(|e| format!("encode forecast vault: {e}"))?;
    bytes.push(b'\n');
    Ok(bytes)
}

pub fn decode_forecast_vault_json(raw: &[u8]) -> Result<Vec<ForecastVaultEntryWire>, String> {
    let val = parse(raw).map_err(|e| format!("parse forecast vault: {e}"))?;
    let Some(Value::Array(entries)) = val.get("entries") else {
        return Err("forecast vault missing entries array".into());
    };
    fn gstr<'a>(obj: &'a Value, k: &str, msg: &'static str) -> Result<&'a str, String> {
        obj.get(k).and_then(Value::as_str).ok_or_else(|| msg.to_owned())
    }
    let mut out = Vec::with_capacity(entries.len());
    for item in entries {
        let question_id = gstr(item, "question_id", "vault entry missing question_id")?.to_owned();
        let respondent_id = gstr(item, "respondent_id", "vault entry missing respondent_id")?.to_owned();
        let anchor_id = gstr(item, "anchor_id", "vault entry missing anchor_id")?.to_owned();
        let author_principal =
            gstr(item, "author_principal", "vault entry missing author_principal")?.to_owned();
        let estimand = gstr(item, "estimand", "vault entry missing estimand")?.to_owned();
        let disclosure_search_rule =
            gstr(item, "disclosure_search_rule", "vault entry missing disclosure_search_rule")?
                .to_owned();
        let target_start_unix_secs = item
            .get("target_start_unix_secs")
            .and_then(parse_u64_num)
            .and_then(|v| i64::try_from(v).ok())
            .ok_or("vault entry missing target_start_unix_secs")?;
        let is_nowcast_at_issue = matches!(item.get("is_nowcast_at_issue"), Some(Value::Bool(true)));
        let law_val = item.get("law").ok_or("vault entry missing law")?;
        let law = match gstr(law_val, "kind", "vault law missing kind")? {
            "gaussian" => ForecastLawWire::Gaussian {
                quantity: gstr(law_val, "quantity", "vault gaussian missing quantity")?.to_owned(),
                unit: gstr(law_val, "unit", "vault gaussian missing unit")?.to_owned(),
                mean_bits: parse_bits_u64(law_val, "mean_bits")?,
                std_dev_bits: parse_bits_u64(law_val, "std_dev_bits")?,
            },
            "interval" => ForecastLawWire::Interval {
                quantity: gstr(law_val, "quantity", "vault interval missing quantity")?.to_owned(),
                unit: gstr(law_val, "unit", "vault interval missing unit")?.to_owned(),
                lower_bits: parse_bits_u64(law_val, "lower_bits")?,
                upper_bits: parse_bits_u64(law_val, "upper_bits")?,
                alpha_bits: parse_bits_u64(law_val, "alpha_bits")?,
            },
            "bernoulli" => ForecastLawWire::Bernoulli {
                event: gstr(law_val, "event", "vault bernoulli missing event")?.to_owned(),
                probability_bits: parse_bits_u64(law_val, "probability_bits")?,
            },
            "mixture" => {
                let quantity = gstr(law_val, "quantity", "vault mix qty")?.to_owned();
                let unit = gstr(law_val, "unit", "vault mix unit")?.to_owned();
                let Some(Value::Array(cs)) = law_val.get("components") else {
                    return Err("vault mix components".into());
                };
                let mut components = Vec::with_capacity(cs.len());
                for c in cs {
                    let w_bits = parse_bits_u64(c, "w")?;
                    match c.get("t").and_then(Value::as_str) {
                        Some("atom") => components.push(MixtureCompWire::Atom {
                            v_bits: parse_bits_u64(c, "v")?,
                            w_bits,
                        }),
                        Some("gauss") => components.push(MixtureCompWire::Gauss {
                            m_bits: parse_bits_u64(c, "m")?,
                            s_bits: parse_bits_u64(c, "s")?,
                            w_bits,
                        }),
                        _ => return Err("vault mix comp kind".into()),
                    }
                }
                let Some(Value::Array(av)) = law_val.get("atoms") else {
                    return Err("vault atoms must be array".into());
                };
                let mut atoms_bits = Vec::with_capacity(av.len());
                for a in av {
                    atoms_bits.push(
                        a.as_str()
                            .ok_or("vault atom")?
                            .parse::<u64>()
                            .map_err(|_| "vault atom bits")?,
                    );
                }
                ForecastLawWire::Mixture { quantity, unit, components, atoms_bits }
            }
            _ => return Err("vault entry unknown law kind".into()),
        };
        let mut source_digests = Vec::new();
        if let Some(Value::Array(arr)) = item.get("source_digests") {
            for s in arr {
                let hex = s.as_str().ok_or("vault source_digest must be string")?;
                source_digests.push(Digest::parse_hex(hex).map_err(|e| format!("vault source_digest: {e}"))?);
            }
        }
        let nonce_digest =
            Digest::parse_hex(gstr(item, "nonce_hex", "vault entry missing nonce_hex")?)
                .map_err(|e| format!("vault nonce_hex: {e}"))?;
        let registration_id = item
            .get("registration_id")
            .and_then(Value::as_str)
            .map(ToOwned::to_owned);
        let commitment_digest = match item.get("commitment_digest").and_then(Value::as_str) {
            Some(h) => Some(Digest::parse_hex(h).map_err(|e| format!("vault commitment_digest: {e}"))?),
            None => None,
        };
        let registrar_principal = match item.get("registrar_principal") {
            None => author_principal.clone(),
            Some(Value::String(s)) if !s.trim().is_empty() => s.clone(),
            Some(_) => {
                return Err(format!(
                    "corrupt forecast vault entry for {}: invalid registrar_principal",
                    registration_id.as_deref().unwrap_or("<unknown>")
                ));
            }
        };
        let resolved = matches!(item.get("resolved"), Some(Value::Bool(true)));
        let resolution_digest = match item.get("resolution_digest") {
            None | Some(Value::Null) => None,
            Some(Value::String(s)) => {
                Some(Digest::parse_hex(s).map_err(|e| format!("vault resolution_digest: {e}"))?)
            }
            Some(_) => return Err("vault resolution_digest must be string".into()),
        };
        out.push(ForecastVaultEntryWire {
            registration_id,
            question_id,
            respondent_id,
            anchor_id,
            author_principal,
            estimand,
            target_start_unix_secs,
            disclosure_search_rule,
            law,
            source_digests,
            is_nowcast_at_issue,
            nonce_bytes: *nonce_digest.as_bytes(),
            commitment_digest,
            registrar_principal,
            resolved,
            resolution_digest,
        });
    }
    Ok(out)
}

/// Strict `YYYY-MM-DD` ASCII date parser returning `(year, month, day)`.
pub fn parse_iso_ymd(s: &str) -> Option<(u16, u8, u8)> {
    let t = s.trim();
    let mut it = t.split('-');
    let (ys, ms, ds) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some()
        || ys.len() != 4
        || ms.len() != 2
        || ds.len() != 2
        || ![ys, ms, ds].iter().all(|p| p.bytes().all(|b| b.is_ascii_digit()))
    {
        return None;
    }
    Some((ys.parse().ok()?, ms.parse().ok()?, ds.parse().ok()?))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPositionCoverage {
    pub system_key: String,
    pub outcome: String,
    pub search_record_digest: Digest,
    pub available_at_unix_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedEffectiveDateRoute {
    Order(String),
    OilNotice342_3a(String),
    Withheld(String),
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedPositionEventKind {
    OilIndexCeilingEffective {
        index_year_start: (u16, u8, u8),
        route: ParsedEffectiveDateRoute,
    },
    SettlementMoratoriumEnd(String),
    SettlementComeback(String),
    ContractExpiry(String),
    /// Projection only. Generic position.event writes cannot admit a window.
    RofrWindow { clause: String, closes_exclusive: (u16, u8, u8) },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedPositionEvent {
    pub event_key: String,
    pub version: u32,
    pub supersedes: Option<String>,
    pub right_id: String,
    pub system_key: String,
    pub kind: ParsedPositionEventKind,
    pub event_date: Option<(u16, u8, u8)>,
    pub legal_fact_id: String,
    pub legal_fact_digest: Digest,
    pub legal_status: String,
    pub available_at_unix_secs: i64,
}

pub fn decode_position_coverage_json(raw: &[u8]) -> Result<ParsedPositionCoverage, &'static str> {
    let v = parse(raw).map_err(|_| "invalid coverage JSON")?;
    let sk = v.get("system_key").and_then(Value::as_str).ok_or("missing system_key")?;
    let oc = match v.get("outcome") {
        None | Some(Value::Null) => "none_found",
        Some(Value::String(s)) => s.as_str(),
        _ => return Err("outcome must be a string"),
    };
    let sd = v
        .get("search_record_digest")
        .and_then(Value::as_str)
        .and_then(|s| Digest::parse_hex(s.trim()).ok())
        .ok_or("invalid search_record_digest")?;
    let av = parse_i64_field(&v, "available_at_unix_secs")
        .filter(|&x| x < i64::MAX)
        .ok_or("invalid available_at_unix_secs")?;
    Ok(ParsedPositionCoverage {
        system_key: sk.into(),
        outcome: oc.into(),
        search_record_digest: sd,
        available_at_unix_secs: av,
    })
}

pub fn decode_position_event_json(raw: &[u8]) -> Result<ParsedPositionEvent, &'static str> {
    let v = parse(raw).map_err(|_| "invalid position event JSON")?;
    let ek = v.get("event_key").and_then(Value::as_str).ok_or("missing event_key")?;
    let ver = parse_i64_field(&v, "version")
        .and_then(|n| u32::try_from(n).ok())
        .ok_or("invalid version")?;
    let sup = match v.get("supersedes") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(s.clone()),
        _ => return Err("supersedes must be a string"),
    };
    let rid = v.get("right_id").and_then(Value::as_str).ok_or("missing right_id")?;
    let sk = v.get("system_key").and_then(Value::as_str).ok_or("missing system_key")?;
    let kind = match v.get("kind").and_then(Value::as_str) {
        Some("oil_index_ceiling_effective") => {
            let iys = v
                .get("index_year_start")
                .and_then(Value::as_str)
                .and_then(parse_iso_ymd)
                .ok_or("invalid index_year_start")?;
            let route_ref = v
                .get("route_ref")
                .and_then(Value::as_str)
                .ok_or("missing route_ref")?
                .to_owned();
            let route = match v.get("route_kind").and_then(Value::as_str) {
                Some("order") => ParsedEffectiveDateRoute::Order(route_ref),
                Some("oil_notice_342_3a") => ParsedEffectiveDateRoute::OilNotice342_3a(route_ref),
                Some("withheld") => ParsedEffectiveDateRoute::Withheld(route_ref),
                _ => return Err("route_kind must be order|oil_notice_342_3a|withheld"),
            };
            ParsedPositionEventKind::OilIndexCeilingEffective { index_year_start: iys, route }
        }
        Some("settlement_moratorium_end") => ParsedPositionEventKind::SettlementMoratoriumEnd(
            v.get("elibrary_accession")
                .and_then(Value::as_str)
                .ok_or("missing elibrary_accession")?
                .into(),
        ),
        Some("settlement_comeback") => ParsedPositionEventKind::SettlementComeback(
            v.get("elibrary_accession")
                .and_then(Value::as_str)
                .ok_or("missing elibrary_accession")?
                .into(),
        ),
        Some("contract_expiry") => ParsedPositionEventKind::ContractExpiry(
            v.get("source_selection_rule")
                .and_then(Value::as_str)
                .ok_or("missing source_selection_rule")?
                .into(),
        ),
        _ => return Err("invalid position event kind"),
    };
    let ed = match v.get("event_date") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) => Some(parse_iso_ymd(s).ok_or("invalid event_date")?),
        _ => return Err("event_date must be YYYY-MM-DD or null"),
    };
    let lfid = v
        .get("legal_fact_id")
        .and_then(Value::as_str)
        .ok_or("missing legal_fact_id")?;
    let lfdig = v
        .get("legal_fact_digest")
        .and_then(Value::as_str)
        .and_then(|s| Digest::parse_hex(s.trim()).ok())
        .ok_or("invalid legal_fact_digest")?;
    let ls = v
        .get("legal_status")
        .and_then(Value::as_str)
        .ok_or("invalid legal_status")?;
    if !matches!(
        ls,
        "effective"
            | "effective_subject_to_refund"
            | "final"
            | "suspended"
            | "proposed"
            | "draft"
            | "withdrawn"
            | "vacated"
    ) {
        return Err("invalid legal_status");
    }
    let av = parse_i64_field(&v, "available_at_unix_secs")
        .filter(|&x| x < i64::MAX)
        .ok_or("invalid available_at_unix_secs")?;
    Ok(ParsedPositionEvent {
        event_key: ek.into(),
        version: ver,
        supersedes: sup,
        right_id: rid.into(),
        system_key: sk.into(),
        kind,
        event_date: ed,
        legal_fact_id: lfid.into(),
        legal_fact_digest: lfdig,
        legal_status: ls.into(),
        available_at_unix_secs: av,
    })
}

pub fn encode_position_event_json(
    e: &ParsedPositionEvent,
    event_id: &str,
    digest: Digest,
) -> Result<Vec<u8>, String> {
    let iso = |(y, m, d): (u16, u8, u8)| format!("{y:04}-{m:02}-{d:02}");
    let mut fields = vec![
        ("event_id".into(), Value::string(event_id)),
        ("event_key".into(), Value::string(&e.event_key)),
        ("version".into(), Value::unsigned(u64::from(e.version))),
        (
            "supersedes".into(),
            e.supersedes.as_ref().map_or(Value::Null, Value::string),
        ),
        ("right_id".into(), Value::string(&e.right_id)),
        ("system_key".into(), Value::string(&e.system_key)),
        (
            "event_date".into(),
            e.event_date.map_or(Value::Null, |d| Value::string(iso(d))),
        ),
        ("legal_fact_id".into(), Value::string(&e.legal_fact_id)),
        ("legal_fact_digest".into(), Value::string(e.legal_fact_digest.to_hex())),
        ("legal_status".into(), Value::string(&e.legal_status)),
        (
            "available_at_unix_secs".into(),
            Value::Number(e.available_at_unix_secs.to_string()),
        ),
        ("digest".into(), Value::string(digest.to_hex())),
    ];
    match &e.kind {
        ParsedPositionEventKind::OilIndexCeilingEffective { index_year_start, route } => {
            fields.push(("kind".into(), Value::string("oil_index_ceiling_effective")));
            fields.push(("index_year_start".into(), Value::string(iso(*index_year_start))));
            let (rk, rr) = match route {
                ParsedEffectiveDateRoute::Order(s) => ("order", s.as_str()),
                ParsedEffectiveDateRoute::OilNotice342_3a(s) => ("oil_notice_342_3a", s.as_str()),
                ParsedEffectiveDateRoute::Withheld(s) => ("withheld", s.as_str()),
            };
            fields.push(("route_kind".into(), Value::string(rk)));
            fields.push(("route_ref".into(), Value::string(rr)));
        }
        ParsedPositionEventKind::SettlementMoratoriumEnd(acc) => {
            fields.push(("kind".into(), Value::string("settlement_moratorium_end")));
            fields.push(("elibrary_accession".into(), Value::string(acc)));
        }
        ParsedPositionEventKind::SettlementComeback(acc) => {
            fields.push(("kind".into(), Value::string("settlement_comeback")));
            fields.push(("elibrary_accession".into(), Value::string(acc)));
        }
        ParsedPositionEventKind::ContractExpiry(rule) => {
            fields.push(("kind".into(), Value::string("contract_expiry")));
            fields.push(("source_selection_rule".into(), Value::string(rule)));
        }
        ParsedPositionEventKind::RofrWindow { clause, closes_exclusive } => {
            fields.push(("kind".into(), Value::string("rofr_window")));
            fields.push(("clause".into(), Value::string(clause)));
            fields.push(("closes_exclusive".into(), Value::string(iso(*closes_exclusive))));
        }
    }
    encode_sorted(&Value::Object(fields)).map_err(|err| format!("encode position event: {err}"))
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ParsedRlHorizon {
    AnnualUnconditioned { year: u16 },
    Q4Exact { year: u16, ytd_q3_fact_id: String, ytd_q3_digest: Digest },
    YtdConditioned { year: u16, ytd_quarter: u8, ytd_value_minor: i128, ytd_fact_id: String, ytd_digest: Digest },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRlCard {
    pub card_key: String,
    pub kind: String,
    pub internal_respondent_name: String,
    pub internal_cid: String,
    pub horizon: ParsedRlHorizon,
    pub ytd_vintage_present: bool,
    pub is_annual_labelled: bool,
    pub is_t1_nowcast: bool,
    pub unit: String,
    pub anchor_id: String,
    pub cutoff_unix_secs: i64,
    pub resolution_policy: String,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRlExclusion {
    pub sector: String,
    pub internal_cid: String,
    pub reason: String,
    pub evidence_digest: Digest,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRlHistoryObs {
    pub year: u16,
    pub value_minor: i128,
    pub fact_id: String,
    pub fact_digest: Digest,
    pub published_at_unix_secs: i64,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRlBaseline {
    pub card_key: String,
    pub recipe_id: String,
    pub index_ref: String,
    pub index_multiplier_millionths: Option<u64>,
    pub persistence_rule: String,
    pub climatology_window_years: usize,
    pub min_clim_history_years: usize,
    pub history: Vec<ParsedRlHistoryObs>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRlSchedule {
    pub family: String,
    pub scoring_claim: String,
    pub schedule_key: String,
    pub card_id: String,
    pub target_start_unix_secs: i64,
    pub earliest_public_disclosure_unix_secs: i64,
    pub commitment_digest: Digest,
    pub information_cutoff_unix_secs: Option<i64>,
    pub receipt_unix_secs: Option<i64>,
    pub is_synthetic_receipt: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ParsedRealLaneRequest {
    pub cards: Vec<ParsedRlCard>,
    pub exclusions: Vec<ParsedRlExclusion>,
    pub baseline: Option<ParsedRlBaseline>,
    pub schedules: Vec<ParsedRlSchedule>,
}

fn parse_i128_field(v: &Value, key: &str) -> Option<i128> {
    let raw = match v.get(key)? {
        Value::Number(s) | Value::String(s) => s.trim(),
        _ => return None,
    };
    let rest = raw.strip_prefix('-').unwrap_or(raw);
    if rest.is_empty()
        || !rest.bytes().all(|b| b.is_ascii_digit())
        || (rest.len() > 1 && rest.starts_with('0'))
        || raw == "-0"
    {
        return None;
    }
    raw.parse().ok()
}

fn parse_nonzero_dig(v: &Value, key: &str) -> Option<Digest> {
    v.get(key)
        .and_then(Value::as_str)
        .and_then(|s| Digest::parse_hex(s.trim()).ok())
        .filter(|d| d.as_bytes() != &[0u8; 32])
}

fn parse_opt_bool(v: &Value, key: &str, default: bool) -> Result<bool, &'static str> {
    match v.get(key) {
        None | Some(Value::Null) => Ok(default),
        Some(Value::Bool(b)) => Ok(*b),
        Some(_) => Err("boolean flag must be boolean."),
    }
}

pub fn decode_real_lane_request_json(
    raw: &[u8],
    default_anchor: &str,
) -> Result<ParsedRealLaneRequest, String> {
    let root = parse(raw).map_err(|e| format!("invalid real_lane JSON: {e}"))?;
    let Some(Value::Array(raw_cards)) = root.get("cards") else {
        return Err("cards array is required.".into());
    };
    let p_u16 = |o: &Value, k: &str| parse_i64_field(o, k).and_then(|v| u16::try_from(v).ok());
    let mut cards = Vec::with_capacity(raw_cards.len());
    for rc in raw_cards {
        if !matches!(rc, Value::Object(_)) {
            return Err("card entry must be a JSON object.".into());
        }
        let (Some(ck), Some(kind), Some(name), Some(cid), Some(hk), Some(yr), Some(unit), Some(cut), Some(pol)) = (
            rc.get("card_key").and_then(Value::as_str),
            rc.get("kind").and_then(Value::as_str).filter(|s| {
                matches!(
                    *s,
                    "oil.page700.cos"
                        | "oil.page700.revenue"
                        | "oil.page700.barrel_miles"
                        | "gas.page520.fuel"
                        | "gas.page520.filed_lauf"
                )
            }),
            rc.get("internal_respondent_name").and_then(Value::as_str),
            rc.get("internal_cid").and_then(Value::as_str),
            rc.get("horizon_kind").and_then(Value::as_str),
            p_u16(rc, "year"),
            rc.get("unit").and_then(Value::as_str),
            parse_i64_field(rc, "cutoff_unix_secs"),
            rc.get("resolution_policy").and_then(Value::as_str),
        ) else {
            return Err("card missing required fields.".into());
        };
        let horizon = match hk {
            "annual_unconditioned" => ParsedRlHorizon::AnnualUnconditioned { year: yr },
            "q4_exact" => {
                let (Some(fid), Some(fd)) = (
                    rc.get("ytd_q3_fact_id").and_then(Value::as_str),
                    parse_nonzero_dig(rc, "ytd_q3_digest"),
                ) else {
                    return Err("q4_exact requires ytd_q3_fact_id and ytd_q3_digest.".into());
                };
                ParsedRlHorizon::Q4Exact {
                    year: yr,
                    ytd_q3_fact_id: fid.into(),
                    ytd_q3_digest: fd,
                }
            }
            "ytd_conditioned" => {
                let (Some(q), Some(yv), Some(fid), Some(fd)) = (
                    parse_i64_field(rc, "ytd_quarter").and_then(|v| u8::try_from(v).ok()),
                    parse_i128_field(rc, "ytd_value_minor"),
                    rc.get("ytd_fact_id").and_then(Value::as_str),
                    parse_nonzero_dig(rc, "ytd_digest"),
                ) else {
                    return Err("ytd_conditioned requires ytd_quarter, ytd_value_minor, ytd_fact_id, ytd_digest.".into());
                };
                ParsedRlHorizon::YtdConditioned {
                    year: yr,
                    ytd_quarter: q,
                    ytd_value_minor: yv,
                    ytd_fact_id: fid.into(),
                    ytd_digest: fd,
                }
            }
            _ => return Err("horizon_kind must be annual_unconditioned|q4_exact|ytd_conditioned.".into()),
        };
        let ytd_vintage_present = parse_opt_bool(rc, "ytd_vintage_present", false)
            .map_err(|_| "card boolean flags must be booleans.")?;
        let is_annual_labelled = parse_opt_bool(rc, "is_annual_labelled", false)
            .map_err(|_| "card boolean flags must be booleans.")?;
        let is_t1_nowcast = parse_opt_bool(rc, "is_t1_nowcast", true)
            .map_err(|_| "card boolean flags must be booleans.")?;
        let anchor_id = match rc.get("anchor_id") {
            None | Some(Value::Null) => default_anchor.to_owned(),
            Some(Value::String(s)) => s.clone(),
            Some(_) => return Err("anchor_id must be a string.".into()),
        };
        cards.push(ParsedRlCard {
            card_key: ck.into(),
            kind: kind.into(),
            internal_respondent_name: name.into(),
            internal_cid: cid.into(),
            horizon,
            ytd_vintage_present,
            is_annual_labelled,
            is_t1_nowcast,
            unit: unit.into(),
            anchor_id,
            cutoff_unix_secs: cut,
            resolution_policy: pol.into(),
        });
    }
    let mut exclusions = Vec::new();
    match root.get("exclusions") {
        None | Some(Value::Null) => {}
        Some(Value::Array(exs)) => {
            for rx in exs {
                if !matches!(rx, Value::Object(_)) {
                    return Err("exclusion must be an object.".into());
                }
                let Some(sec) = rx.get("sector").and_then(Value::as_str).filter(|s| matches!(*s, "oil" | "gas")) else {
                    return Err("exclusion sector must be oil|gas.".into());
                };
                let (Some(cid), Some(rsn), Some(ed)) = (
                    rx.get("internal_cid").and_then(Value::as_str),
                    rx.get("reason").and_then(Value::as_str),
                    parse_nonzero_dig(rx, "evidence_digest"),
                ) else {
                    return Err("exclusion requires internal_cid, reason, evidence_digest.".into());
                };
                exclusions.push(ParsedRlExclusion {
                    sector: sec.into(),
                    internal_cid: cid.into(),
                    reason: rsn.into(),
                    evidence_digest: ed,
                });
            }
        }
        Some(_) => return Err("exclusions must be a JSON array.".into()),
    }
    let baseline = match root.get("baseline") {
        None | Some(Value::Null) => None,
        Some(bm) if matches!(bm, Value::Object(_)) => {
            let (Some(ck), Some(rid), Some(iref), Some(prule), Some(cw), Some(mc), Some(Value::Array(rh))) = (
                bm.get("card_key").and_then(Value::as_str),
                bm.get("recipe_id").and_then(Value::as_str),
                bm.get("index_ref").and_then(Value::as_str),
                bm.get("persistence_rule").and_then(Value::as_str),
                parse_i64_field(bm, "climatology_window_years").and_then(|v| usize::try_from(v).ok()),
                parse_i64_field(bm, "min_clim_history_years").and_then(|v| usize::try_from(v).ok()),
                bm.get("history"),
            ) else {
                return Err("baseline missing required fields.".into());
            };
            let mult = match bm.get("index_multiplier_millionths") {
                None | Some(Value::Null) => None,
                _ => Some(
                    parse_i128_field(bm, "index_multiplier_millionths")
                        .and_then(|v| u64::try_from(v).ok())
                        .ok_or("invalid index_multiplier_millionths.")?,
                ),
            };
            let mut history = Vec::with_capacity(rh.len());
            for ho in rh {
                if !matches!(ho, Value::Object(_)) {
                    return Err("history entry must be an object.".into());
                }
                let (Some(y), Some(vm), Some(fid), Some(fd), Some(pu)) = (
                    p_u16(ho, "year"),
                    parse_i128_field(ho, "value_minor"),
                    ho.get("fact_id").and_then(Value::as_str),
                    parse_nonzero_dig(ho, "fact_digest"),
                    parse_i64_field(ho, "published_at_unix_secs"),
                ) else {
                    return Err("history entry missing required fields.".into());
                };
                history.push(ParsedRlHistoryObs {
                    year: y,
                    value_minor: vm,
                    fact_id: fid.into(),
                    fact_digest: fd,
                    published_at_unix_secs: pu,
                });
            }
            Some(ParsedRlBaseline {
                card_key: ck.into(),
                recipe_id: rid.into(),
                index_ref: iref.into(),
                index_multiplier_millionths: mult,
                persistence_rule: prule.into(),
                climatology_window_years: cw,
                min_clim_history_years: mc,
                history,
            })
        }
        Some(_) => return Err("baseline must be a JSON object.".into()),
    };
    let mut schedules = Vec::new();
    match root.get("schedules") {
        None | Some(Value::Null) => {}
        Some(Value::Array(raw_sc)) => {
            for rs in raw_sc {
                if !matches!(rs, Value::Object(_)) {
                    return Err("schedule entry must be an object.".into());
                }
                let Some(fam) = rs.get("family").and_then(Value::as_str).filter(|s| {
                    matches!(*s, "early_q1" | "calendar_2027" | "t1_nowcast")
                }) else {
                    return Err("schedule family must be early_q1|calendar_2027|t1_nowcast.".into());
                };
                let Some(sc) = rs.get("scoring_claim").and_then(Value::as_str).filter(|s| {
                    matches!(
                        *s,
                        "central_interval_winkler"
                            | "full_law_crps"
                            | "binary_brier_log"
                            | "endpoint_only_crps"
                    )
                }) else {
                    return Err("invalid scoring_claim.".into());
                };
                let (Some(sk), Some(cid), Some(ts), Some(epd), Some(cd)) = (
                    rs.get("schedule_key").and_then(Value::as_str),
                    rs.get("card_id").and_then(Value::as_str),
                    parse_i64_field(rs, "target_start_unix_secs"),
                    parse_i64_field(rs, "earliest_public_disclosure_unix_secs"),
                    parse_nonzero_dig(rs, "commitment_digest"),
                ) else {
                    return Err("schedule entry missing required fields.".into());
                };
                let ico = match rs.get("information_cutoff_unix_secs") {
                    None | Some(Value::Null) => None,
                    _ => Some(parse_i64_field(rs, "information_cutoff_unix_secs").ok_or("invalid information_cutoff_unix_secs.")?),
                };
                let rts = match rs.get("receipt_unix_secs") {
                    None | Some(Value::Null) => None,
                    _ => Some(parse_i64_field(rs, "receipt_unix_secs").ok_or("invalid receipt_unix_secs.")?),
                };
                let syn = parse_opt_bool(rs, "is_synthetic_receipt", false)
                    .map_err(|_| "is_synthetic_receipt must be boolean.")?;
                schedules.push(ParsedRlSchedule {
                    family: fam.into(),
                    scoring_claim: sc.into(),
                    schedule_key: sk.into(),
                    card_id: cid.into(),
                    target_start_unix_secs: ts,
                    earliest_public_disclosure_unix_secs: epd,
                    commitment_digest: cd,
                    information_cutoff_unix_secs: ico,
                    receipt_unix_secs: rts,
                    is_synthetic_receipt: syn,
                });
            }
        }
        Some(_) => return Err("schedules must be a JSON array.".into()),
    }
    Ok(ParsedRealLaneRequest { cards, exclusions, baseline, schedules })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vault_and_position_event_roundtrip() {
        let d = Digest::from_bytes([0x22; 32]);
        let entry = ForecastVaultEntryWire {
            registration_id: Some("fc_test".into()),
            question_id: "Q-TEST".into(),
            respondent_id: "RESP-1".into(),
            anchor_id: "anc_1".into(),
            author_principal: "analyst".into(),
            estimand: "level".into(),
            target_start_unix_secs: 1_750_000_000,
            disclosure_search_rule: "rule-1".into(),
            law: ForecastLawWire::Mixture {
                quantity: "rev".into(),
                unit: "USD".into(),
                components: vec![MixtureCompWire::Atom { v_bits: 1.0_f64.to_bits(), w_bits: 1.0_f64.to_bits() }],
                atoms_bits: vec![1.0_f64.to_bits()],
            },
            source_digests: vec![d],
            is_nowcast_at_issue: false,
            nonce_bytes: [0x33; 32],
            commitment_digest: Some(d),
            registrar_principal: "analyst".into(),
            resolved: false,
            resolution_digest: None,
        };
        let bytes = encode_forecast_vault_json(std::slice::from_ref(&entry)).unwrap();
        let decoded = decode_forecast_vault_json(&bytes).unwrap();
        assert_eq!(decoded, vec![entry]);

        let raw_ev = br#"{"event_key":"ev-1","version":1,"right_id":"r-1","system_key":"sys-1","kind":"settlement_comeback","elibrary_accession":"20250101-0001","event_date":"2026-07-01","legal_fact_id":"lf_1","legal_fact_digest":"2222222222222222222222222222222222222222222222222222222222222222","legal_status":"final","available_at_unix_secs":1750000000}"#;
        let parsed = decode_position_event_json(raw_ev).unwrap();
        let encoded = encode_position_event_json(&parsed, "pe_1", d).unwrap();
        assert!(std::str::from_utf8(&encoded).unwrap().contains("settlement_comeback"));
    }
}
