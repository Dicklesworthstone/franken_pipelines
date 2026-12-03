# Independent BD-014 arithmetic inputs

The audit agent independently evaluated the plan's stipulated rational definitions
using Python Fraction, without reading or executing candidate Rust. These are
illustrative arithmetic inputs, not qualified tariff or measurement evidence.

The exact `independent-oracles.json` SHA-256 is
`af44c0130f399668c6ffc5fe9918be20e9cd36aced242efeaaa69f2a5860bcdb`.
Its generator SHA-256 is
`1689f1d828d028257fe0c977d9dc0a7a0a64ce0e6132eb1a2c6e991aacb46baf`.
`oracles.rs` checks the SHA-256 and reads the exact results and display scales
directly from that JSON. The tests also cite the BLAKE3 digest of those same bytes.
