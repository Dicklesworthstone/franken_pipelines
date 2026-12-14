//! Exact authority-file identities shared by backup, verification and restore.
use super::*;
use crate::anchor::{Anchor, anchor_number, decode_stored_anchor_json};

pub(super) const VAULT_RECEIPT: &str = "forecast_vault";

#[derive(Clone)]
pub(super) struct ManifestFile {
    pub path: Vec<String>,
    pub digest: [u8; 32],
    pub byte_len: Option<u64>,
}

fn receipt_path(bundle: &EvidenceRecoveryBundle, id: &str) -> Result<Option<Vec<String>>, RecoveryError> {
    let bad = || RecoveryError::Io(format!("noncanonical recovery receipt `{id}`"));
    if let Some(stem) = id.strip_prefix("cas_root:") {
        if parse_hex32_lower(stem).is_none() { return Err(bad()); }
        return Ok(Some(vec!["cas".into(), "roots".into(), format!("{stem}.root")]));
    }
    if let Some(anchor) = id.strip_prefix("anchor:") {
        if anchor != bundle.anchor_id || anchor_number(anchor).is_none() { return Err(bad()); }
        return Ok(Some(vec!["ops".into(), format!("{anchor}.json")]));
    }
    if let Some(name) = id.strip_prefix("combiner:") {
        let canonical = name.strip_prefix("tx-").and_then(|s| s.strip_suffix(".commit"))
            .or_else(|| name.strip_prefix("segment-").and_then(|s| s.strip_suffix(".seg")))
            .is_some_and(|s| parse_hex32_lower(s).is_some());
        if !canonical { return Err(bad()); }
        return Ok(Some(vec!["ledger".into(), "combiner".into(), name.into()]));
    }
    if id == VAULT_RECEIPT {
        if !bundle.blinding_vault_included { return Err(bad()); }
        return Ok(Some(vec!["ops".into(), "forecast_vault.json".into()]));
    }
    // Other external receipt kinds remain explicitly missing until an adapter
    // knows how to retain them. Never interpret a receipt id as a filesystem path.
    Ok(None)
}

pub(super) fn receipt_file(bundle: &EvidenceRecoveryBundle, receipt: &BundleExternalReceipt)
    -> Result<Option<ManifestFile>, RecoveryError>
{
    Ok(receipt_path(bundle, &receipt.receipt_id)?.map(|path| ManifestFile {
        path, digest: receipt.digest, byte_len: None,
    }))
}

pub(super) fn manifest_files(bundle: &EvidenceRecoveryBundle) -> Result<Vec<ManifestFile>, RecoveryError> {
    let mut files = Vec::new();
    for segment in &bundle.segments {
        if !ContextId::parse(&segment.context).is_some_and(|c| c.as_str() == segment.context) || segment.seq == 0 {
            return Err(RecoveryError::Io("noncanonical recovery context or generation".into()));
        }
        files.push(ManifestFile { path: vec!["ledger".into(), segment.context.clone(), format!("gen-{:06}.seg", segment.seq)],
            digest: segment.digest, byte_len: Some(segment.byte_len) });
    }
    for object in &bundle.cas_objects {
        files.push(ManifestFile { path: vec!["cas".into(), "chunks".into(), format!("{}.chunk", hex32(&object.root_digest))],
            digest: object.root_digest, byte_len: Some(object.byte_len) });
    }
    for receipt in &bundle.external_receipts {
        if let Some(file) = receipt_file(bundle, receipt)? { files.push(file); }
    }
    let mut paths = BTreeSet::new();
    if files.iter().any(|file| !paths.insert(file.path.clone())) {
        return Err(RecoveryError::Io("duplicate recovery file identity".into()));
    }
    Ok(files)
}

pub(super) fn read_file(root: &Path, file: &ManifestFile) -> Result<Option<Vec<u8>>, RecoveryError> {
    let (name, directories) = file.path.split_last().ok_or_else(|| RecoveryError::Io("empty recovery path".into()))?;
    let parts: Vec<&str> = directories.iter().map(String::as_str).collect();
    let Some(dir) = check_real_subdir_chain(root, &parts)? else { return Ok(None); };
    let path = dir.join(name);
    if !is_regular_present(&path)? { return Ok(None); }
    read_regular_bytes(&path).map(Some)
}

pub(super) fn verify_file(file: &ManifestFile, bytes: &[u8]) -> Result<(), RecoveryError> {
    let observed = *hash(bytes).as_bytes();
    if observed != file.digest {
        return Err(RecoveryError::BundleDigestMismatch { expected: hex32(&file.digest), observed: hex32(&observed) });
    }
    if file.byte_len.is_some_and(|expected| expected != bytes.len() as u64) {
        return Err(RecoveryError::Io(format!("recovery byte length mismatch for {}", file.path.join("/"))));
    }
    Ok(())
}

/// Validate every retained source before writing any target file, then recheck
/// each read during copying. An append after sealing cannot change the cut.
pub(super) fn copy_manifest(source: &Path, target: &Path, bundle: &EvidenceRecoveryBundle) -> Result<(), RecoveryError> {
    for name in ["ledger", "cas"] {
        if let Some(dir) = check_real_subdir_chain(source, &[name])? { validate_tree_entries(&dir)?; }
    }
    let files = manifest_files(bundle)?;
    for file in &files {
        let bytes = read_file(source, file)?.ok_or_else(|| {
            RecoveryError::Io(format!("retained recovery file is missing: {}", file.path.join("/")))
        })?;
        verify_file(file, &bytes)?;
    }
    for file in &files {
        let bytes = read_file(source, file)?.ok_or_else(|| {
            RecoveryError::Io(format!("retained recovery file disappeared while copying: {}", file.path.join("/")))
        })?;
        verify_file(file, &bytes)?;
        let (name, directories) = file.path.split_last().expect("nonempty validated manifest path");
        let parts: Vec<&str> = directories.iter().map(String::as_str).collect();
        let parent = ensure_real_subdir(target, &parts)?;
        write_atomic(&parent.join(name), &bytes)?;
    }
    Ok(())
}

/// Read the independently retained full anchor. A digest alone cannot recover
/// epochs, clocks or roots; legacy bundles without these bytes refuse restore.
pub fn load_recovery_anchor(root: &Path, bundle: &EvidenceRecoveryBundle) -> Result<Anchor, RecoveryError> {
    let receipt_id = format!("anchor:{}", bundle.anchor_id);
    let receipt = bundle.external_receipts.iter().find(|r| r.receipt_id == receipt_id)
        .ok_or_else(|| RecoveryError::Io("recovery bundle has no retained anchor archive; prepare a new bundle on the source host".into()))?;
    let file = receipt_file(bundle, receipt)?.ok_or_else(|| RecoveryError::Io("unsupported anchor receipt".into()))?;
    let bytes = read_file(root, &file)?.ok_or_else(|| RecoveryError::Io("retained recovery anchor is missing".into()))?;
    verify_file(&file, &bytes)?;
    let (_, anchor) = decode_stored_anchor_json(&bytes, &bundle.anchor_id, &bundle.world_id)
        .ok_or_else(|| RecoveryError::Io("invalid or foreign recovery anchor archive".into()))?;
    if *anchor.digest().as_bytes() != bundle.anchor_digest || *anchor.stack_lock_digest.as_bytes() != bundle.stack_lock_digest {
        return Err(RecoveryError::Io("retained anchor does not match the recovery manifest".into()));
    }
    Ok(anchor)
}

/// Missing portable authority in older manifests is visible in the class report.
pub(super) fn require_portable_receipts(bundle: &mut EvidenceRecoveryBundle) {
    for (required, reason) in [
        (format!("anchor:{}", bundle.anchor_id), "full anchor archive is not retained"),
        (VAULT_RECEIPT.to_owned(), "included forecast vault has no pinned digest"),
    ] {
        if required == VAULT_RECEIPT && !bundle.blinding_vault_included { continue; }
        if !bundle.external_receipts.iter().any(|receipt| receipt.receipt_id == required)
            && !bundle.absence_list.iter().any(|entry| entry.object_ref == required)
        {
            bundle.absence_list.push(BundleAbsenceEntry { object_ref: required, reason: reason.into() });
        }
    }
}
