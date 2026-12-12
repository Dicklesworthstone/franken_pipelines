//! Operator-installed source and timing verification for an authorized forecast read.
//! The service supplies the ledger history and selects the retained receipt and source digest.

use fpline_core::{Digest, hash::hash};
use fpline_forecast::{
    BlindedCommitment, BlindingNonce, ForecastRegistration, IndependentTimeReceipt,
    LedgerForecastError,
    resolved_score::{
        ForecastResolutionRule, ForecastVerification, ResolutionReplay, ResolutionTarget,
        RetainedForecastHistory, SourceResolution, VerifiedForecastScore, VerifiedReceiptWindow,
        verify_forecast_score,
    },
};

use crate::{ServiceNode, VerifiedSession};

/// The exact request for access to an immutable capture and its disclosure evidence.
/// The earliest supported cut instant bounds both capture and proof availability.
pub struct ForecastReadScope<'a> {
    pub session: &'a VerifiedSession,
    pub anchor_id: &'a str,
    pub anchor_digest: Digest,
    pub cut_earliest_unix_secs: i64,
    pub registration_id: &'a str,
    pub rule: &'a ForecastResolutionRule,
    pub source_digest: Digest,
}

impl<'a> ForecastReadScope<'a> {
    pub(crate) fn authorize(
        self, verifier: &'a dyn ForecastReadVerifier,
    ) -> Result<AuthorizedForecastRead<'a>, VerificationError> {
        if !verifier.authorize(&self) { return Err(VerificationError::Denied); }
        if verifier.source_policy() != self.rule.source_policy || verifier.time_policy() != self.rule.time_policy {
            return Err(VerificationError::Unavailable);
        }
        Ok(AuthorizedForecastRead { scope: self, verifier })
    }
}

/// Capability issued by the daemon after its vault, filing, world and provider checks.
pub struct AuthorizedForecastRead<'a> {
    scope: ForecastReadScope<'a>,
    verifier: &'a dyn ForecastReadVerifier,
}

impl<'a> AuthorizedForecastRead<'a> {
    pub fn scope(&self) -> &ForecastReadScope<'a> { &self.scope }
}

/// Configured by the embedding operator. Policy digests identify the trusted implementations.
/// Authorization checks current disclosure rights, including revocations. Each protected
/// operation must enforce the same rights and cut at the time of access. Source selection
/// must limit both captures and disclosure proofs to material available at that cut.
pub trait ForecastReadVerifier: Send + Sync {
    fn source_policy(&self) -> Digest;
    fn time_policy(&self) -> Digest;
    fn authorize(&self, scope: &ForecastReadScope<'_>) -> bool;
    fn read_source(&self, access: &AuthorizedForecastRead<'_>) -> Result<Vec<u8>, LedgerForecastError>;
    fn resolve_source(
        &self, access: &AuthorizedForecastRead<'_>, bytes: &[u8],
    ) -> Result<SourceResolution, LedgerForecastError>;
    fn verify_receipt(
        &self, access: &AuthorizedForecastRead<'_>, commitment: &BlindedCommitment,
        receipt: &IndependentTimeReceipt,
    ) -> Result<VerifiedReceiptWindow, LedgerForecastError>;
}

impl ServiceNode {
    /// Install or replace the trusted verifier for this process.
    pub fn install_forecast_verifier(&mut self, verifier: Box<dyn ForecastReadVerifier>) {
        self.forecast_verifier = Some(verifier);
    }
}

#[derive(Debug)]
pub(crate) enum VerificationError { Unavailable, Denied, Failed }

struct ReplayOwner<'a, 'scope> {
    access: &'a AuthorizedForecastRead<'scope>,
    commitment: &'a BlindedCommitment,
    receipt: &'a IndependentTimeReceipt,
    window: VerifiedReceiptWindow,
    history: RetainedForecastHistory,
}

fn mismatched() -> LedgerForecastError {
    LedgerForecastError::InvalidReceipt("verification inputs differ from the authorized read")
}

impl ForecastVerification for ReplayOwner<'_, '_> {
    fn source_policy(&self) -> Digest { self.access.verifier.source_policy() }
    fn time_policy(&self) -> Digest { self.access.verifier.time_policy() }

    fn verify_receipt(
        &self, commitment: &BlindedCommitment, receipt: &IndependentTimeReceipt,
    ) -> Result<VerifiedReceiptWindow, LedgerForecastError> {
        if commitment != self.commitment || receipt != self.receipt { return Err(mismatched()); }
        Ok(self.window)
    }

    fn resolve_source(
        &self, anchor: Digest, target: &ResolutionTarget, search: &str, bytes: &[u8],
    ) -> Result<SourceResolution, LedgerForecastError> {
        let scope = self.access.scope();
        if anchor != scope.anchor_digest || target != &scope.rule.target
            || search != scope.rule.first_disclosure_search
        {
            return Err(mismatched());
        }
        self.access.verifier.resolve_source(self.access, bytes)
    }

    fn retained_history(
        &self, anchor: Digest, commitment: &BlindedCommitment,
    ) -> Result<RetainedForecastHistory, LedgerForecastError> {
        if anchor != self.history.anchor || commitment != self.commitment { return Err(mismatched()); }
        Ok(self.history.clone())
    }
}

pub(crate) fn check_window(window: VerifiedReceiptWindow, receipt: &IndependentTimeReceipt,
    information_cutoff: i64, read_cut: i64) -> Result<(), VerificationError> {
    if window.earliest_unix_secs <= information_cutoff
        || receipt.receipt_unix_secs < window.earliest_unix_secs
        || receipt.receipt_unix_secs > window.latest_unix_secs || window.latest_unix_secs >= read_cut {
        return Err(VerificationError::Failed);
    }
    Ok(())
}

pub(crate) fn verify_retained(
    access: AuthorizedForecastRead<'_>,
    registration: &ForecastRegistration, commitment: &BlindedCommitment, nonce: BlindingNonce,
    receipt: &IndependentTimeReceipt, history: RetainedForecastHistory,
    log: Option<&fpline_forecast::transparency::PinnedLog>,
) -> Result<VerifiedForecastScore, VerificationError> {
    let verifier = access.verifier;
    let failed = |_| VerificationError::Failed;
    receipt.validate_for(commitment).map_err(failed)?;
    let window = match log {
        Some(log) => log.verify(commitment, receipt),
        None if fpline_forecast::transparency::is_witnessed_log_proof(&receipt.proof_bytes) => {
            return Err(VerificationError::Unavailable);
        }
        None => verifier.verify_receipt(&access, commitment, receipt),
    }.map_err(failed)?;
    check_window(window, receipt, access.scope.rule.information_cutoff_unix_secs, access.scope.cut_earliest_unix_secs)?;
    let bytes = verifier.read_source(&access).map_err(failed)?;
    if bytes.is_empty() || hash(&bytes) != access.scope.source_digest { return Err(VerificationError::Failed); }
    let replay = ResolutionReplay {
        registration, rule: access.scope.rule, commitment, nonce, receipt,
        source_bytes: &bytes, history_anchor: access.scope.anchor_digest,
    };
    let owner = ReplayOwner { access: &access, commitment, receipt, window, history };
    let score = verify_forecast_score(replay, &owner).map_err(failed)?;
    if score.disclosure().earliest_public_disclosure_unix_secs > access.scope.cut_earliest_unix_secs {
        return Err(VerificationError::Failed);
    }
    Ok(score)
}
