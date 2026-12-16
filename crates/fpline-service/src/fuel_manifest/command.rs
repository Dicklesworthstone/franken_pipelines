use super::*;
use crate::forecast_log::ForecastLogPolicies;
use fpline_forecast::ledger::{BlindedCommitment, BlindingNonce};
use std::io::{Read, Write};

const USAGE: &str = r#"fpline-fuel-manifest inventory SNAPSHOT START_YEAR
fpline-fuel-manifest import CID CATALOG_URL RETRIEVED_UTC EXPORT_XML PUBLIC_CAS
fpline-fuel-manifest prepare SNAPSHOT START_YEAR CHOICES PUBLIC_CAS
fpline-fuel-manifest review SNAPSHOT PLAN TOLERANCES PUBLIC_CAS
fpline-fuel-manifest commit SNAPSHOT PLAN TOLERANCES PUBLIC_CAS
fpline-fuel-manifest verify SNAPSHOT PLAN TOLERANCES PUBLIC_CAS POLICIES PROOF

Use a standalone public export CAS only. No service store, downloads or outcome data.
Inventory reads a BD-083 snapshot and emits a review plan. Keep every row.
Import reads a supplied public export, screens it before storage and emits
record and text hashes for review. Use plain_sha256 or rtf_sha256 as span_sha256.
Example URL for C000626 is https://etariff.ferc.gov/TariffList.aspx?cid=C000626
Prepare takes a JSON array of reviewer choices and emits an inventory plan.
Use the exact objects from import as records, one per chosen version.
{"cid":"C000626","years":[2025],"disposition":"captured","service":"FT-1",
 "unit":"Dth","basis":"receipt","field":"plain","records":[<import rows>]}
{"cid":"C000627","years":[2024,2025],"disposition":"download_denied"}
Choose one schedule per timeline. Review the proposed dates against the filings.
Unchosen rows and cash references remain null. Complete the plan before review.
Set the policy_digest for the GATE-TRF-03 log, open_after_unix_secs and
tolerance_id (registered absolute fuel-retained-minus-used-mean-dth).
Use no_public_tariff, ambiguous_service, ceii_withheld, parse_failed,
download_denied, unsupported or conflicting for missing rows with clauses [].
For captured or non_in_kind_clause, supply consecutive full-year segments
in clauses. Example selector for a reviewed record in a public RawObject
{"root":"<CAS root>","raw_sha256":"<SHA-256>","source":"ferc.etariff",
 "tariff_id":"TRF-101","record_id":"1001","option_code":"A","version":"3.0.0",
 "filing_id":"64001","service":"FT","title_sha256":"<normalized record title SHA-256>",
 "from":"2024-01-01","until":"2025-01-01","field":"plain","span_sha256":"<normalized SHA-256>",
 "unit":"Dth","basis":"receipt"}
Use field plain or rtf. from is inclusive, until exclusive. Each cash leg
is null if unresolved or a reviewed eTariff record selector. RawObject provenance
must use the catalogue URL for the CID and UTC retrieval time YYYY-MM-DDTHH:MM:SSZ.
Review writes a private canonical NDJSON declaration. For fuel show, attach
that exact output, this registry and the referenced exports as governed
Page520KnownAnswer::with_fuel_manifest captures. Review coverage alone
cannot unseal outcomes or supply an operative legal fact. Commit and verify take
the same private 32 raw nonce bytes on stdin (generate a fresh nonce per panel).
Only submit the blinded commitment to the independently pinned log.
Verification checks the proof against the supplied owner policies. It cannot
prove prior enrollment, authorize outcome access, or establish legal effect."#;

fn read(path: &str) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|f| f.take(json::MAX_BYTES as u64 + 1).read_to_end(&mut bytes))
        .map_err(|_| Error::Invalid("cannot read input file"))?;
    require(bytes.len() <= json::MAX_BYTES, "oversized input")?;
    Ok(bytes)
}
fn line(value: Value) -> Result<Vec<u8>> {
    let mut bytes = json::encode(&value).map_err(|_| Error::Invalid("cannot encode result"))?;
    bytes.push(b'\n');
    Ok(bytes)
}
fn evaluate(args: &[&str], stdin: impl Read) -> Result<Vec<u8>> {
    if let ["import", cid, url, at, xml, dir] = args {
        return clause::import(cid, url, at, xml, dir);
    }
    if let ["prepare", snapshot, start, choices, path] = args {
        let inventory = Inventory::read(&read(snapshot)?)?;
        let start = start
            .parse()
            .map_err(|_| Error::Invalid("expected start year"))?;
        let choices =
            json::parse(&read(choices)?).map_err(|_| Error::Invalid("invalid fuel choices"))?;
        let draft = CasStore::inspect_existing(path, |cas| {
            prepare::draft(
                &inventory,
                start,
                &choices,
                clause::Intake::new(cas, inventory.cut)?,
            )
        })
        .map_err(|_| Error::Invalid("cannot inspect offline CAS"))??;
        return line(draft);
    }
    let [verb, snapshot, plan, tolerances, path, extra @ ..] = args else {
        return match args {
            ["inventory", snapshot, start] => line(
                Inventory::read(&read(snapshot)?)?.template(
                    start
                        .parse()
                        .map_err(|_| Error::Invalid("expected start year"))?,
                )?,
            ),
            ["--help"] | ["-h"] => Ok(USAGE.as_bytes().to_vec()),
            _ => Err(Error::Invalid(USAGE)),
        };
    };
    require(
        matches!(
            (*verb, extra),
            ("review" | "commit", []) | ("verify", [_, _])
        ),
        USAGE,
    )?;
    let inventory = Inventory::read(&read(snapshot)?)?;
    let plan = json::parse(&read(plan)?).map_err(|_| Error::Invalid("invalid review document"))?;
    let registry = tolerance_registry(&read(tolerances)?)?;
    let declaration = CasStore::inspect_existing(path, |cas| {
        declare(
            &inventory,
            &plan,
            &registry,
            clause::Intake::new(cas, inventory.cut)?,
        )
    })
    .map_err(|_| Error::Invalid("cannot inspect offline CAS"))??;
    if *verb == "review" {
        return Ok(declaration.bytes);
    }
    require(
        declaration.full,
        "commitment requires 20 CIDs and a non-synthetic tolerance",
    )?;
    let mut bytes = Vec::new();
    stdin
        .take(33)
        .read_to_end(&mut bytes)
        .map_err(|_| Error::Invalid("cannot read nonce"))?;
    let nonce = BlindingNonce::from_bytes(
        bytes
            .try_into()
            .map_err(|_| Error::Invalid("expected exactly 32 private bytes on stdin"))?,
    )
    .map_err(|_| Error::Invalid("weak blinding nonce"))?;
    if let [policies, proof] = extra {
        let policies = ForecastLogPolicies::parse(&read(policies)?).map_err(Error::Invalid)?;
        return verify(&declaration, nonce, &policies, &read(proof)?);
    }
    let commitment = BlindedCommitment::commit_fuel_panel(declaration.digest(), nonce);
    line(object([
        ("registration_id", text(commitment.registration_id)),
        (
            "commitment_digest",
            text(commitment.commitment_digest.to_hex()),
        ),
    ]))
}

pub(super) fn verify(
    declaration: &Declaration,
    nonce: BlindingNonce,
    policies: &ForecastLogPolicies,
    proof: &[u8],
) -> Result<Vec<u8>> {
    let commitment = BlindedCommitment::commit_fuel_panel(declaration.digest(), nonce);
    let pinned = policies
        .find(GATE, declaration.policy)
        .ok_or(Error::Invalid("no matching owner log for this gate"))?;
    let (_, window) = pinned
        .verify_proof(&commitment, proof)
        .map_err(|_| Error::Invalid("invalid declaration proof"))?;
    if window.earliest_unix_secs <= declaration.cut || window.latest_unix_secs >= declaration.opens
    {
        return Err(Error::Refusal(608));
    }
    line(object([
        ("verification", text("supplied_policy_and_window_only")),
        ("policy_digest", text(declaration.policy.to_hex())),
        (
            "commitment_digest",
            text(commitment.commitment_digest.to_hex()),
        ),
        ("proof_digest", text(hash(proof).to_hex())),
        ("earliest_unix_secs", number(window.earliest_unix_secs)),
        ("latest_unix_secs", number(window.latest_unix_secs)),
        ("outcome_access", Value::Bool(false)),
    ]))
}

/// Command-line adapter for local public capture review. Never prints input text on errors.
pub fn run() -> std::result::Result<(), String> {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let args: Vec<_> = args.iter().map(String::as_str).collect();
    let bytes = evaluate(&args, std::io::stdin().lock()).map_err(|e| match e {
        Error::Refusal(code) => format!("FPLINE-REF-{code}"),
        Error::Invalid(message) => message.to_owned(),
    })?;
    std::io::stdout()
        .lock()
        .write_all(&bytes)
        .map_err(|_| "cannot write result".to_owned())
}
