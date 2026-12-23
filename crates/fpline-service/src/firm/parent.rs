//! BD-141. An optional reviewed disclosure is a separate material input.
//! A caller of the read verb cannot assert an issuer mapping, provide a
//! number or attach evidence. A missing comparison never licenses a ladder.
use super::*;
use crate::fuel_inputs::codec::atoms as a;
use fpline_core::hash::hash;
use fpline_firm::ladder::{Disclosure, ParentProvenance};
use fpline_harvest::SourceCatalog;
use fpline_registry::{AutomatedAccess, KeyRequirement, SourceAccess};
use fpline_time::AvailabilityTime;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct Pin {
    input: RetainedSourceInput,
    source: String,
    terms: Digest,
    admission: Digest,
    available: AvailabilityTime,
    selection: ParentSelection,
}

impl Pilot {
    /// Install a source-owner review of an exact byte range in a captured
    /// filing. The same signed edition may acquire a reference once. Wrong
    /// scope is retained for a visible, undecidable comparison.
    pub fn attach_parent_disclosure(
        &mut self,
        snapshot: Digest,
        document: &CapturedBytes,
        catalog: &SourceCatalog,
        selection: ParentSelection,
        view: &ViewContext<'_>,
    ) -> Result<()> {
        let source = document.source_key();
        if document.evidence().catalog() != catalog.pin() {
            return Err(Error::Terms);
        }
        let card = catalog.source(source).ok_or(Error::Terms)?;
        let terms = catalog.terms(source).ok_or(Error::Terms)?;
        if card.access != SourceAccess::PublicKeyless
            || terms.key_requirement != KeyRequirement::None
        {
            return Err(Error::Wall);
        }
        if !terms.valid
            || !matches!(
                terms.automated_access,
                AutomatedAccess::Permitted | AutomatedAccess::Silent
            )
            || source.starts_with("sec.edgar")
            || source.starts_with("ebb.")
        {
            return Err(Error::Terms);
        }
        let input = harvest_store::retain_source_input(document).map_err(|_| Error::Replay)?;
        if input.world != self.world {
            return Err(Error::World);
        }
        let pin = Pin {
            input,
            source: source.to_owned(),
            terms: catalog.terms_digest(source).ok_or(Error::Terms)?,
            admission: document
                .admission()
                .fingerprint()
                .map_err(|_| Error::Replay)?,
            available: document.admission().available_to_decider,
            selection,
        };
        pin.authorize(view)?;
        if !pin.available.available_by(view.viewer.at()) {
            return Err(Error::Future);
        }
        pin.extract(document.bytes())?;
        let edition = self
            .issuers
            .values_mut()
            .flat_map(|history| &mut history.editions)
            .find(|edition| edition.digest == snapshot)
            .ok_or(Error::Unavailable)?;
        if edition
            .inputs
            .iter()
            .any(|i| i.raw.source_sha256 == pin.input.raw.source_sha256)
        {
            return Err(Error::Authority);
        }
        if edition.parent.as_ref().is_some_and(|old| old != &pin) {
            return Err(Error::Supersession);
        }
        edition.parent = Some(pin);
        Ok(())
    }
}

impl Pin {
    pub(super) fn storage_material(&self, view: &ViewContext<'_>) -> Result<&SourceRestrictions> {
        self.authorize(view)?;
        if !self.available.available_by(view.viewer.at()) {
            return Err(Error::Future);
        }
        Ok(&self.input.restrictions)
    }

    fn authorize(&self, view: &ViewContext<'_>) -> Result<()> {
        fpline_firm::access(
            &self.input.world,
            &self.input.restrictions,
            self.input.raw.content_digest,
            view,
        )
    }

    fn extract(&self, bytes: &[u8]) -> Result<Disclosure> {
        if hash(bytes) != self.input.raw.content_digest {
            return Err(Error::Replay);
        }
        Disclosure::extract(
            bytes,
            &self.selection,
            ParentProvenance {
                sha256: self.input.raw.source_sha256,
                receipt: self.input.committed.digest,
                terms: self.terms,
                admission: self.admission,
            },
        )
    }

    pub(super) fn observe(
        &self,
        node: &ServiceNode,
        view: &ViewContext<'_>,
        cut: &QueryCut,
    ) -> Result<Option<Disclosure>> {
        // A later or undisclosable independent document must not leak its
        // existence, comparison or digest into an otherwise visible result.
        if !self.available.available_by(cut.at()) || self.authorize(view).is_err() {
            return Ok(None);
        }
        let inputs = [&self.input];
        // Check both the material permission and its underlying capture
        // before asking whether the receipt exists in this ledger prefix.
        if !matches!(
            harvest_store::guard_source_inputs(&node.ledger, &inputs, view)
                .map_err(|_| Error::Replay)?,
            Projected::Visible(())
        ) {
            return Ok(None);
        }
        let anchor = node.anchor_at(cut.anchor().as_str()).ok_or(Error::Replay)?;
        if !harvest_store::source_at_cut(
            &node.ledger,
            &self.input,
            anchor,
            cut.at(),
            &mut BTreeMap::new(),
        )
        .map_err(|_| Error::Replay)?
        {
            return Ok(None);
        }
        let Projected::Visible(verified) =
            harvest_store::project_source_inputs(&node.ledger, &node.cas, &inputs, view)
                .map_err(|_| Error::Replay)?
        else {
            return Ok(None);
        };
        if verified.len() != 1 || verified[0].source_key != self.source {
            return Err(Error::Replay);
        }
        let bytes = store::read(
            &node.cas,
            self.input.raw.cas_root,
            fpline_harvest::response::MAX_RESPONSE_BYTES,
        )?;
        self.extract(&bytes).map(Some)
    }

    /// Keep offsets and selection policy in the private, authenticated
    /// deployment. No copied term or excerpt is trusted on restart.
    pub(super) fn encode(&self) -> Result<J> {
        Ok(a::object([
            (
                "input",
                harvest_store::encode_source_input(&self.input).map_err(|_| Error::Replay)?,
            ),
            ("source", a::text(&self.source)),
            ("terms", a::text(self.terms)),
            ("admission", a::text(self.admission)),
            ("available", a::availability(self.available)),
            (
                "selection",
                json::parse(&self.selection.canonical()?).map_err(|_| Error::Replay)?,
            ),
        ]))
    }

    pub(super) fn decode(value: &J) -> Result<Self> {
        let get = |key| value.get(key).ok_or(Error::Replay);
        let pin = Self {
            input: harvest_store::decode_source_input(get("input")?).map_err(|_| Error::Replay)?,
            source: a::field(value, "source")
                .map_err(|_| Error::Replay)?
                .to_owned(),
            terms: a::digest(get("terms")?).map_err(|_| Error::Replay)?,
            admission: a::digest(get("admission")?).map_err(|_| Error::Replay)?,
            available: a::read_availability(get("available")?).map_err(|_| Error::Replay)?,
            selection: ParentSelection::parse(
                &json::encode(get("selection")?).map_err(|_| Error::Replay)?,
            )?,
        };
        if &pin.encode()? != value {
            return Err(Error::Replay);
        }
        Ok(pin)
    }
}
