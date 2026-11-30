BD-011 planted-secret fixture directory (INV-SUB-33, PO-CORE-02).

This repository is public: ZERO real credentials and ZERO secret-shaped literals
(AWS keys, GitHub tokens, private-key headers, SCADA passwords, etc.) are ever
committed to git.

Unit tests in `xtask/src/check_security.rs` and the e2e script
`tests/e2e/bd-011-security-pack.sh` construct synthetic planted-secret,
synthetic OT/SCADA credential (`FPLINE-REF-482`), and prompt-injection
(`FPLINE-REF-483`) payloads strictly at test runtime by concatenating split
fragments inside isolated scratch directories, then verify that:
  1. the scanner blocks every planted payload;
  2. no matched value ever appears in diagnostics or FMT-TESTLOG-1 logs
     (only finding_class, file, line, and salted BLAKE3 digest);
  3. removing the planted file and rescanning yields clean (stateless rescan).
