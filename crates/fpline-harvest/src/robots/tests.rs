use super::*;

fn rules(text: &str) -> RobotsRules { RobotsRules::parse(text.as_bytes(), "Fpline").unwrap() }
fn path(url: &str) -> String { crate::url::Url::parse(url).unwrap().path_query }

#[test]
fn exact_product_groups_replace_wildcard_fallback_case_insensitively() {
    let text = "User-agent: *\nDisallow: /fallback\nUser-agent: fPLINE\nDisallow: /private\n";
    let selected = rules(text);
    assert!(selected.allows("/fallback"));
    assert!(!selected.allows("/private/file"));
    let other = RobotsRules::parse(text.as_bytes(), "OtherBot").unwrap();
    assert!(!other.allows("/fallback/file"));
    assert!(other.allows("/private/file"));
}

#[test]
fn multiple_exact_groups_merge_and_unrelated_bots_do_not_apply() {
    let selected = rules("User-agent: BadBot\nDisallow: /\n\
        User-agent: Fpline\nDisallow: /first\n\
        User-agent: OtherBot\nDisallow: /unrelated\n\
        User-agent: FPLINE\nDisallow: /second\n");
    assert!(!selected.allows("/first"));
    assert!(!selected.allows("/second"));
    assert!(selected.allows("/unrelated"));
    assert!(selected.allows("/public"));
}

#[test]
fn wildcard_and_anchor_octets_count_toward_rule_precedence() {
    // Published primary-source example: Google's robots specification,
    // "Order of precedence for rules": /page.htm must use the longer /*.htm.
    let selected = rules("User-agent: *\nAllow: /page\nDisallow: /*.htm\n");
    assert!(!selected.allows("/page.htm"));
    assert!(selected.allows("/page.txt"));
    let anchored = rules("User-agent: *\nAllow: /exact\nDisallow: /exact$\n");
    assert!(!anchored.allows("/exact"));
    assert!(anchored.allows("/exact/more"));
}

#[test]
fn equivalent_normalized_paths_prefer_allow_and_otherwise_longest_rule_wins() {
    let selected = rules("User-agent: *\nDisallow: /private\nAllow: /pri%76ate\nDisallow: /private/deeper\n");
    assert!(selected.allows("/private"));
    assert!(!selected.allows("/private/deeper/file"));
    assert!(selected.allows("/Private/deeper/file"));
}

#[test]
fn wildcard_matching_respects_the_full_query_and_end_anchor() {
    let selected = rules("User-agent: *\nDisallow: /data/*/private$\nDisallow: /*?token=*\n");
    assert!(!selected.allows("/data/a/b/private"));
    assert!(selected.allows("/data/a/b/private/public"));
    assert!(!selected.allows("/public?token=value"));
    assert!(selected.allows("/public?other=value"));
}

#[test]
fn percent_encoded_literal_specials_match_canonical_url_paths() {
    // RFC9309 §2.2.3 Figure6 spells literal '*' and '$' as %2A and %24.
    // This endpoint profile refuses their raw forms rather than interpreting
    // a URI literal as a rule wildcard or anchor.
    let selected = rules("User-agent: *\nDisallow: /file-%2A.html\nDisallow: /file-%24\n");
    assert!(!selected.allows(&path("https://example.test/file-%2a.html")));
    assert!(!selected.allows(&path("https://example.test/file-%24")));
    assert!(selected.allows(&path("https://example.test/file-other.html")));
    assert!(crate::url::Url::parse("https://example.test/file-*.html").is_err());
    assert!(crate::url::Url::parse("https://example.test/file-$").is_err());
}

#[test]
fn percent_encoded_unreserved_octets_cannot_escape_a_disallow() {
    let selected = rules("User-agent: *\nDisallow: /private\n");
    assert!(!selected.allows(&path("https://example.test/%70rivate/document")));
    let encoded_rule = rules("User-agent: *\nDisallow: /pri%76ate\n");
    assert!(!encoded_rule.allows("/private/document"));
}

#[test]
fn unicode_whitespace_cannot_shorten_an_allow_path_into_a_broader_permission() {
    for suffix in ['\u{00a0}', '\u{2003}', '\u{202f}', '\u{000b}', '\u{000c}'] {
        let text = format!("User-agent: *\nDisallow: /private\nAllow: /private{suffix}\n");
        assert!(RobotsRules::parse(text.as_bytes(), "Fpline").is_err(), "suffix {suffix:?}");
    }
}

#[test]
fn robots_endpoint_is_implicitly_allowed_but_registry_denials_remain_additional() {
    let selected = rules("User-agent: *\nDisallow: /\n");
    assert!(selected.allows("/robots.txt"));
    assert!(!selected.allows("/other"));
    assert!(disallowed(&["/robots.txt".into()], "/robots.txt"));
    let selected = rules("User-agent: *\nAllow: /public\n");
    assert!(selected.allows("/public"));
    assert!(disallowed(&["/public".into()], "/public"));
}

#[test]
fn wildcard_work_budget_exhaustion_cannot_return_positive_permission() {
    let mut exhausted = 0;
    assert_eq!(match_bounded("/", "/public", &mut exhausted), None);
    // One valid bounded rule can require more than the shared work budget.
    // Even an already matching allow rule must not turn exhaustion into allow.
    let costly = format!("/*{}b", "a".repeat(511));
    let target = format!("/{}", "a".repeat(3_800));
    let selected = rules(&format!("User-agent: *\nAllow: /\nDisallow: {costly}\n"));
    assert!(!selected.allows(&target));
    assert!(disallowed(&[costly], &target));
}

#[test]
fn malformed_or_unsupported_rules_refuse_the_whole_document() {
    for text in [
        "Disallow: /private\n",
        "User-agent: Fpline1\nDisallow: /\n",
        "User-agent: *\nDisallow: /bad%2Fpath\n",
        "User-agent: *\nDisallow: /bad%GG\n",
        "User-agent: *\nDisallow: /a$b\n",
        "User-agent: *\nUnknown-Directive: value\n",
        "User-agent: *\nDisallow: /café\n",
        "User-agent: *\nDisallow: /raw<path\n",
        "User-agent: *\nDisallow: /raw{path\n",
        "User-agent: *\nDisallow: /raw[path\n",
    ] {
        assert!(RobotsRules::parse(text.as_bytes(), "Fpline").is_err(), "{text:?}");
    }
    assert!(RobotsRules::parse(&[0xff], "Fpline").is_err());
    assert!(RobotsRules::parse(b"User-agent: *\n", "Fpline/one").is_err());
}

#[test]
fn document_and_rule_bounds_refuse_without_truncating_restrictions() {
    assert!(RobotsRules::parse(&vec![b' '; MAX_ROBOTS_BYTES + 1], "Fpline").is_err());
    let too_many = "User-agent: OtherBot\n".repeat(MAX_ROBOTS_RULES + 1);
    assert!(RobotsRules::parse(too_many.as_bytes(), "Fpline").is_err());
    assert!(normalize_rule(&format!("/{}", "a".repeat(1_024))).is_err());
}

