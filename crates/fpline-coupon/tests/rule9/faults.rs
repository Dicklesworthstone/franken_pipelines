//! Registrations shared by the producers and the independent Rule 9 reader.
//! No class, control or trial limit is taken from the submitted log.

use fpline_core::{Digest, hash::hash};
use fpline_coupon::mutation::{ControlId, FaultLibrary, MutationKind};
use std::collections::BTreeMap;

pub struct Registration {
    digest: Digest,
    trials: u32,
    controls: BTreeMap<&'static str, [ControlId; 1]>,
}

pub fn registered(bead: &str) -> Option<Registration> {
    let (digest, trials, rows): (_, _, &[(&str, &str)]) = match bead {
        "BD-031" => (hash(b"bd031.spine_fault_library.v1"), 1_000, &[
            ("lost_unflushed_write", "po_trench_9_checksum_and_crash_rollback"),
            ("reordered_unflushed_write", "po_trench_9_flush_barrier"),
            ("torn_segment", "f2a_quarantine_no_rewrite"),
            ("failed_dir_publish", "po_trench_9_dir_sync_rollback"),
            ("flush_error", "writer_degraded_542_and_505"),
            ("lost_cas_chunk", "ob_seal_abort_or_restage"),
            ("duplicate_apply", "idempotent_batch_dedup"),
            ("mid_commit_crash", "f2b_staged_tx_stop_and_repair"),
        ]),
        "BD-039" => (hash(b"bd039.scorer_control_library.v1"), 8, &[
            ("width_inflation", "tol_score_sharpness_and_proper_loss"),
            ("constant_climatology", "n_clim_skill_nonpositive"),
            ("late_registration", "fpline_ref_608_pre_disclosure_receipt"),
            ("leaked_truth", "sec35_5_clairvoyant_zero_loss_detector"),
            ("always_refuse", "e_refuse_denominator_gate"),
        ]),
        "BD-147" => (hash(b"bd147.local_resume_library.v1"), 1_000, &[
            ("before_release", "admitted_turn_replay"),
            ("after_release", "discard_unpublished_release"),
            ("after_dispatch", "single_durable_cut"),
            ("after_cut", "committed_reply_replay"),
        ]),
        _ => return None,
    };
    let controls = rows.iter().map(|&(class, control)| (class, [ControlId::new(control)])).collect();
    Some(Registration { digest, trials, controls })
}

impl FaultLibrary for Registration {
    fn library_digest(&self) -> Digest {
        self.digest
    }
    fn has_class(&self, class: &str) -> bool {
        self.controls.contains_key(class)
    }
    fn controls(&self, class: &str) -> &[ControlId] {
        self.controls.get(class).map_or(&[], |ids| ids.as_slice())
    }
    fn trials(&self, class: &str) -> u32 {
        if self.has_class(class) { self.trials } else { 0 }
    }
    fn kind(&self, class: &str) -> Option<MutationKind> {
        self.has_class(class).then_some(MutationKind::Deterministic)
    }
}
