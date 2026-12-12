//! Cut, pin and disclosure failures traverse the real daemon boundary.
use super::*;
use panel::Fault;

#[test]
fn independent_pins_and_original_source_cut_cannot_be_replaced() {
    let review = Workpaper::Nopr;
    for changed in ["workpaper_pin", "oracle_pin", "source_sequence", "source_time"] {
        let Setup { rig, anchor, materials, cut, workpaper_pin, oracle_pin, .. } =
            Setup::new(review, panel::bytes(review, Fault::None));
        let replacement_cut = match changed {
            "source_sequence" => QueryCut::new(cut.anchor().clone(), cut.sequence() - 1, cut.at()).unwrap(),
            "source_time" => QueryCut::new(cut.anchor().clone(), cut.sequence(), at(59)).unwrap(),
            _ => cut,
        };
        let input = WorkpaperKnownAnswer::from_captured(rig.scope.clone(), review, replacement_cut,
            if changed == "workpaper_pin" { hash(b"different externally reviewed workpaper pin") } else { workpaper_pin },
            if changed == "oracle_pin" { hash(b"different externally reviewed oracle pin") } else { oracle_pin },
            &materials[0], &materials[1], &materials[2], &materials[3], &materials[4]).unwrap();
        let mut rig = rig.deploy(review, Some(&input));
        let reply = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&reply, 270); hidden(&reply);
    }
}

#[test]
fn caller_operands_and_unknown_selectors_are_refused_without_writing_evidence() {
    let review = Workpaper::Final;
    let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, Fault::None));
    let mut rig = rig.deploy(review, Some(&input));
    let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
    for field in ["rows", "expected_pp", "base_weights", "ppi_base", "ppi_end", "retained_cids",
        "workpaper_pin", "oracle_pin", "cut", "tolerance", "source_sha256", "known_answer_qualified"] {
        let mut args = invocation(review, &anchor);
        args.insert(field.into(), JsonValue::string("caller supplied replacement"));
        let reply = rig.call("ratebase.known_answer", args); refused(&reply, 201); hidden(&reply);
    }
    for value in [JsonValue::Null, JsonValue::Bool(true), JsonValue::string("final-v2")] {
        let mut args = invocation(review, &anchor); args.insert("oracle".into(), value);
        let reply = rig.call("ratebase.known_answer", args); refused(&reply, 201); hidden(&reply);
    }
    let mut alias_collision = invocation(review, &anchor);
    alias_collision.insert("id".into(), JsonValue::string("KA-RB-01"));
    let reply = rig.call("ratebase.known_answer", alias_collision); refused(&reply, 201); hidden(&reply);
    let mut bad_flag = invocation(review, &anchor);
    bad_flag.insert("allow_older_cut".into(), JsonValue::string("true"));
    let reply = rig.call("ratebase.known_answer", bad_flag); refused(&reply, 201); hidden(&reply);
    let other_review = rig.call("ratebase.known_answer", invocation(Workpaper::Nopr, &anchor));
    refused(&other_review, 270); hidden(&other_review);
    assert_eq!(rig.node.ledger().all_heads(), heads); assert_eq!(rig.node.cas().published_roots(), &roots);
}

#[test]
fn retained_captures_do_not_install_themselves_as_a_known_answer() {
    let review = Workpaper::Nopr;
    let Setup { rig, anchor, .. } = Setup::new(review, panel::bytes(review, Fault::None));
    let mut rig = rig.deploy(review, None);
    for review in [Workpaper::Nopr, Workpaper::Final] {
        let reply = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&reply, 270); hidden(&reply);
    }
}

#[test]
fn unknown_or_later_publication_cannot_be_repaired_by_a_later_serving_cut() {
    for fault in [Fault::UnknownPublication, Fault::PublicationAfterCut] {
        let review = Workpaper::Final;
        // Source-only owner binding permits recording the uncertain declaration;
        // the protected calculation must refuse it at the fixed original t60.
        let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, fault));
        let mut rig = rig.deploy(review, Some(&input));
        let original = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&original, 270); hidden(&original);
        rig.time(80);
        let mut rig = rig.deploy(review, Some(&input));
        let later = rig.latest_anchor();
        assert_ne!(later, anchor);
        let reply = rig.call("ratebase.known_answer", invocation(review, &later));
        refused(&reply, 270); hidden(&reply);
        assert_eq!(original.envelope.data(), reply.envelope.data());
    }
}

#[test]
fn each_current_capture_grant_guards_diagnostics_before_hidden_cas_bytes() {
    // Every source must pass FreeText in addition to TypedValue because a
    // response exposes cell labels, formulas, source locators and exact rows.
    let revoked = (0..5).map(|index| (index, DisclosureForm::FreeText))
        .chain([(2, DisclosureForm::TypedValue)]);
    for (index, form) in revoked {
        let review = Workpaper::Final;
        let bytes = panel::bytes(review, Fault::None);
        let revoked_source = sha(&bytes[index]);
        let Setup { rig, input, anchor, materials, .. } = Setup::new(review, bytes);
        let mut rig = rig.deploy(review, Some(&input));
        let initial = rig.call("ratebase.known_answer", invocation(review, &anchor)); ok(&initial);
        let previous_credential = rig.credential.clone();
        let mut removed = 0;
        for grant in &mut rig.fixture.current_rights {
            if grant.source.source.as_bytes() == revoked_source.as_bytes() {
                removed += usize::from(grant.forms.remove(&form));
            }
        }
        assert!(removed > 0);
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut rig = rig.deploy(review, Some(&input));
        assert!(rig.node.sessions().authenticate(&previous_credential, 501, "fplined").is_err());
        let heads = rig.node.ledger().all_heads(); let roots = rig.node.cas().published_roots().clone();
        let before = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&before, 270); hidden(&before);
        let question = rig.call("question.run", cases::question(&anchor, None));
        refused(&question, 270);
        cases::same_answer(&question, &before, &anchor);
        assert!(!question.envelope.next_actions().is_empty());

        // Damage a different capture only after the unchanged old comparison
        // is denied. Its content or integrity must not become an observable
        // distinction once any required current grant has been removed.
        let root = materials[(index + 1) % 5].receipt().raw.as_ref().unwrap().cas_root;
        let (manifest, _) = rig.node.cas().get_verified(root).unwrap();
        let path = rig.node.cas().chunk_path(manifest.chunks[0].digest);
        let original = std::fs::read(&path).unwrap();
        let mut damaged = original.clone(); damaged[0] ^= 1;
        std::fs::write(&path, damaged).unwrap();
        assert!(rig.node.cas().get_verified(root).is_err());
        let after = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&after, 270); hidden(&after);
        assert_eq!(before.envelope.data(), after.envelope.data());
        assert_eq!(before.envelope.refusal().unwrap().code(), after.envelope.refusal().unwrap().code());
        std::fs::write(&path, original).unwrap();

        let mut rig = rig.deploy(review, Some(&input));
        let restarted = rig.call("ratebase.known_answer", invocation(review, &anchor));
        refused(&restarted, 270); hidden(&restarted);
        cases::same_answer(&rig.call("question.run", cases::question(&anchor, None)), &restarted, &anchor);
        assert_eq!(before.envelope.data(), restarted.envelope.data());
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}

#[test]
fn unrelated_reader_source_revocation_or_expiry_preserves_the_selected_workpaper() {
    for unavailable in ["revoked", "expired"] {
        let review = Workpaper::Final;
        let Setup { rig, input, anchor, .. } = Setup::new(review, panel::bytes(review, Fault::None));
        let mut rig = rig.deploy(review, Some(&input));
        let baseline = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&baseline);

        // A reader can have permission declarations for sources used by other
        // computations. This extra declaration is never a workpaper capture,
        // an operand or a substitute for the five genuinely retained sources.
        let mut unrelated = rig.fixture.current_rights.iter().find(|grant|
            grant.forms.contains(&DisclosureForm::TypedValue)
                && grant.forms.contains(&DisclosureForm::FreeText)
                && rig.fixture.usage.sources.contains_key(&grant.source))
            .unwrap().clone();
        let usage = rig.fixture.usage.sources[&unrelated.source].clone();
        unrelated.id = id("unrelated-workpaper-reader-grant");
        unrelated.source.source = Digest::from_bytes(*sha(
            b"Synthetic unrelated reader source; never consumed by this workpaper").as_bytes());
        unrelated.validity = TimeInterval::new(at(0), at(80)).unwrap();
        let other_source = unrelated.source;
        assert!(!rig.fixture.usage.sources.contains_key(&other_source));
        rig.fixture.current_rights.push(unrelated);
        rig.fixture.usage.sources.insert(other_source, usage);
        rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        let mut rig = rig.deploy(review, Some(&input));
        let granted = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&granted);
        assert_eq!(granted.envelope.data(), baseline.envelope.data());

        if unavailable == "revoked" {
            let unrelated = rig.fixture.current_rights.iter_mut()
                .find(|grant| grant.source == other_source).unwrap();
            assert!(unrelated.forms.remove(&DisclosureForm::TypedValue));
            rig.fixture.refresh_disclosure(rig.fixture.disclosure.epoch() + 1);
        } else {
            // Keep the old requested anchor and all five selected grants fixed.
            // Only this unrelated grant expires at the service's current time.
            rig.time(80);
        }
        let mut rig = rig.deploy(review, Some(&input));
        let heads = rig.node.ledger().all_heads();
        let roots = rig.node.cas().published_roots().clone();
        let replay = rig.call("ratebase.known_answer", invocation(review, &anchor));
        ok(&replay);
        assert_eq!(replay.envelope.data(), baseline.envelope.data(), "{unavailable}");
        assert_eq!(replay.envelope.anchor(), Some(anchor.as_str()));
        assert_eq!(rig.node.ledger().all_heads(), heads);
        assert_eq!(rig.node.cas().published_roots(), &roots);
    }
}
