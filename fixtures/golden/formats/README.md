# BD-013 wire fixtures

The binary files were authored independently from the documented byte layout,
without executing the Rust encoder. SHA-256, BLAKE3 and CRC32C generators were
checked against published known answers before pinning these bytes.

FMT-QTY-1 v1 has no fictitious predecessor. Kind 65535 and its v1/v2/v3 records
exist only to test live-version dispatch and migration. They are not registered
as a durable production format.

The testlog protocol sample is fixture data, not evidence of a live test run.
Its source-inputs.json contains the exact public fixture strings whose digests
are named in run.start. Semantic witness qualification remains BD-042's work.

A format change adds a new version; do not regenerate existing golden bytes from
the candidate under test.
