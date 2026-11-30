# BD-017 registry schema fixtures

Every tariff, business-day rule, source card and permission here is explicitly synthetic. No file authorizes collection or represents reviewed public-source evidence. The timezone digest refers to the retained IANA 2026c America/Chicago TZif fixture in fpline-time; loading its reference does not validate or qualify a clock.

Each of the seven directories has input.toml, an independently rendered canonical.toml, and a malformed invalid.toml. The canonical files were rendered from explicit fixture records without executing the candidate Rust loader. Refusal and verb baseline skeletons are empty; their nonempty.toml files exercise the complete row schemas. Tests do not regenerate these targets.

Citation digests identify the exact source.txt bytes under crates/fpline-registry/fixtures. Source terms, licence and robots hashes likewise identify the accompanying deliberately synthetic text files. Epoch changes and source bytes remain visible in canonical output. No formal independent review or gate admission is claimed by these local regression fixtures.
