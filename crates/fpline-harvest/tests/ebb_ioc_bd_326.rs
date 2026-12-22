//! BD-326. These two mirrors are deliberately synthetic.
#![forbid(unsafe_code)]
#[path = "ebb_ioc/common.rs"]
mod common;
mod source_common;
use common::{
    GTN, NNG,
    Pilot::{North, West},
};
use fpline_claim::Projected;
use fpline_harvest::{
    AcquisitionAction, CeaseNotice, HarvestPlan, SourceRoute,
    ebb_ioc::{Access, Column::*, Delimiter, Error, FlatMap, Layout, Posting, RecordType, parse},
    governor::Governor,
    response::ReceivedResponse,
};
use source_common::{Fixture, at, digest, id};
use std::collections::BTreeSet;

#[test]
fn parse_ferc_hdap_tab_layout() {
    let scope = North.scope();
    let raw = parse(NNG, &scope, &North.layout()).unwrap();
    let rows = raw.rows();
    assert_eq!(
        rows.iter().map(|r| r.kind().name()).collect::<String>(),
        "HDPPPDAPDPF"
    );
    assert_eq!(
        rows.iter().map(|r| r.detail_row()).collect::<Vec<_>>(),
        [
            None,
            None,
            Some(2),
            Some(2),
            Some(2),
            None,
            Some(6),
            Some(6),
            None,
            Some(9),
            None
        ]
    );
    assert_eq!(rows[1].structured(Contract), Some("000007"));
    assert_eq!(rows[5].structured(Contract), Some("000007"));
    assert_eq!(rows[1].structured(Mdq), Some("000900"));
    assert_eq!(rows[4].structured(Mdq), Some("400"));
    assert_eq!(rows[4].structured(Unit), Some("T"));
    assert!(rows[1].unknown(Negotiated) && rows[1].unknown(Agent));
    assert!(!rows[2].unknown(Receipt) && rows[2].unknown(Delivery));
    assert!(rows[3].unknown(Receipt) && !rows[3].unknown(Delivery));
    assert!(rows[7].unknown(Receipt) && rows[7].unknown(Delivery));
    assert!(rows[8].unknown(Mdq));
    assert_eq!(rows[8].structured(Msq), Some("0000750"));
    assert_eq!(rows[9].structured(StorageUnit), Some("F"));
    for (i, r) in rows.iter().enumerate() {
        assert_eq!(r.index() as usize, i + 1);
        assert_eq!(&NNG[r.span()], NNG.split(|&b| b == b'\n').nth(i).unwrap());
        assert!(r.structured(Shipper).is_none());
    }
    let crlf = std::str::from_utf8(NNG).unwrap().replace('\n', "\r\n");
    let copy = parse(crlf.as_bytes(), &scope, &North.layout()).unwrap();
    assert_ne!(copy.source(), raw.source());
    for (a, b) in copy.rows().iter().zip(rows) {
        assert_eq!(&crlf.as_bytes()[a.span()], &NNG[b.span()]);
    }
}

#[test]
fn parse_gtn_tcplus_snapshot() {
    let raw = parse(GTN, &West.scope(), &West.layout()).unwrap();
    let rows = raw.rows();
    assert_eq!(rows.len(), 4);
    for (i, r) in rows.iter().take(2).enumerate() {
        assert_eq!(r.index() as usize, i + 2);
        assert_eq!(r.kind(), RecordType::Flat);
        assert_eq!(r.structured(Contract), Some("000427"));
        assert_eq!(r.structured(Effective), Some("2024-01-01"));
        assert_eq!(r.structured(Expiration), Some("2029-10-31"));
        assert_eq!(r.structured(Mdq), Some("0001250.50"));
        assert!(r.structured(Agent).is_none() && !r.unknown(Agent));
    }
    assert_eq!(rows[2].structured(Mdq), Some("0"));
    assert!(
        rows[2].unknown(Expiration) && rows[2].unknown(Affiliate) && rows[2].unknown(Negotiated)
    );
    assert!(rows[3].unknown(Mdq) && rows[3].unknown(Unit));
    assert_eq!(rows[3].structured(Msq), Some("00420"));
}

#[test]
fn pinned_flat_maps_and_exact_quoted_fields() {
    let raw = "CID|Quarter|Shipper|Schedule|Contract|Effective|Expiration|Transportation MDQ|Transportation Unit|Delivery|Receipt\r\nC000060|10/01/2026|\"Test|name\r\nsecond\"|TF|00-7|10/01/2026||009|F|East|North\r\n";
    for (delimiter, ch) in [
        (Delimiter::Pipe, '|'),
        (Delimiter::Tab, '\t'),
        (Delimiter::Comma, ','),
    ] {
        let layout = Layout::Flat(FlatMap::northern(delimiter).unwrap());
        let bytes = format!("\u{feff}{}", raw.replace('|', &ch.to_string()));
        let parsed = parse(bytes.as_bytes(), &North.scope(), &layout).unwrap();
        assert_eq!(parsed.rows().len(), 1);
        let row = &parsed.rows()[0];
        assert_eq!(row.structured(Contract), Some("00-7"));
        assert_eq!(row.structured(Mdq), Some("009"));
        assert!(row.unknown(Expiration) && !row.unknown(Shipper));
        assert!(bytes[row.span()].contains("\r\nsecond"));
    }
}

fn refused(f: &Fixture, code: u16) {
    assert_eq!(West.plan(f).err().map(Error::code), Some(code));
}
#[test]
fn terms_unknown_refuses_340() {
    for terms in ["unknown", "prohibited"] {
        let mut f = West.variant(terms, "posted", GTN);
        f.spec.states[0].route = SourceRoute::CustomerIndex {
            operator: id("Viking"),
            dataset: id("ioc"),
        };
        let posting = Posting::new(
            id("Viking"),
            West.scope(),
            West.layout(),
            BTreeSet::from([f.endpoint()]),
        )
        .unwrap();
        let mut spec = West.spec(&f);
        spec.coordinate = posting.coordinate().unwrap();
        let result = posting.plan(
            spec,
            &Access {
                catalog: &f.catalog,
                policy: &f.policy(),
                context: &f.context(),
            },
        );
        assert_eq!(result.err().map(Error::code), Some(340))
    }
    for terms in ["permitted", "silent"] {
        let f = West.variant(terms, "posted", GTN);
        let p = West.plan(&f).unwrap();
        assert_eq!(p.harvest().index(), Some(p.posting()));
        assert_eq!(p.harvest().slot_count(), 1)
    }
}
#[test]
fn ebb_oac_route_refuses_340_under_default() {
    for route in [
        "oac",
        "transactional",
        "archive",
        "scheduledquantities",
        "notices",
        "historical",
    ] {
        let url = format!("https://west.invalid/{route}/IndexOfCustomers");
        let err = Posting::new(
            id("GTN"),
            West.scope(),
            West.layout(),
            BTreeSet::from([url]),
        )
        .err()
        .unwrap();
        assert_eq!(err.code(), 340)
    }
    let mut f = West.fixture();
    f.spec.states[0].route = SourceRoute::EbbArchive {
        operator: id("GTN"),
        dataset: id("oac"),
    };
    refused(&f, 340);
    let f = West.fixture();
    let r = HarvestPlan::prepare(West.spec(&f), &f.catalog, &f.policy(), &f.context()).unwrap();
    assert!(matches!(r,Projected::Visible(Err(e)) if e.refusal_code()==Some(340)));
    for action in [
        AcquisitionAction::Probe,
        AcquisitionAction::Bootstrap,
        AcquisitionAction::LinkCheck,
    ] {
        let mut blocked = f.clone();
        blocked.request_spec.action = Some(action);
        refused(&blocked, 340)
    }
    for (url, code) in [
        ("https://data.ferc.gov/IndexOfCustomers", 342),
        ("https://api.data.ferc.gov/IndexOfCustomers", 342),
        ("https://api.data.ferc.gov:9443/IndexOfCustomers", 342),
        ("https://tcplus.com:9443/OTHER/IndexOfCustomers", 340),
        ("https://northernnaturalgas.com:9443/IndexOfCustomers", 340),
        ("https://tcplus.com/OTHER/IndexOfCustomers", 340),
        ("https://tcplus.com/GTN/IndexOfCustomers?dataset=34", 340),
        ("https://tcplus.com/GTN/IndexOfCustomers?api_key=true", 342),
    ] {
        let e = Posting::new(
            id("GTN"),
            West.scope(),
            West.layout(),
            BTreeSet::from([url.to_owned()]),
        )
        .err()
        .unwrap();
        assert_eq!(e.code(), code)
    }
}
#[test]
fn hidden_card_does_not_disclose_policy_state() {
    for terms in ["permitted", "unknown"] {
        let mut f = West.variant(terms, "posted", GTN);
        f.current_rights.clear();
        f.refresh_disclosure(2);
        refused(&f, 344);
        f.spec.states[0].cease = Some(CeaseNotice {
            since: at(0),
            record: digest("stop"),
        });
        refused(&f, 344);
    }
}
#[test]
fn login_wall_refuses_342() {
    let f = West.fixture();
    let posting = West.posting(&f);
    let url = f.endpoint();
    for (status, location, body, code) in [
        (401, "", "no", 342),
        (403, "", "forbidden", 342),
        (302, "/login", "", 342),
        (200, "", "<html><form>login</form>", 342),
        (200, "", "<html><script>load()</script>", 340),
        (302, "/oac/IndexOfCustomers", "", 340),
    ] {
        let headers = [("Location", location)];
        let response = ReceivedResponse {
            endpoint: &url,
            status,
            headers: &headers,
            body: body.as_bytes(),
            transfer_complete: true,
            retrieved_at: at(0),
        };
        assert_eq!(posting.inspect(&response).unwrap_err().code(), code)
    }
    let mut keyed = f.clone();
    keyed.request_spec.credential = Some(id("key-ref"));
    refused(&keyed, 342);
    assert!(North.plan(&North.fixture()).is_ok())
}

#[test]
fn schema_drift_quarantines_242() {
    let csv = std::str::from_utf8(GTN).unwrap();
    for text in [
        csv.replace("MDQ Unit", "Unknown unit"),
        csv.replace("Contract Number,", ""),
        csv.replace("Shipper ID", "Shipper Name"),
        csv.replace("0001250.50", "-1"),
        csv.replace("2029-10-31", "2029-02-29"),
        csv.replace("C000516", "C000060"),
        csv.replace("2026-10-01", "2026-10-02"),
        csv.replace("Test \"\"A\"\"", "Test \"A\""),
    ] {
        let (fp, r) = West
            .layout()
            .assess(text.as_bytes(), &West.scope(), at(0))
            .unwrap();
        assert!(fp.quarantined);
        assert_ne!(
            fp.structure_hash,
            West.layout().structure().structure_hash().unwrap()
        );
        assert_eq!(r.err().map(Error::code), Some(242))
    }
    let text = std::str::from_utf8(NNG).unwrap();
    for changed in [
        text.replacen("\nD\t", "\nX\t", 1),
        text.replacen("\nD\t", "\nP\t", 1),
        text.replace("\nA\t", "\nH\t"),
        text.replace("\nP\tS9", "\nP\tXY"),
        text.replace("\nF\t1", "\nF\t1\textra"),
    ] {
        assert_eq!(
            parse(changed.as_bytes(), &North.scope(), &North.layout())
                .err()
                .map(Error::code),
            Some(242)
        );
    }
    for raw in [&b""[..], &b"\xff"[..], &b"H\t\n\n"[..]] {
        assert_eq!(
            parse(raw, &North.scope(), &North.layout()).err(),
            Some(Error::Drift)
        )
    }
    assert!(
        !West
            .layout()
            .assess(GTN, &West.scope(), at(0))
            .unwrap()
            .0
            .quarantined
    )
}
#[test]
fn robots_permission_cease_and_governor_are_independent() {
    refused(&West.variant("permitted", "blocked", GTN), 341);
    let mut denied = West.fixture();
    denied.spec.permissions.retain(|p| p.endpoints.is_empty());
    refused(&denied, 344);
    let mut ceased = West.fixture();
    ceased.spec.states[0].cease = Some(CeaseNotice {
        since: at(0),
        record: digest("notice"),
    });
    refused(&ceased, 347);
    let f = West.fixture();
    let plan = West.plan(&f).unwrap();
    let mut gov = Governor::new(West.config(), at(0));
    let before = gov.checkpoint().unwrap();
    for bad in [None, Some(North.day())] {
        let result = plan
            .harvest()
            .dispatch(
                &f.request(),
                0,
                0,
                bad,
                &mut gov,
                &f.catalog,
                &f.policy(),
                &f.context(),
            )
            .unwrap();
        assert!(matches!(result,Projected::Visible(Err(e)) if e.refusal_code()==Some(344)));
        assert_eq!(before, gov.checkpoint().unwrap())
    }
    let value = plan
        .harvest()
        .dispatch(
            &f.request(),
            0,
            0,
            Some(West.day()),
            &mut gov,
            &f.catalog,
            &f.policy(),
            &f.context(),
        )
        .unwrap();
    assert!(matches!(value, Projected::Visible(Ok(_))));
    assert_ne!(before, gov.checkpoint().unwrap());
}
