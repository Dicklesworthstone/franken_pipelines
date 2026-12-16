use fpline_claim::ScopeId;
use fpline_prover::{
    Error, PostedTrueUp, Screen, Tracker,
    meters::{Parity, ZoneShare},
};
use fpline_units::{Rational as Q, rational::cmp_rational};

fn q(x: i128) -> Q {
    Q::from_integer(x)
}
fn signed(v: [Q; 4]) -> Q {
    v[1..].iter().fold(v[0], |s, &v| s.checked_sub(v).unwrap())
}

#[test]
fn ka_meas_01_worked_case() {
    let measured = Parity::measure([10_000_000, 9_850_000, 120_000, 10_000].map(q)).unwrap();
    assert_eq!(measured.residual, q(20_000));
    let result = measured
        .reconcile([50_000, 24_625, 2400, 20_000].map(q))
        .unwrap();
    assert_eq!(result.balance_variance, q(3_512_150_625));
    assert_eq!(
        result.chi_square,
        Q::new(400_000_000, 3_512_150_625).unwrap()
    );
    for (adj, n) in result.adjustment.into_iter().zip([-14236, 3453, 33, 2278]) {
        let d = adj.checked_sub(q(n)).unwrap();
        assert!(d.numerator().unsigned_abs() <= d.denominator());
    }
    assert_eq!(signed(result.reconciled), Q::ZERO);
    assert_eq!(measured.actual, q(140_000));
    assert_eq!(measured.observed()[2], q(120_000));
}

#[test]
fn wls_posterior_cov_psd() {
    let mut seed = 162_u64;
    let mut draw = || {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
        (seed >> 32) as i128 % 100 + 1
    };
    for _ in 0..256 {
        let sigma = std::array::from_fn(|_| q(draw()));
        let values = [draw(), draw(), draw(), draw() - 50];
        let result = Parity::measure(values.map(q))
            .unwrap()
            .reconcile(sigma)
            .unwrap();
        let scaled = Parity::measure(values.map(|n| q(3 * n)))
            .unwrap()
            .reconcile(sigma)
            .unwrap();
        let z: [Q; 4] = std::array::from_fn(|_| q(draw() - 50));
        let mut form = q(0);
        for (i, row) in result.covariance.iter().enumerate() {
            assert_eq!(signed(*row), Q::ZERO);
            assert_eq!(
                result.adjustment[i].checked_mul(q(3)).unwrap(),
                scaled.adjustment[i]
            );
            for (j, &v) in row.iter().enumerate() {
                assert_eq!(v, result.covariance[j][i]);
                form = form
                    .checked_add(z[i].checked_mul(v).unwrap().checked_mul(z[j]).unwrap())
                    .unwrap();
            }
        }
        assert!(cmp_rational(form, Q::ZERO).is_ge());
        assert_eq!(signed(result.reconciled), Q::ZERO);
        assert_eq!(
            scaled.chi_square,
            result.chi_square.checked_mul(q(9)).unwrap()
        );
    }
}

#[test]
fn retained_sum_by_zone_and_tracker_sign_opening_credit() {
    let zones = [
        ZoneShare {
            id: "west".into(),
            share: Q::new(1, 2).unwrap(),
            rate: Q::new(1, 100).unwrap(),
        },
        ZoneShare {
            id: "east".into(),
            share: Q::new(1, 2).unwrap(),
            rate: Q::new(2, 100).unwrap(),
        },
    ];
    let t = Tracker {
        opening_credit: q(10),
        separately_settled: q(0),
        true_up_posted: Some(PostedTrueUp {
            reference: ScopeId::parse("tup_synthetic").unwrap(),
            dth: q(-10),
        }),
    };
    let month = Parity::measure([6000, 5900, 100, 0].map(q)).unwrap();
    let result = month.assess(true, &zones, Some(&t)).unwrap();
    assert_eq!(result.retained, q(90));
    assert_eq!(result.credit, Some(q(0)));
    assert_eq!(result.difference, q(-10));
    assert_eq!(month.assess(true, &zones, None).unwrap().credit, None);
    assert_eq!(
        month.assess(true, &zones[..1], None),
        Err(Error::MissingTerm)
    );
    let mut missing = t;
    missing.true_up_posted = None;
    assert_eq!(
        month.assess(true, &zones, Some(&missing)).unwrap().credit,
        None
    );
}

#[test]
fn retention_never_enters_physical_balance() {
    let zone = ZoneShare {
        id: "main".into(),
        share: q(1),
        rate: Q::new(1, 100).unwrap(),
    };
    for (inventory, expected) in [(10, 0), (0, 10), (14, -4)] {
        let m = Parity::measure([1000, 990, 0, inventory].map(q)).unwrap();
        let a = m.assess(true, std::slice::from_ref(&zone), None).unwrap();
        assert_eq!(a.retained, q(10));
        assert_eq!(m.residual, q(expected));
        assert_eq!(m.screen == Screen::MeasurementDominated, expected < 0);
        assert_eq!(m.reconcile([1, 2, 0, 1].map(q)), Err(Error::InvalidAmount));
    }
    assert_eq!(
        Parity::measure([0, -1, 1, 1].map(q)),
        Err(Error::InvalidAmount)
    );
}
