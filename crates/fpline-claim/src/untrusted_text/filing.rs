use super::{InjectionPatterns, Origin, UntrustedText, UntrustedTextError};
use crate::{ClaimError, FilingSelection, FilingValueView, Label, Projected, SourceRestrictions, ViewContext, project_filing_calculation};

impl FilingSelection {
    /// Convert an actual selected textual filing cell into the shared data-only
    /// boundary. Current disclosure of every influential source precedes even
    /// the value-kind diagnostic. The original selection, raw capture digest,
    /// parser, language, cut and complete lineage stay attached.
    ///
    /// The text SHA-256 is calculated over the decoded UTF-8 carried by the
    /// filing record. It differs from the capture SHA-256 when XML entities or
    /// extraction changed the representation. This verifies no source signature.
    pub fn project_untrusted_text(
        &self, patterns: &InjectionPatterns, sender: &Label, context: &ViewContext<'_>,
    ) -> Result<Projected<Result<UntrustedText, UntrustedTextError>>, ClaimError> {
        if !self.material_source_sha256s().iter().all(|source| self.source_restrictions().rights.sources().iter()
            .any(|right| right.source.as_bytes() == source.as_bytes())) { return Ok(Projected::NotFound); }
        project_filing_calculation(&self.scope().world, &[self], &[], sender, context, || {
            let FilingValueView::Text(text) = self.fact().value() else { return Err(UntrustedTextError::TextRequired); };
            let restrictions = SourceRestrictions {
                label: self.source_restrictions().label.join(sender)?,
                rights: self.source_restrictions().rights.clone(),
            };
            UntrustedText::finish(Origin::Filing(Box::new(self.clone())), text.clone(), restrictions, patterns)
        })
    }
}
