# Ratebase source replay

With the `m0-ratebase` feature enabled, `bls::reconstruct_from_captures` takes a
pinned notice and two frozen BLS response captures. The two input years and the
series come from the notice. The filing decoder checks each raw SHA-256, and the
RegScreen kernel checks the annual set fingerprints, the cut and the notice's
stated precision before calculating its six-decimal comparison. One capture may
supply both years. A result retains the mismatch and the observed precision when
the published and reconstructed multipliers differ.

The caller owns capture rights, source admissions and notice selection. A replay
result alone provides no known-answer qualification or authority to charge.
