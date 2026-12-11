# Verifying a forecast commitment before its outcome is known

The daemon can check when a transparency log and an independent witness saw a blinded forecast commitment. The same check is available after resolution against the proof retained in CELL-FCST.

## Enroll a log

Obtain the log's Ed25519 verification key, its independent witness's Ed25519 verification key, and a trusted starting checkpoint through the operator's trust process. Store the following JSON in an owner-controlled file. Replace the angle-bracketed values with the actual public keys, SHA-256 tree root, and question identifier. The sample checkpoint size and Unix time illustrate the field types.

```json
{
  "schema": "fpline.forecast-log-policies/1",
  "logs": [{
    "question_id": "<question identifier>",
    "log_id": "<log identifier>",
    "log_key": "<64 lowercase hex digits>",
    "witness_key": "<64 lowercase hex digits>",
    "pinned_size": 1024,
    "pinned_root": "<64 lowercase hex digits>",
    "pinned_at_unix_secs": 1796000000
  }]
}
```

Run `fplined --forecast-log-config policies.json --print-forecast-log-policies` to print each question's policy digests. Freeze the intended digest as `resolution_policy.time_policy` when registering the forecast. Start the M0 daemon with `--forecast-log-config policies.json` before the first registration for that question and world. Startup records the policies together in CELL-FCST. Enroll any alternate keys or checkpoints in advance. The print command is read-only. Historical verification requires both the original enrollment and the policy in the current configuration.

## Check a receipt

Pass the blinded commitment digest to the enrolled log and obtain the canonical `LogReceiptProof` signed for this protocol. The log signs the Merkle tree head and the independent witness signs the specific leaf, checkpoint and receipt time window. Send the public commitment digest to the log. Keep the private forecast opening and nonce with the reviewer.

```sh
fpline forecast show "$FORECAST_ID" --verify-receipt --log-proof-hex "$PROOF_HEX" --as-of "$ANCHOR"
```

Use a retained anchor that includes the commitment and whose earliest time is later than the witness window. A successful response identifies the policy, proof digest, checkpoint size and both bounds of the attested window. The read leaves the forecast unresolved and `counted_eligible` false. To retain that proof in CELL-FCST while the forecast is open, run the following command with a fresh forecast-family idempotency key.

```sh
fpline forecast receipt record "$FORECAST_ID" --log-proof-hex "$PROOF_HEX" --key "$RECEIPT_KEY"
```

The daemon authenticates the receipt before appending it. Retrying with the same key and request recovers the committed receipt. The original resolution can then omit all receipt arguments. A historical read at an earlier anchor shows only the evidence available there.

Run `fpline forecast show "$FORECAST_ID" --verify-receipt` to verify the stored proof at any anchor that includes it. The `receipt_source` field distinguishes a receipt recorded before resolution from one first supplied with the outcome. To verify outcome evidence and recompute the score as well, `forecast show --verify` requires an installed source verifier for the committed source policy. The native log verifier can authenticate the time evidence for that full replay.
