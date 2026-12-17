//! Importable FERC Uniform System of Accounts chart loader and partition lint (`§25.3`, `G-FA-6`).

use crate::error::BridgeError;
use fpline_core::hash::hash;
use std::collections::{BTreeMap, BTreeSet};

/// Maximum FA free-text account code length (`§25.3`).
pub const MAX_ACCOUNT_CODE_LEN: usize = 64;

/// The seven allowed FA dimensions (`§25.3`, `R5 §E.2`).
pub const ALLOWED_DIMENSIONS: &[&str] = &[
    "region",
    "cost_center",
    "project",
    "product",
    "segment",
    "department",
    "party",
];

/// Dimensions explicitly forbidden on FA postings (`§25.3`: `fund`/`grant` unused;
/// `point`/`contract` live in Merkle-folded detail, never as FA dimensions).
pub const FORBIDDEN_DIMENSIONS: &[&str] = &["fund", "grant", "point", "contract"];

/// Normal balance direction (contra accounts such as `108` declare `Credit`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum NormalBalance {
    Debit,
    Credit,
}

/// High-level statement bucket verified by the chart partition lint (`R5 §E.2`).
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StatementSection {
    Asset,
    ContraAsset,
    Liability,
    Equity,
    Revenue,
    Expense,
    OtherIncome,
    InterestCredit,
}

/// One imported FERC chart-of-accounts row.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChartAccount {
    pub code: String,
    pub name: String,
    pub parent: Option<String>,
    pub leaf: bool,
    pub normal_balance: NormalBalance,
    pub statement: Option<StatementSection>,
    pub required_dimensions: BTreeSet<String>,
    pub verify: bool,
    pub ecfr_citation: Option<String>,
}

/// Validated FERC chart of accounts (e.g., 18 CFR Part 201 or Part 352).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ChartOfAccounts {
    pub id: String,
    pub title: String,
    pub authority: String,
    pub default_currency: String,
    pub digest: String,
    accounts: BTreeMap<String, ChartAccount>,
}

/// Validate a dimension name against the `§25.3` allowed and forbidden sets.
pub fn validate_dimension_name(name: &str) -> Result<(), BridgeError> {
    if FORBIDDEN_DIMENSIONS.contains(&name) || !ALLOWED_DIMENSIONS.contains(&name) {
        return Err(BridgeError::ForbiddenDimension(name.to_owned()));
    }
    Ok(())
}

fn strip_comment(line: &str) -> &str {
    let mut in_str = false;
    let mut esc = false;
    for (idx, b) in line.bytes().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b'#' {
            return &line[..idx];
        }
    }
    line
}

fn parse_toml_string(raw: &str, line_no: usize) -> Result<String, BridgeError> {
    let trimmed = raw.trim();
    let inner = trimmed
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .ok_or_else(|| BridgeError::InvalidChart(format!("line {line_no}: expected quoted string")))?;
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('"') => out.push('"'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('t') => out.push('\t'),
                _ => {
                    return Err(BridgeError::InvalidChart(format!(
                        "line {line_no}: unsupported escape sequence"
                    )));
                }
            }
        } else if ch == '"' {
            return Err(BridgeError::InvalidChart(format!(
                "line {line_no}: unescaped quote inside string literal"
            )));
        } else if ch.is_control() && ch != '\t' {
            return Err(BridgeError::InvalidChart(format!(
                "line {line_no}: raw control character in string literal"
            )));
        } else {
            out.push(ch);
        }
    }
    Ok(out)
}

fn parse_toml_string_array(raw: &str, line_no: usize) -> Result<Vec<String>, BridgeError> {
    let inner = raw
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| BridgeError::InvalidChart(format!("line {line_no}: expected string array")))?
        .trim();
    if inner.is_empty() {
        return Ok(Vec::new());
    }
    let mut items = Vec::new();
    let mut start = 0usize;
    let mut in_str = false;
    let mut esc = false;
    for (idx, b) in inner.bytes().enumerate() {
        if in_str {
            if esc {
                esc = false;
            } else if b == b'\\' {
                esc = true;
            } else if b == b'"' {
                in_str = false;
            }
        } else if b == b'"' {
            in_str = true;
        } else if b == b',' {
            let slice = inner[start..idx].trim();
            if slice.is_empty() {
                return Err(BridgeError::InvalidChart(format!(
                    "line {line_no}: empty element before comma in string array"
                )));
            }
            items.push(parse_toml_string(slice, line_no)?);
            start = idx + 1;
        }
    }
    if in_str {
        return Err(BridgeError::InvalidChart(format!(
            "line {line_no}: unterminated string in array"
        )));
    }
    let tail = inner[start..].trim();
    if !tail.is_empty() {
        items.push(parse_toml_string(tail, line_no)?);
    }
    Ok(items)
}

fn parse_toml_bool(raw: &str, line_no: usize) -> Result<bool, BridgeError> {
    match raw.trim() {
        "true" => Ok(true),
        "false" => Ok(false),
        other => Err(BridgeError::InvalidChart(format!(
            "line {line_no}: expected bool, got `{other}`"
        ))),
    }
}

fn parse_normal_balance(s: &str, code: &str) -> Result<NormalBalance, BridgeError> {
    match s {
        "debit" => Ok(NormalBalance::Debit),
        "credit" => Ok(NormalBalance::Credit),
        other => Err(BridgeError::InvalidChart(format!(
            "account `{code}`: invalid normal_balance `{other}`"
        ))),
    }
}

fn parse_statement(s: &str, code: &str) -> Result<StatementSection, BridgeError> {
    match s {
        "asset" => Ok(StatementSection::Asset),
        "contra_asset" => Ok(StatementSection::ContraAsset),
        "liability" => Ok(StatementSection::Liability),
        "equity" => Ok(StatementSection::Equity),
        "revenue" => Ok(StatementSection::Revenue),
        "expense" => Ok(StatementSection::Expense),
        "other_income" => Ok(StatementSection::OtherIncome),
        "interest_credit" => Ok(StatementSection::InterestCredit),
        other => Err(BridgeError::InvalidChart(format!(
            "account `{code}`: invalid statement section `{other}`"
        ))),
    }
}

fn finalize_account(raw: BTreeMap<String, (String, usize)>) -> Result<ChartAccount, BridgeError> {
    let get_str = |k: &str| -> Result<Option<String>, BridgeError> {
        match raw.get(k) {
            Some((v, ln)) => Ok(Some(parse_toml_string(v, *ln)?)),
            None => Ok(None),
        }
    };
    let code = get_str("code")?
        .filter(|s| !s.is_empty() && s.len() <= MAX_ACCOUNT_CODE_LEN && !s.chars().any(char::is_control))
        .ok_or_else(|| BridgeError::InvalidChart("account missing valid `code` (1..=64 chars)".into()))?;
    if code.trim() != code {
        return Err(BridgeError::InvalidChart(format!(
            "account code `{code}` has leading or trailing whitespace"
        )));
    }
    let name = get_str("name")?
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| BridgeError::InvalidChart(format!("account `{code}` missing `name`")))?;
    let parent = get_str("parent")?.filter(|s| !s.is_empty());
    let leaf = match raw.get("leaf") {
        Some((v, ln)) => parse_toml_bool(v, *ln)?,
        None => {
            return Err(BridgeError::InvalidChart(format!(
                "account `{code}` missing `leaf`"
            )));
        }
    };
    let nb_str = get_str("normal_balance")?.ok_or_else(|| {
        BridgeError::InvalidChart(format!("account `{code}` missing `normal_balance`"))
    })?;
    let normal_balance = parse_normal_balance(&nb_str, &code)?;
    let statement = match get_str("statement")? {
        Some(s) if !s.is_empty() => Some(parse_statement(&s, &code)?),
        _ => None,
    };
    let mut required_dimensions = BTreeSet::new();
    if let Some((v, ln)) = raw.get("required_dimensions") {
        for dim in parse_toml_string_array(v, *ln)? {
            validate_dimension_name(&dim)?;
            if !required_dimensions.insert(dim.clone()) {
                return Err(BridgeError::InvalidChart(format!(
                    "account `{code}` lists duplicate required dimension `{dim}`"
                )));
            }
        }
    }
    let verify = match raw.get("verify") {
        Some((v, ln)) => parse_toml_bool(v, *ln)?,
        None => false,
    };
    let ecfr_citation = get_str("ecfr_citation")?.filter(|s| !s.trim().is_empty());
    if let Some(ref cite) = ecfr_citation
        && !cite.contains("18 CFR")
    {
        return Err(BridgeError::InvalidChart(format!(
            "account `{code}` ecfr_citation must reference `18 CFR`, got `{cite}`"
        )));
    }
    if leaf && verify && ecfr_citation.is_some() {
        return Err(BridgeError::InvalidChart(format!(
            "account `{code}` cannot set both verify = true and a chart-level ecfr_citation (G-FA-6)"
        )));
    }
    if leaf && !verify && ecfr_citation.is_none() {
        return Err(BridgeError::InvalidChart(format!(
            "leaf account `{code}` without verify = true must provide an ecfr_citation (G-FA-6)"
        )));
    }
    for k in raw.keys() {
        if !matches!(
            k.as_str(),
            "code"
                | "name"
                | "parent"
                | "leaf"
                | "normal_balance"
                | "statement"
                | "required_dimensions"
                | "verify"
                | "ecfr_citation"
        ) {
            return Err(BridgeError::InvalidChart(format!(
                "account `{code}` has unknown key `{k}`"
            )));
        }
    }
    Ok(ChartAccount {
        code,
        name,
        parent,
        leaf,
        normal_balance,
        statement,
        required_dimensions,
        verify,
        ecfr_citation,
    })
}

impl ChartOfAccounts {
    /// The gas accrual chart has its own identity. Reuse the original rows
    /// verbatim and validate the union with the ordinary importer, so old
    /// replays retain their chart digest and new rows cannot override them.
    pub fn part201_accruals() -> Result<Self, BridgeError> {
        const BASE: &str = include_str!("../../../registries/charts/ferc_part_201.toml");
        const EXTENSION: &str =
            include_str!("../../../registries/charts/ferc_part_201_accruals.toml");
        let first = BASE.find("\n[[account]]").ok_or_else(|| {
            BridgeError::InvalidChart("Part 201 chart has no account rows".into())
        })?;
        Self::from_toml(&format!("{EXTENSION}{}", &BASE[first..]))
    }

    /// Parse a FERC chart TOML file and enforce structural integrity + the `R5 §E.2` partition lint.
    pub fn from_toml(text: &str) -> Result<Self, BridgeError> {
        let mut header: BTreeMap<String, (String, usize)> = BTreeMap::new();
        let mut rows: Vec<BTreeMap<String, (String, usize)>> = Vec::new();
        let mut current: Option<BTreeMap<String, (String, usize)>> = None;

        for (idx, raw_line) in text.lines().enumerate() {
            let line_no = idx + 1;
            let clean = strip_comment(raw_line).trim();
            if clean.is_empty() {
                continue;
            }
            if clean == "[[account]]" {
                if let Some(prev) = current.take() {
                    rows.push(prev);
                }
                current = Some(BTreeMap::new());
                continue;
            }
            if clean.starts_with('[') {
                return Err(BridgeError::InvalidChart(format!(
                    "line {line_no}: unsupported TOML table `{clean}`"
                )));
            }
            let (k, v) = clean.split_once('=').ok_or_else(|| {
                BridgeError::InvalidChart(format!("line {line_no}: expected `key = value`"))
            })?;
            let key = k.trim().to_owned();
            let target = current.as_mut().unwrap_or(&mut header);
            if target.insert(key.clone(), (v.trim().to_owned(), line_no)).is_some() {
                return Err(BridgeError::InvalidChart(format!(
                    "line {line_no}: duplicate key `{key}`"
                )));
            }
        }
        if let Some(last) = current.take() {
            rows.push(last);
        }

        let req_hdr = |k: &str| -> Result<String, BridgeError> {
            let (v, ln) = header.get(k).ok_or_else(|| {
                BridgeError::InvalidChart(format!("chart missing header field `{k}`"))
            })?;
            let s = parse_toml_string(v, *ln)?;
            if s.trim().is_empty() {
                return Err(BridgeError::InvalidChart(format!(
                    "chart header field `{k}` must not be empty"
                )));
            }
            Ok(s)
        };
        for k in header.keys() {
            if !matches!(k.as_str(), "id" | "title" | "authority" | "default_currency") {
                return Err(BridgeError::InvalidChart(format!(
                    "chart has unknown header field `{k}`"
                )));
            }
        }
        let id = req_hdr("id")?;
        let title = req_hdr("title")?;
        let authority = req_hdr("authority")?;
        let default_currency = req_hdr("default_currency")?;
        if default_currency != "USD" {
            return Err(BridgeError::CurrencyMismatch(format!(
                "M0 shadow chart default_currency must be USD, got `{default_currency}`"
            )));
        }
        let mut accounts = BTreeMap::new();
        for row in rows {
            let acct = finalize_account(row)?;
            if accounts.contains_key(&acct.code) {
                return Err(BridgeError::InvalidChart(format!(
                    "duplicate account code `{}`",
                    acct.code
                )));
            }
            accounts.insert(acct.code.clone(), acct);
        }
        if accounts.is_empty() {
            return Err(BridgeError::InvalidChart(
                "chart must declare at least one account".into(),
            ));
        }
        // Validate parent links (must exist and be non-leaf) and partition lint (every leaf maps
        // to a statement section so no posted account can vanish from a financial statement).
        for acct in accounts.values() {
            if let Some(ref parent_code) = acct.parent {
                let parent = accounts.get(parent_code).ok_or_else(|| {
                    BridgeError::InvalidChart(format!(
                        "account `{}` references missing parent `{parent_code}`",
                        acct.code
                    ))
                })?;
                if parent.leaf {
                    return Err(BridgeError::InvalidChart(format!(
                        "account `{}` references leaf parent `{parent_code}`",
                        acct.code
                    )));
                }
                let mut seen = BTreeSet::from([acct.code.as_str()]);
                let mut cursor = Some(parent_code.as_str());
                while let Some(code) = cursor {
                    if !seen.insert(code) {
                        return Err(BridgeError::InvalidChart(format!(
                            "account parent cycle detected involving `{code}`"
                        )));
                    }
                    cursor = accounts.get(code).and_then(|a| a.parent.as_deref());
                }
            }
            if acct.leaf && acct.statement.is_none() {
                return Err(BridgeError::InvalidChart(format!(
                    "partition lint failed: leaf account `{}` lacks a statement section mapping",
                    acct.code
                )));
            }
        }
        Ok(Self {
            id,
            title,
            authority,
            default_currency,
            digest: format!("blake3:{}", hash(text.as_bytes()).to_hex()),
            accounts,
        })
    }

    #[must_use]
    pub fn get(&self, code: &str) -> Option<&ChartAccount> {
        self.accounts.get(code)
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.accounts.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    /// Iterate accounts in canonical ascending code order.
    pub fn iter(&self) -> impl Iterator<Item = &ChartAccount> {
        self.accounts.values()
    }
}
