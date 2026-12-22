//! eTariff owns a company token, not a registry of canonical CIDs.
//! Verify the owner's dated association against two independent sources.
use super::*;
use fpline_claim::{Existence, FilingDecisionScope, GuardedOutput, guard};
use fpline_filing::etariff::decode_etariff;
use fpline_harvest::{
    ecollection::{FeedForm, FeedSnapshot},
    pudl::{PudlRespondentId, PudlStagedRow},
};
use fpline_time::{AvailabilityTime, TimeInterval};

pub enum CidEvidence<'a> {
    Ecollection {
        feed: &'a FeedSnapshot,
        filing_id: &'a str,
    },
    Pudl {
        row: &'a PudlStagedRow,
        admission: &'a FilingAdmission,
    },
}

/// Supplied by the trusted source owner. There is no fallback from
/// impossible to verify assignments to name matching or token guessing.
/// Each admission's scope is CELL-SRC for the same principal.
/// The association's canonical bytes must themselves be admitted input.
pub struct FilerEvidence<'a> {
    pub decision: &'a FilingDecisionScope,
    pub operator: &'a ScopeId,
    pub cid: &'a str,
    pub company_token: &'a str,
    pub validity: TimeInterval,
    pub assignment: &'a FilingAdmission,
    pub respondent: CidEvidence<'a>,
    pub etariff_xml: &'a [u8],
    pub etariff: &'a FilingAdmission,
}

pub fn assignment_bytes(
    operator: &ScopeId,
    cid: &str,
    company_token: &str,
    validity: TimeInterval,
) -> Result<Vec<u8>> {
    if company_token.is_empty()
        || company_token.trim() != company_token
        || company_token.len() > 128
        || company_token.chars().any(char::is_control)
    {
        return Err(Error::OutOfScope);
    }
    encode([
        ("domain", V::string("fpline.ebb.ioc.filer/1")),
        ("operator", V::string(operator.as_str())),
        ("cid", V::string(cid)),
        ("company_token", V::string(company_token)),
        (
            "start",
            V::Number(validity.start().unix_seconds().to_string()),
        ),
        (
            "end_exclusive",
            V::Number(validity.end().unix_seconds().to_string()),
        ),
    ])
}

fn require(admission: &FilingAdmission, source: &[u8; 32], cut: &QueryCut) -> Result<Digest> {
    let pin = admission.fingerprint().map_err(|_| Error::Replay)?;
    if !admission
        .restrictions
        .rights
        .sources()
        .iter()
        .any(|r| r.source.as_bytes() == source)
    {
        return Err(Error::NoAccess);
    }
    if admission.sequence > cut.sequence() || !admission.available_to_decider.available_by(cut.at())
    {
        return Err(Error::Future);
    }
    Ok(pin)
}

impl FilerEvidence<'_> {
    pub(super) fn verify(
        self,
        posting: &Posting,
        decision: &FilingDecisionScope,
        raw: &FilingAdmission,
        cut: &QueryCut,
        view: &ViewContext<'_>,
    ) -> Result<(FilingAdmission, Digest)> {
        if self.decision != decision
            || self.operator != posting.operator()
            || self.cid != posting.scope().cid()
            || !self.validity.contains_interval(posting.scope().period())
        {
            return Err(Error::OutOfScope);
        }
        let assignment =
            assignment_bytes(self.operator, self.cid, self.company_token, self.validity)?;
        let assignment_pin = require(self.assignment, &sha256_bytes(&assignment), cut)?;
        let tariff_pin = require(self.etariff, &sha256_bytes(self.etariff_xml), cut)?;
        let (source, respondent_pin, cid_pin) = match self.respondent {
            CidEvidence::Ecollection { feed, filing_id } => {
                let capture = feed.capture();
                if capture.decision != *decision {
                    return Err(Error::OutOfScope);
                }
                let admission = &capture.admission;
                let pin = require(admission, capture.source_sha256.as_bytes(), cut)?;
                let mut items = feed.items().iter().filter(|v| v.filing_id == filing_id);
                let item = items.next().ok_or(Error::OutOfScope)?;
                if items.next().is_some()
                    || item.cid != self.cid
                    || !matches!(
                        item.form,
                        FeedForm::Form2 | FeedForm::Form2A | FeedForm::Form3QGas
                    )
                {
                    return Err(Error::OutOfScope);
                }
                if capture.retrieved_at > cut.at() || item.publication.instant > cut.at() {
                    return Err(Error::Future);
                }
                let selected = encode([
                    ("feed", V::string(feed.fingerprint().to_hex())),
                    ("filing", V::string(filing_id)),
                ])?;
                (admission, pin, hash(&selected))
            }
            CidEvidence::Pudl { row, admission } => {
                let pin = require(admission, row.artifact_sha256.as_bytes(), cut)?;
                row.validate().map_err(|_| Error::OutOfScope)?;
                if !matches!(&row.respondent,PudlRespondentId::Cid(cid) if cid==self.cid) {
                    return Err(Error::OutOfScope);
                }
                // The PUDL publication claim never establishes availability.
                (admission, pin, row.canonical_digest())
            }
        };
        let mut joined = raw.clone();
        for input in [self.assignment, self.etariff, source] {
            let dest = &mut joined.restrictions;
            dest.label = dest
                .label
                .join(&input.restrictions.label)
                .map_err(|_| Error::NoAccess)?;
            dest.rights = dest
                .rights
                .join(&input.restrictions.rights)
                .map_err(|_| Error::NoAccess)?;
            let (AvailabilityTime::Supported(a), AvailabilityTime::Supported(b)) =
                (joined.available_to_decider, input.available_to_decider)
            else {
                return Err(Error::Future);
            };
            joined.available_to_decider = AvailabilityTime::Supported(
                fpline_time::SupportedTime::new(
                    a.earliest().max(b.earliest()),
                    a.latest().max(b.latest()),
                )
                .map_err(|_| Error::Future)?,
            );
            if (input.sequence, input.ordinal) > (joined.sequence, joined.ordinal) {
                joined.sequence = input.sequence;
                joined.ordinal = input.ordinal;
            }
        }
        let proof = hash(&encode([
            ("domain", V::string("fpline.ebb.ioc.filer-evidence/1")),
            ("assignment", V::string(assignment_pin.to_hex())),
            ("etariff", V::string(tariff_pin.to_hex())),
            ("respondent", V::string(respondent_pin.to_hex())),
            ("row", V::string(cid_pin.to_hex())),
            (
                "raw",
                V::string(raw.fingerprint().map_err(|_| Error::Replay)?.to_hex()),
            ),
            ("posting", V::string(posting.fingerprint()?.to_hex())),
        ])?);
        if !matches!(
            guard(
                Some(GuardedOutput {
                    world: &decision.world,
                    label: &joined.restrictions.label,
                    rights: &joined.restrictions.rights,
                    existence: &Existence::ContentOnly,
                    digest: proof
                }),
                view,
                || ()
            ),
            Ok(Projected::Visible(()))
        ) {
            return Err(Error::NoAccess);
        }
        let document = decode_etariff(self.etariff_xml).map_err(|_| Error::Drift)?;
        if document.tariffs().is_empty()
            || document
                .tariffs()
                .iter()
                .any(|t| t.company_id() != Some(self.company_token))
        {
            return Err(Error::OutOfScope);
        }
        joined.witness = proof;
        Ok((joined, proof))
    }
}
