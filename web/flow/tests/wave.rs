//! The wave of a shut valve against answers known without the solver: closed forms, symmetry and the state it settles to.

use fpline_web_flow::pipe::friction;
use fpline_web_flow::shut;
use fpline_web_flow::wave::{Liquid, Piece, Place, Take, Wave, follow};

const CRUDE: Liquid = Liquid { rho: 850.0, mu: 8e-3, sound: 1_350.0 };
const ROUGH: f64 = 1.8e-5;
const SPEED: f64 = 1.5;
const BORE: f64 = 0.5;

fn piece(a: usize, b: usize, length: f64, marks: usize) -> Piece {
    Piece { a, b, length, bore: BORE, pipes: 1.0, speed: SPEED, marks }
}
/// A whole number of cells, so that the speed of sound needs no adjusting.
fn cells(n: f64, step: f64) -> f64 {
    n * step * CRUDE.in_steel()
}
fn close(a: f64, b: f64, within: f64) {
    assert!((a - b).abs() <= within * b.abs().max(1e-300), "{a} is not within {within} of {b}");
}
fn joukowsky() -> f64 {
    CRUDE.rho * CRUDE.in_steel() * SPEED
}
/// Thin enough that friction takes nothing: the marks of one picture are the wave itself.
fn slick(speed: f64) -> (Liquid, f64) {
    (Liquid { mu: 1e-9, ..CRUDE }, speed)
}
fn picture(w: &Wave, frame: usize) -> &[f64] {
    let each = w.film.len() / w.frames;
    &w.film[frame * each..(frame + 1) * each]
}

/// Water in a steel main with a wall of an eightieth of its bore runs at about 1,100 m/s, and oil at about 1,050.
#[test]
fn sound_goes_slower_in_a_pipe_that_gives() {
    let free = CRUDE.sound;
    let held = CRUDE.in_steel();
    // Korteweg's formula, worked straight from the bulk modulus.
    let bulk = CRUDE.rho * free * free;
    close(held, (bulk / CRUDE.rho / (1.0 + bulk * (0.975 / 0.0125) / 207e9)).sqrt(), 1e-12);
    assert!((1_000.0..1_100.0).contains(&held), "{held}");
}

/// At a crawl friction is nothing. The jump is ρ·c·v before the valve and the same drop after it, it goes at c, and it stands
/// behind the front.
#[test]
fn the_jump_is_joukowskys_and_runs_at_the_speed_of_sound() {
    let (liquid, speed) = slick(1e-4);
    let step = 0.1;
    let long = cells(1_000.0, step);
    let p = |a, b| Piece { speed, ..piece(a, b, long, 10) };
    let take = Take { shut: 0.0, step, length: 55.0, frame: 55.0 };
    let w = follow(&liquid, 1e-9, &[p(0, 1), p(2, 3)], &[Place::Before, Place::On, Place::After, Place::On], &take).unwrap();
    let whole = CRUDE.rho * CRUDE.in_steel() * speed;
    close(w.jump, whole, 1e-4);
    // 550 of 1,000 cells on, so the first six marks have it and the rest have nothing.
    for (i, got) in picture(&w, 1).iter().enumerate() {
        let (side, mark) = (if i < 11 { 1.0 } else { -1.0 }, i % 11);
        let wants = if mark <= 5 { side * whole } else { 0.0 };
        assert!((got - wants).abs() < 1e-3 * whole, "mark {i}: {got} for {wants}");
    }
    assert!(w.half.is_none());
}

/// A front loses height only to the liquid it has slowed: du/dt = −f·(2v·u − u²)/(4D). From u = v that is u = 2v/(1 + e^κt),
/// κ = f·v/2D, so half is gone when e^κt = 3.
#[test]
fn friction_takes_half_the_front_in_the_distance_worked_out_by_hand() {
    let f = friction(CRUDE.rho * SPEED * BORE / CRUDE.mu, ROUGH / BORE).0;
    let by_hand = 3.0_f64.ln() * 2.0 * BORE / (f * SPEED) * CRUDE.in_steel();
    let at = |step: f64, shut: f64| {
        let long = cells(100.0 / step, step);
        let take = Take { shut, step, length: 95.0, frame: 95.0 };
        follow(&CRUDE, ROUGH, &[piece(0, 1, long, 1), piece(2, 3, long, 1)], &[Place::Before, Place::On, Place::After, Place::On], &take).unwrap()
    };
    let w = at(0.1, 0.0);
    close(w.jump, joukowsky(), 2e-3);
    close(w.half.unwrap(), by_hand, 5e-3);
    // Half the step brings it nearer, and a valve that takes ten seconds changes it little.
    let finer = at(0.05, 0.0).half.unwrap();
    assert!((finer - by_hand).abs() < (w.half.unwrap() - by_hand).abs() + cells(1.0, 0.05), "{finer}");
    close(at(0.1, 10.0).half.unwrap(), by_hand, 0.15);
}

/// Once all is still, the line before the valve stands at the pressure of its tank: higher than it ran by exactly what friction
/// took along it. After the valve it is lower by the same.
#[test]
fn it_settles_at_the_pressure_friction_used_to_take() {
    let step = 0.1;
    let long = cells(80.0, step);
    let take = Take { shut: 5.0, step, length: 40_000.0, frame: 40_000.0 };
    let w = follow(&CRUDE, ROUGH, &[piece(1, 0, long, 1), piece(2, 3, long, 1)], &[Place::Before, Place::Tank, Place::After, Place::Tank], &take).unwrap();
    let f = friction(CRUDE.rho * SPEED * BORE / CRUDE.mu, ROUGH / BORE).0;
    let took = f * long / BORE * CRUDE.rho * SPEED * SPEED / 2.0;
    let end = picture(&w, 1);
    // The first piece is drawn towards the valve, so its valve end is its last mark.
    for (got, wants) in end.iter().zip([0.0, took, -took, 0.0]) {
        assert!((got - wants).abs() < 0.02 * took, "{end:?} for {took}");
    }
}

/// Where a line meets two more of its own size, each takes the share 2·Y/ΣY of what arrives: two thirds.
#[test]
fn a_tee_passes_on_two_thirds() {
    let (liquid, speed) = slick(1e-4);
    let step = 0.1;
    let p = |a, b| Piece { speed, ..piece(a, b, cells(100.0, step), 2) };
    let take = Take { shut: 0.0, step, length: 16.0, frame: 16.0 };
    let places = [Place::Before, Place::Joint, Place::On, Place::On, Place::After, Place::On];
    let w = follow(&liquid, 1e-9, &[p(0, 1), p(1, 2), p(3, 1), p(4, 5)], &places, &take).unwrap();
    let last = picture(&w, 1);
    for (i, share) in [(0, 1.0), (1, 2.0 / 3.0), (2, 2.0 / 3.0), (3, 2.0 / 3.0), (4, 2.0 / 3.0), (5, 0.0), (6, 0.0), (7, 2.0 / 3.0), (8, 2.0 / 3.0)] {
        assert!((last[i] / w.jump - share).abs() < 1e-3, "mark {i}: {} for {share}", last[i] / w.jump);
    }
}

/// On a ring the jump and the drop come round to meet, and cancel where they do.
#[test]
fn a_rise_and_a_fall_meet_and_cancel() {
    let step = 0.1;
    let long = cells(200.0, step);
    let take = Take { shut: 3.0, step, length: 120.0, frame: 1.0 };
    let w = follow(&CRUDE, ROUGH, &[piece(0, 1, long, 4), piece(1, 2, long, 4)], &[Place::Before, Place::Joint, Place::After], &take).unwrap();
    for k in 0..w.frames {
        let f = picture(&w, k);
        assert!(f[4].abs() < 1e-9 * w.jump, "{f:?}");
        assert!((0..5).all(|i| (f[i] + f[9 - i]).abs() < 1e-9 * w.jump), "{f:?}");
    }
    assert!(picture(&w, 30)[0] > 0.9 * w.jump);
}

/// Pieces too short for the grid are places where their neighbours meet, and a line cut into odd lengths carries the same wave.
#[test]
fn cutting_the_line_into_pieces_changes_nothing_much() {
    let step = 0.1;
    let take = Take { shut: 10.0, step, length: 60.0, frame: 60.0 };
    let whole = follow(&CRUDE, ROUGH, &[piece(0, 1, 100e3, 100), piece(2, 3, 100e3, 1)], &[Place::Before, Place::On, Place::After, Place::On], &take).unwrap();
    let cut = [piece(0, 4, 20e3, 20), piece(5, 4, 30.0, 1), piece(5, 6, 29_970.0, 1), piece(6, 1, 50e3, 1), piece(2, 3, 100e3, 1)];
    let places = [Place::Before, Place::On, Place::After, Place::On, Place::Joint, Place::Joint, Place::Joint];
    let parts = follow(&CRUDE, ROUGH, &cut, &places, &take).unwrap();
    close(parts.jump, whole.jump, 1e-6);
    let (a, b) = (picture(&whole, 1), picture(&parts, 1));
    for i in 0..=20 {
        assert!((a[i] - b[i]).abs() < 0.01 * whole.jump, "mark {i}: {} and {}", a[i], b[i]);
    }
}

#[test]
fn what_cannot_be_followed_is_refused() {
    let take = Take { shut: 1.0, step: 0.1, length: 10.0, frame: 1.0 };
    let line = [piece(0, 1, 5e3, 1), piece(2, 3, 5e3, 1)];
    let ends = [Place::Before, Place::On, Place::After, Place::On];
    let why = |pieces: &[Piece], places: &[Place], take: &Take| follow(&CRUDE, ROUGH, pieces, places, take).unwrap_err();
    assert!(why(&line, &[Place::Before, Place::On, Place::Joint, Place::On], &take).contains("a side it goes to"));
    assert!(why(&line, &ends[..3], &take).contains("a piece of the line"));
    assert!(why(&[Piece { bore: 0.0, ..line[0] }, line[1]], &ends, &take).contains("a piece of the line"));
    assert!(why(&line, &ends, &Take { step: f64::NAN, ..take }).contains("the times"));
    assert!(why(&line, &ends, &Take { step: 1e-6, ..take }).contains("more than can be followed"));
    assert!(why(&[piece(0, 2, 5e3, 1)], &ends, &take).contains("straight back"));
    // A valve at a tank has no line on that side.
    assert!(why(&[piece(0, 1, 0.01, 1), line[1]], &[Place::Before, Place::Tank, Place::After, Place::On], &take).contains("stops at the valve"));
    // As the page sends it: eight numbers, seven columns of the pieces, and what stands at each place.
    let mut sent = vec![CRUDE.rho, CRUDE.mu, CRUDE.sound, ROUGH, 1.0, 0.1, 10.0, 1.0];
    sent.extend([0.0, 2.0, 1.0, 3.0, 5e3, 5e3, BORE, BORE, 1.0, 1.0, SPEED, SPEED, 1.0, 1.0, 3.0, 1.0, 4.0, 1.0]);
    let (read, straight) = (shut(4, 2, &sent).unwrap(), follow(&CRUDE, ROUGH, &line, &ends, &take).unwrap());
    assert_eq!((read.frames, read.film), (11, straight.film));
    assert!(shut(4, 3, &sent).unwrap_err().contains("don't describe"));
    *sent.last_mut().unwrap() = 5.0;
    assert!(shut(4, 2, &sent).unwrap_err().contains("no kind of place"));
}
