//! Gear teeth cut the way a hob cuts them.
//!
//! The flank is fs-machine's involute. The root fillet is the envelope of the hob's rounded tip as the blank rolls
//! against it, so the whole outline is what the tool would leave. Pairs are placed at fs-machine's working centre
//! distance and phased tooth to gap, and the tests below turn whole trains through a tooth and look for overlap.

use fs_machine::MachineFrameSpec;
use fs_machine::gears::{InvoluteGearSpec, InvolutePairSpec, analyze_involute_pair, involute_fn};
#[cfg(test)]
use std::f64::consts::TAU;
use std::f64::consts::{FRAC_PI_2, PI};

use crate::Refused;

/// ISO 53 profile A: addendum 1, dedendum 1.25, tip radius 0.38 modules.
const ADDENDUM: f64 = 1.0;
const DEDENDUM: f64 = 1.25;
const TIP_RADIUS: f64 = 0.38;

fn spec(teeth: f64, module: f64, pressure: f64, shift: f64) -> Result<InvoluteGearSpec, Refused> {
    if !(5.0..=2000.0).contains(&teeth) || teeth.fract() != 0.0 {
        return Err(format!("a gear needs a whole number of teeth, not {teeth}"));
    }
    let gear = InvoluteGearSpec {
        id: format!("z{teeth}"),
        frame: MachineFrameSpec::default(),
        teeth: teeth as usize,
        module_m: module,
        pressure_angle_rad: pressure,
        profile_shift: shift,
        addendum_coeff: ADDENDUM,
        dedendum_coeff: DEDENDUM,
        face_width_m: module * 10.0,
        is_internal: false,
    };
    gear.validate().map_err(|e| format!("{e:?}"))?;
    Ok(gear)
}

fn turn([x, y]: [f64; 2], a: f64) -> [f64; 2] {
    let (s, c) = a.sin_cos();
    [x * c - y * s, x * s + y * c]
}

/// One tooth's outline, counter-clockwise from the middle of the gap before it to the middle of the gap after it, with
/// the tooth centred on the +x axis: x0, y0, x1, y1, ...
///
/// `a` is teeth, module, pressure angle, profile shift, and the thinning of the tooth at the pitch circle (backlash).
pub fn tooth(a: &[f64]) -> Result<Vec<f64>, Refused> {
    let [teeth, module, pressure, shift, thinning] = *a else {
        return Err("a tooth takes teeth, module, pressure angle, shift and thinning".into());
    };
    let gear = spec(teeth, module, pressure, shift)?;
    let (r, rb, tip) = (
        gear.pitch_radius_m(),
        gear.base_radius_m(),
        gear.tip_radius_m(),
    );
    let thin = 0.5 * thinning / r;
    // Half the angle the tooth covers at the base circle.
    let half =
        FRAC_PI_2 / teeth + 2.0 * shift * pressure.tan() / teeth + involute_fn(pressure) - thin;

    // The fillet. The hob's tooth is centred on the gap; its corner's centre sits `lateral` from that line and `depth`
    // below the pitch circle. The normal at contact always passes through the pitch point.
    let corner = TIP_RADIUS * module;
    let depth = DEDENDUM * module - corner - shift * module;
    let lateral =
        PI * module / 4.0 - (DEDENDUM * module - corner) * pressure.tan() - corner / pressure.cos();
    let gap = PI / teeth;
    let mut flank: Vec<[f64; 2]> = Vec::new();
    let steps = 7;
    for i in 0..=steps {
        let g = FRAC_PI_2 + (pressure - FRAC_PI_2) * f64::from(i) / f64::from(steps);
        let reach = depth / g.tan();
        let at = [reach + corner * g.cos(), r - depth - corner * g.sin()];
        let rolled = turn(at, (reach - lateral) / r);
        // From "gap centred on +y, this is its right-hand side" to "tooth centred on +x, this is its upper side".
        let p = turn(rolled, gap - FRAC_PI_2);
        flank.push([p[0], p[1] + 0.0]);
    }
    let start = flank[steps as usize][0]
        .hypot(flank[steps as usize][1])
        .max(rb);
    let (t0, t1) = (
        ((start / rb).powi(2) - 1.0).max(0.0).sqrt(),
        ((tip / rb).powi(2) - 1.0).sqrt(),
    );
    let mut upper: Vec<[f64; 2]> = flank.iter().map(|&p| turn(p, -thin)).collect();
    let steps = 9;
    for i in 1..=steps {
        let t = t0 + (t1 - t0) * f64::from(i) / f64::from(steps);
        let ([x, y], _) = gear.involute_flank_point(t).map_err(|e| format!("{e:?}"))?;
        // The involute leaves the base circle on the +x axis and curls upwards; the tooth's upper side is its mirror.
        upper.push(turn([x, -y], half));
    }
    let mut out = Vec::with_capacity(upper.len() * 4 + 2);
    for p in &upper {
        out.extend([p[0], -p[1]]);
    }
    out.extend([tip, 0.0]);
    for p in upper.iter().rev() {
        out.extend([p[0], p[1]]);
    }
    Ok(out)
}

/// How a pair runs: centre distance, wheel turns per pinion turn (negative), contact ratio, backlash along the pitch
/// circle and the interference margin. `a` is both tooth counts, module, pressure angle, both shifts and the thinning
/// of each tooth.
pub fn pair(a: &[f64]) -> Result<Vec<f64>, Refused> {
    let [z1, z2, module, pressure, x1, x2, thinning] = *a else {
        return Err(
            "a pair takes two tooth counts, module, pressure angle, two shifts and thinning".into(),
        );
    };
    let mesh = analyze_involute_pair(&InvolutePairSpec {
        pinion: spec(z1, module, pressure, x1)?,
        wheel: spec(z2, module, pressure, x2)?,
        center_distance_override_m: None,
        center_distance_tol_m: 0.0,
        tooth_thinning_m: 2.0 * thinning,
    })
    .map_err(|e| format!("{e:?}"))?;
    Ok(vec![
        mesh.working_center_distance_m,
        mesh.signed_velocity_ratio,
        mesh.transverse_contact_ratio,
        mesh.transverse_backlash_m,
        mesh.interference_margin_m,
    ])
}

/// The angle of a driven gear of `z2` teeth when its driver of `z1` teeth stands at `angle`. `bearing` points from the
/// driver's centre to the driven gear's. Both outlines have a tooth centred on their own +x axis at angle zero.
#[must_use]
pub fn driven(z1: f64, angle: f64, bearing: f64, z2: f64) -> f64 {
    bearing + PI + (PI - z1 * (angle - bearing)) / z2
}

/// Whole outline of a gear turned to `angle`, centred at `at`.
#[cfg(test)]
fn outline(a: &[f64], angle: f64, at: [f64; 2]) -> Vec<[f64; 2]> {
    let one = tooth(a).expect("a tooth");
    let n = a[0] as usize;
    let mut all = Vec::new();
    for i in 0..n {
        for p in one.chunks(2) {
            let q = turn([p[0], p[1]], angle + TAU * i as f64 / a[0]);
            all.push([q[0] + at[0], q[1] + at[1]]);
        }
    }
    all
}

#[cfg(test)]
mod tests {
    use super::*;

    const A20: f64 = 20.0 * PI / 180.0;

    fn inside(p: [f64; 2], shape: &[[f64; 2]]) -> bool {
        let mut odd = false;
        for i in 0..shape.len() {
            let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
            if (a[1] > p[1]) != (b[1] > p[1])
                && p[0] < (b[0] - a[0]) * (p[1] - a[1]) / (b[1] - a[1]) + a[0]
            {
                odd = !odd;
            }
        }
        odd
    }
    fn distance(p: [f64; 2], shape: &[[f64; 2]]) -> f64 {
        let mut best = f64::MAX;
        for i in 0..shape.len() {
            let (a, b) = (shape[i], shape[(i + 1) % shape.len()]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let t = (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / (dx * dx + dy * dy).max(1e-30))
                .clamp(0.0, 1.0);
            best = best.min((p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy));
        }
        best
    }

    #[test]
    fn the_fillet_runs_into_the_involute() {
        for z in [18.0, 20.0, 44.0, 66.0, 255.0] {
            let gear = spec(z, 0.008, A20, 0.0).unwrap();
            let one = tooth(&[z, 0.008, A20, 0.0, 0.0]).unwrap();
            // The upper half runs tip to root; the seam is the eighth point from its end.
            let points: Vec<_> = one.chunks(2).collect();
            let seam = points[points.len() - 8];
            let radius = seam[0].hypot(seam[1]);
            let roll = ((radius / gear.base_radius_m()).powi(2) - 1.0)
                .max(0.0)
                .sqrt();
            let want = FRAC_PI_2 / z + involute_fn(A20) - (roll - roll.atan());
            assert!(
                (seam[1].atan2(seam[0]) - want).abs() * radius < 2e-6,
                "z {z}: seam off by {}",
                (seam[1].atan2(seam[0]) - want) * radius
            );
            let root = points[points.len() - 1];
            assert!(
                (root[0].hypot(root[1]) - gear.root_radius_m()).abs() < 1e-9,
                "z {z}: root"
            );
        }
    }

    #[test]
    fn meshing_teeth_touch_and_never_overlap() {
        let thin = 0.00012;
        for (z1, z2, m, bearing) in [
            (44.0, 66.0, 0.007, 1.4),
            (48.0, 56.0, 0.007, -0.3),
            (56.0, 64.0, 0.007, 0.9),
            (18.0, 62.0, 0.001_25, 2.2),
        ] {
            let thin = thin * m / 0.007;
            let mesh = pair(&[z1, z2, m, A20, 0.0, 0.0, thin]).unwrap();
            assert!(mesh[2] > 1.2, "contact ratio {}", mesh[2]);
            let at = [mesh[0] * f64::cos(bearing), mesh[0] * f64::sin(bearing)];
            let mut closest = f64::MAX;
            for i in 0..24 {
                let angle = TAU / z1 * f64::from(i) / 24.0;
                let first = outline(&[z1, m, A20, 0.0, thin], angle, [0.0, 0.0]);
                let second = outline(&[z2, m, A20, 0.0, thin], driven(z1, angle, bearing, z2), at);
                let near = |p: &&[f64; 2], c: [f64; 2]| (p[0] - c[0]).hypot(p[1] - c[1]) < mesh[0];
                for p in first.iter().filter(|p| near(p, at)) {
                    let d = distance(*p, &second);
                    assert!(
                        !inside(*p, &second) || d < 2e-6,
                        "{z1}:{z2} overlap of {d} m at step {i}"
                    );
                    closest = closest.min(d);
                }
                for p in second.iter().filter(|p| near(p, [0.0, 0.0])) {
                    let d = distance(*p, &first);
                    assert!(
                        !inside(*p, &first) || d < 2e-6,
                        "{z2}:{z1} overlap of {d} m at step {i}"
                    );
                    closest = closest.min(d);
                }
            }
            // Centred in the gap, each side of a tooth clears its neighbour by about the thinning of one tooth.
            assert!(
                closest < 3.0 * thin,
                "{z1}:{z2} never comes closer than {closest} m"
            );
        }
    }
}
