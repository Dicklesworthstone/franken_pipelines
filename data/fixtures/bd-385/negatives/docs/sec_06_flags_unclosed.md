# Part II — Core Guarantees (Fixture Excerpt)

### 6.5 Hard-false flags (D-02)

Humans sign. The system supplies the evidence and the record of who signed what. D-02, as amended by ADR-LEAD-01, fixes the set at ten; `return_to_service` is the one spelling of that flag.

<!-- generated: flags all -->
| Flag | The act it refuses to claim | Anchor | Accountable human |
|---|---|---|---|
| `execution_authorized` | Any authority to operate a facility | 192.3; 192.631(b)(1); 195.446(b) | Controller; operator management |
| `integrity_signoff` | That remediation makes a condition "unlikely to pose a threat" | 192.933(a); 195.452(h)(1); 192.712(f) | Person designated under 192.933(d)(1)(vi); SME and responsible operator management |
| `maop_of_record_claim` | That a pressure is the MAOP of record | 192.619(a), (f); 192.624(c) | The operator's MAOP record owner |
| `regulatory_compliance_claim` | That the operator complies with a rule | 192.631(j)(1); 192.807 | Operator compliance owner |
| `custody_transfer_certified` | That a quantity is a certified custody-transfer measurement | Tariff measurement sections govern custody [OPEN-CORE-3] | Measurement authority under the tariff |
| `filing_claim` | That a filing or notification has been made or is true | 192.18; 18 CFR 260.1; 18 CFR 1c.1(a)(2) | Filing officer |
| `return_to_service` | That a segment may return to service or full pressure | 192.933(d)(1); 49 CFR 190.233 | Operator management |
| `tariff_effectiveness_claim` | That a tariff, rate or tariff record is legally in force, effective or final | NGA §4(d)–(e); 18 CFR 154.501(a)(1) | The pipeline's tariff officer, reporting FERC's act |
| `hca_designation` | That a segment is or is not in an HCA, MCA or class location | B6 INV-SAFE-01, INV-SAFE-08: attested operator act, NULL-never-inferred | Operator integrity programme |
| `no_leak_claim` | That no leak exists | B6 §8.5 refusal 403: "no leak" under stale or transient telemetry | Controller and LDS owner |
<!-- end generated -->

Authored prose below the generated flag table remains owned by the plan's editors and must survive regeneration byte-for-byte.

<!-- generated: flags all -->
| Flag | The act it refuses to claim | Anchor | Accountable human |
|---|---|---|---|
