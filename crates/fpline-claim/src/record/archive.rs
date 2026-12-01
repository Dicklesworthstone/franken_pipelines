//! Canonical Claim export retains the numerical display and intended-use gate.
use super::{Claim, RecordError};
use crate::{
    BlockingAxis, ClaimError, GuardedOutput, Projected, Rendered, UseRequest,
    ViewContext, render_numeric_series,
};
use crate::record_archive::{RecordArchive, RecordArchiveKind, guard_record_archive};

impl Claim {
    /// Release a complete canonical Claim only as an authorized Artifact and
    /// only when its numerical state and intended use permit a value. Every
    /// transitive source must authorize this body's exact digest as bytes.
    ///
    /// A suppressed state carries no archive. Successful output retains the
    /// same anchor, vintage, uncertainty, finality and effective evidence ceiling
    /// as numerical rendering. These bytes neither prove a durable write nor
    /// grant continuing access after the current policy changes.
    pub fn project_archive(
        &self, context: &ViewContext<'_>, request: &UseRequest,
    ) -> Result<Projected<Result<Rendered<RecordArchive>, RecordError>>, ClaimError> {
        // A source whose existence was hidden cannot become an outer redaction
        // or public-naming diagnostic, even when the descriptor requests one.
        if matches!(self.numeric.record_input().parts().state.blocking_axis(),
            Some(BlockingAxis::HiddenExistence)) {
            return Ok(Projected::NotFound);
        }
        let output = GuardedOutput {
            world: self.world(), label: &self.label, existence: &self.descriptor.existence,
            digest: self.digest, rights: &self.rights,
        };
        let projected = guard_record_archive(output, context, || {
            // Reuse the actual numeric renderer so source proposition, basis,
            // resolution and qualification restrictions cannot diverge here.
            Ok(match render_numeric_series(Some(&self.numeric), request).map_err(RecordError::from)? {
                Rendered::NotFound => Rendered::NotFound,
                Rendered::State { blocking } => Rendered::State { blocking },
                Rendered::Value {
                    value: _, anchor, metadata, finality, qualification_restrictions, knowledge, ceiling,
                } => Rendered::Value {
                    value: RecordArchive::from_canonical(output, RecordArchiveKind::Claim,
                        self.id.as_str(), &self.body)?,
                    anchor, metadata, finality, qualification_restrictions, knowledge, ceiling,
                },
            })
        })?;
        Ok(match projected {
            Projected::Visible(Ok(Rendered::NotFound)) => Projected::NotFound,
            other => other,
        })
    }
}
