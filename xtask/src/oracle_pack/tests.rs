use super::*;

const ORDER_FILE: &str = "sources/order-809/2015-09275.xml";

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap()
}

fn real() -> (Files, Roster) {
    load(
        &root().join("fixtures/oracles/time"),
        &root().join("docs/delivery/roster.toml"),
    )
    .unwrap()
}

fn get(files: &Files, name: &str) -> String {
    String::from_utf8(files[name].clone()).unwrap()
}

fn set(files: &mut Files, name: &str, content: String) {
    files.insert(name.to_owned(), content.into_bytes());
}

/// Replace the first `from`, which must be there.
fn edit(files: &mut Files, name: &str, from: &str, to: &str) {
    let old = get(files, name);
    assert!(old.contains(from), "{name} has no {from:?}");
    set(files, name, old.replacen(from, to, 1));
}

/// Write a manifest that pins the files as they now stand, so a test reaches the check it is about.
fn repin(files: &mut Files) {
    files.remove(MANIFEST);
    let mut out = "schema = 1\npack = \"time\"\ntzdata_release = \"2026f\"\n".to_owned();
    for (path, raw) in &*files {
        let serves = SERVES
            .iter()
            .find(|(name, _)| name == path)
            .map_or(&[][..], |(_, ids)| ids);
        out += &format!(
            "\n[[file]]\npath = \"{path}\"\nsha256 = \"{}\"\nblake3 = \"{}\"\nserves = {serves:?}\n",
            sha256::hex_digest(raw),
            blake3::hex_digest(raw)
        );
    }
    set(files, MANIFEST, out);
}

/// The real pack with everything it still lacks filled in by stand-ins. The three "tariffs" are copies of Order
/// No. 809, and one has a changed time. They show what the checker accepts and say nothing about any real tariff.
fn complete() -> (Files, Roster) {
    let (mut files, roster) = real();
    let order = get(&files, ORDER_FILE);
    let (head, order_rows) = {
        let cycles = get(&files, CYCLES);
        let at = cycles.find("[[row]]").unwrap();
        (cycles[..at].to_owned(), cycles[at..].to_owned())
    };
    let (capture_head, order_capture) = {
        let captures = get(&files, CAPTURES);
        let at = captures.find("[[capture]]").unwrap();
        let end = captures.find("[[capture]]\nid = \"iana-tzdata\"").unwrap();
        (captures.clone(), captures[at..end].to_owned())
    };
    let (mut cycles, mut captures) = (head + &order_rows, capture_head);
    for id in &SOURCES[1..] {
        let path = format!("sources/{id}/stand-in.xml");
        let mut source = order.clone();
        let mut rows = order_rows.replace("\"order-809\"", &format!("\"{id}\""));
        if *id == "tariff-viking" {
            let (start, end) = (342_205, 343_442);
            let old = sha256::hex_digest(&source.as_bytes()[start..end]);
            let changed = source[start..end].replacen("7:00 PM", "7:30 PM", 1);
            source.replace_range(start..end, &changed);
            rows = rows
                .replace(&old, &sha256::hex_digest(changed.as_bytes()))
                .replace("\"D 19:00\"", "\"D 19:30\"");
            rows += "\n[[difference]]\nsource_id = \"tariff-viking\"\ncycle = \"ID3\"\n\
                     field = \"nominations_leave_control\"\norder_809 = \"D 19:00\"\ntariff = \"D 19:30\"\n";
        }
        captures += &order_capture
            .replace("\"order-809\"", &format!("\"{id}\""))
            .replace("www.federalregister.gov", "etariff.ferc.gov")
            .replace(ORDER_FILE, &path)
            .replace(
                &sha256::hex_digest(order.as_bytes()),
                &sha256::hex_digest(source.as_bytes()),
            );
        cycles += &format!("\n{rows}");
        set(&mut files, &path, source);
    }
    set(&mut files, CYCLES, cycles);
    set(
        &mut files,
        CAPTURES,
        captures.replace("reviewer = \"\"", "reviewer = \"codex-build-1\""),
    );
    let review = get(&files, REVIEW)
        .replace("status = \"pending\"", "status = \"accepted\"")
        .replace(
            "reviewed_at = \"\"",
            "reviewed_at = \"2027-01-03T00:00:00Z\"",
        )
        .replace("\nreviewer = \"\"", "\nreviewer = \"codex-build-1\"")
        .replace(
            "bd016_implementer = \"\"",
            "bd016_implementer = \"codex-build-2\"",
        )
        .replace("ruling = \"\"", "ruling = \"stand-in\"")
        .replace("ruled_by = \"\"", "ruled_by = \"codex-build-1\"");
    set(&mut files, REVIEW, review);
    repin(&mut files);
    (files, roster)
}

fn names(findings: &[Finding]) -> BTreeSet<&'static str> {
    findings.iter().map(|finding| finding.check).collect()
}

#[test]
fn the_real_pack_lacks_only_the_tariffs_and_the_review() {
    let (files, roster) = real();
    let findings = check_pack(&files, &roster);
    let count = |check: &str| {
        findings
            .iter()
            .filter(|finding| finding.check == check)
            .count()
    };
    assert_eq!(
        names(&findings),
        [
            "capture_missing",
            "capture_unreviewed",
            "cycle_rows_complete",
            "plan_answer",
            "review_pending"
        ]
        .into(),
        "{findings:#?}"
    );
    for check in ["capture_missing", "cycle_rows_complete"] {
        for tariff in &SOURCES[1..] {
            assert!(
                findings
                    .iter()
                    .any(|f| f.check == check && f.detail.starts_with(tariff)),
                "{check} {tariff}"
            );
        }
        assert_eq!(count(check), 3);
    }
    let disputed: Vec<_> = findings
        .iter()
        .filter(|f| f.check == "plan_answer")
        .map(|f| &f.detail)
        .collect();
    assert_eq!(
        disputed,
        [
            "ID1 it_bumping: the order gives yes, plan 9.3 gives yes_with_epsq",
            "ID2 it_bumping: the order gives yes, plan 9.3 gives yes_with_epsq"
        ]
    );
    assert_eq!(
        (count("capture_unreviewed"), count("review_pending")),
        (6, 3)
    );
}

#[test]
fn a_complete_pack_passes() {
    let (files, roster) = complete();
    assert_eq!(check_pack(&files, &roster), []);
}

#[test]
fn each_seeded_defect_is_caught_by_its_own_check() {
    type Seed = fn(&mut Files);
    let (good, roster) = complete();
    let defects: &[(&str, Seed, &[&str])] = &[
        (
            "source bytes swapped",
            |f| edit(f, ORDER_FILE, "<RULE>", "<RULF>"),
            &["source_digest"],
        ),
        (
            "source digest swapped",
            |f| edit(f, CAPTURES, "sha256 = \"e3", "sha256 = \"e4"),
            &["source_digest"],
        ),
        (
            "pipeline site",
            |f| edit(f, CAPTURES, "etariff.ferc.gov", "ebb.example.com"),
            &["capture_host"],
        ),
        (
            "key in the address",
            |f| edit(f, CAPTURES, "09275.xml\"", "09275.xml?api_key=x\""),
            &["capture_key"],
        ),
        (
            "refused response",
            |f| edit(f, CAPTURES, "http_status = 200", "http_status = 403"),
            &["capture_status"],
        ),
        (
            "three requests",
            |f| edit(f, CAPTURES, "requests = 2", "requests = 3"),
            &["capture_budget"],
        ),
        (
            "no fetch time",
            |f| edit(f, CAPTURES, "2027-01-02T18:07:35Z", ""),
            &["capture_receipt"],
        ),
        (
            "no terms reading",
            |f| edit(f, CAPTURES, "2027-01-02T18:12:17Z", ""),
            &["capture_terms"],
        ),
        (
            "unreviewed edition",
            |f| edit(f, CAPTURES, "\"codex-build-1\"", "\"\""),
            &["capture_unreviewed"],
        ),
        (
            "capturer reviews the capture",
            |f| edit(f, CAPTURES, "\"codex-build-1\"", "\"claude-orchestrator\""),
            &["capture_self_review"],
        ),
        (
            "row missing",
            |f| edit(f, CYCLES, "cycle = \"ID3\"", "cycle = \"ID4\""),
            &["cycle_rows_complete"],
        ),
        (
            "row repeated",
            |f| edit(f, CYCLES, "cycle = \"ID3\"", "cycle = \"ID2\""),
            &["cycle_rows_complete"],
        ),
        (
            "span moved",
            |f| edit(f, CYCLES, "[339551, 340851]", "[339552, 340851]"),
            &["span_hash_matches"],
        ),
        (
            "no locator",
            |f| edit(f, CYCLES, "80 FR 23212, paragraph 83", ""),
            &["span_hash_matches", "value_in_span"],
        ),
        // The quoted bytes are untouched, so the span digest still holds and only reading them finds the change.
        (
            "ID2 flow at 17:30",
            |f| {
                edit(
                    f,
                    CYCLES,
                    "flow_starts = \"D 18:00\"",
                    "flow_starts = \"D 17:30\"",
                )
            },
            &["difference", "plan_answer", "value_in_span"],
        ),
        (
            "TIM confirmations at 16:31",
            |f| edit(f, CYCLES, "D-1 16:30", "D-1 16:31"),
            &["difference", "plan_answer", "value_in_span"],
        ),
        (
            "unknown bumping value",
            |f| {
                edit(
                    f,
                    CYCLES,
                    "it_bumping = \"prohibited\"",
                    "it_bumping = \"maybe\"",
                )
            },
            &["bumping_enum", "difference", "plan_answer", "value_in_span"],
        ),
        (
            "difference left out",
            |f| edit(f, CYCLES, "[[difference]]", "[[remark]]"),
            &["difference"],
        ),
        (
            "difference misstated",
            |f| {
                edit(
                    f,
                    CYCLES,
                    "order_809 = \"D 19:00\"",
                    "order_809 = \"D 18:00\"",
                )
            },
            &["difference"],
        ),
        (
            "transcriber rules on a disputed cell",
            |f| {
                edit(
                    f,
                    REVIEW,
                    "ruled_by = \"codex-build-1\"",
                    "ruled_by = \"claude-orchestrator\"",
                )
            },
            &["plan_answer"],
        ),
        (
            "clock under test made the tables",
            |f| edit(f, GENERATION, "iana-zdump", "fpline-time"),
            &["independence"],
        ),
        (
            "another tz release",
            |f| edit(f, GENERATION, "release = \"2026f\"", "release = \"2026c\""),
            &["tz_release"],
        ),
        (
            "one generation run",
            |f| edit(f, GENERATION, "runs = 2", "runs = 1"),
            &["generation"],
        ),
        (
            "civil date missing",
            |f| edit(f, CIVIL, "1900-03-01,-25508,1900,9,4,-21600\n", ""),
            &["civil_range"],
        ),
        (
            "wrong ISO week",
            |f| {
                edit(
                    f,
                    CIVIL,
                    "1900-03-01,-25508,1900,9,",
                    "1900-03-01,-25508,1900,10,",
                )
            },
            &["civil_range"],
        ),
        (
            "wrong offset",
            |f| {
                edit(
                    f,
                    CIVIL,
                    "2027-03-14,20891,2027,10,7,-18000",
                    "2027-03-14,20891,2027,10,7,-21600",
                )
            },
            &["gasday_rows"],
        ),
        (
            "24-hour spring day",
            |f| edit(f, GAS_DAYS, "1805032800,23", "1805032800,24"),
            &["gasday_rows"],
        ),
        (
            "transcriber reviews",
            |f| {
                edit(
                    f,
                    REVIEW,
                    "\nreviewer = \"codex-build-1\"",
                    "\nreviewer = \"claude-orchestrator\"",
                )
            },
            &["self_review"],
        ),
        (
            "clock implementer reviews",
            |f| {
                edit(
                    f,
                    REVIEW,
                    "\nreviewer = \"codex-build-1\"",
                    "\nreviewer = \"codex-build-2\"",
                )
            },
            &["self_review"],
        ),
        (
            "reviewer not on the roster",
            |f| {
                edit(
                    f,
                    REVIEW,
                    "\nreviewer = \"codex-build-1\"",
                    "\nreviewer = \"nobody\"",
                )
            },
            &["review_roster"],
        ),
        (
            "review not accepted",
            |f| edit(f, REVIEW, "\"accepted\"", "\"pending\""),
            &["review_pending"],
        ),
        (
            "record unreadable",
            |f| edit(f, GENERATION, "schema = 1", "schema = 2"),
            &["generation", "independence", "tz_release", "unreadable"],
        ),
    ];
    for (name, seed, expected) in defects {
        let mut files = good.clone();
        seed(&mut files);
        repin(&mut files);
        let findings = check_pack(&files, &roster);
        assert_eq!(
            names(&findings),
            expected.iter().copied().collect(),
            "{name}: {findings:#?}"
        );
    }
}

#[test]
fn the_manifest_pins_every_file_and_nothing_else() {
    let (good, roster) = complete();
    let found = |change: fn(&mut Files)| {
        let mut files = good.clone();
        change(&mut files);
        names(&check_pack(&files, &roster))
    };
    assert_eq!(
        found(|f| edit(f, "generate_tables.py", "RELEASE", "RELEASED")),
        ["digest"].into()
    );
    assert_eq!(
        found(|f| set(f, "notes.txt", "extra".to_owned())),
        ["manifest"].into()
    );
    assert_eq!(
        found(|f| drop(f.remove("generate_tables.py"))),
        ["manifest"].into()
    );
    assert_eq!(
        found(|f| edit(f, MANIFEST, "[\"KA-SUB-04\"]", "[\"KA-CORE-01\"]")),
        ["manifest"].into()
    );
}

#[test]
fn clock_reads_twelve_hour_times_only() {
    for (cell, expected) in [
        ("2:30 p.m.", Some("14:30")),
        ("9:00 a.m", Some("09:00")),
        ("12:30 PM", Some("12:30")),
        ("12:05 AM", Some("00:05")),
        ("13:00 PM", None),
        ("0:30 AM", None),
        ("2:60 PM", None),
        ("2:30", None),
        ("2:30 PST", None),
        ("", None),
    ] {
        assert_eq!(clock(cell).as_deref(), expected, "{cell:?}");
    }
}

#[test]
fn bumping_is_read_from_the_quoted_words() {
    for (words, expected) in [
        ("bumpable.", Some("yes")),
        ("no bump.", Some("prohibited")),
        ("Bumping is not allowed", Some("prohibited")),
        ("Timely 11:30 a.m. N/A.", Some("none")),
        ("", None),
        ("see tariff", None),
    ] {
        assert_eq!(bumping(words), expected, "{words:?}");
    }
}

#[test]
fn a_cycle_reads_only_from_its_own_heading_and_rows() {
    let (files, _) = real();
    let span = &files[ORDER_FILE][340_880..342_176];
    let read = read_gpo_cycle(span, "Intraday 2")
        .unwrap()
        .map(Option::unwrap);
    assert_eq!(read, ["D 14:30", "D 17:00", "D 17:30", "D 18:00", "yes"]);
    assert!(read_gpo_cycle(span, "Intraday 1").is_err());
    assert!(
        read_gpo_cycle(&files[ORDER_FILE][340_880..343_442], "Intraday 2").is_err(),
        "two cycles in one span"
    );
    assert!(
        read_gpo_cycle(&span[..span.len() - 3], "Intraday 2").is_err(),
        "cut off inside a row"
    );
    assert!(read_gpo_cycle(b"", "Intraday 2").is_err());
}
