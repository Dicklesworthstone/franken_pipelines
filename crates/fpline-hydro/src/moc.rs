//! A pressure wave in one liquid line, followed by the method of characteristics inside a bounded window (§13.10).
//!
//! A tank holds the head at the start of the line and a valve stands at its end. Shut the valve and the liquid stops
//! against it; the pressure that makes runs back up the line at the speed of sound, reflects from the tank, and returns.
//! These steps are explicit and a second or less long. They never move a network's own clock: a window opens on a trigger,
//! ends when its time is up, refuses if its budget of steps can't reach that, and hands back what it found (D-16).

use crate::{GRAVITY, Refused};

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Line {
    /// m, m, m/s, kg/m³, and Darcy's factor (0 for no friction).
    pub(crate) length: f64,
    pub(crate) bore: f64,
    pub(crate) wave: f64,
    pub(crate) density: f64,
    pub(crate) friction: f64,
    /// Head at the tank, m, and the speed of the liquid before the event, m/s.
    pub(crate) head: f64,
    pub(crate) speed: f64,
}

/// A bounded stretch of explicit steps (§13.3).
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Window {
    pub(crate) trigger: String,
    pub(crate) cells: u32,
    /// Seconds. A wave must not cross more than one cell in a step.
    pub(crate) step: f64,
    /// The seconds of the line's own time it follows.
    pub(crate) length: f64,
    /// The most steps it may take.
    pub(crate) budget: u32,
}

/// What a window hands back: the line as it stood at the end, and what the valve saw.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Handoff {
    pub(crate) trigger: String,
    pub(crate) steps: u32,
    pub(crate) seconds: f64,
    /// Head at the valve after each step, m, starting from the moment before the event.
    pub(crate) valve: Vec<f64>,
    pub(crate) head: Vec<f64>,
    pub(crate) speed: Vec<f64>,
    /// The largest rise in pressure at the valve, Pa.
    pub(crate) rise: f64,
    /// The lowest head anywhere on the line, m.
    pub(crate) low: f64,
}

/// Joukowsky's rise, Pa: the pressure made by stopping liquid of density `density` moving at `speed`, where sound travels
/// at `wave`.
pub(crate) fn joukowsky(density: f64, wave: f64, speed: f64) -> f64 {
    density * wave * speed
}

impl Window {
    /// Follows `line` after its valve closes. `opening(t)` is how open the valve is `t` seconds after the trigger: 1 as it
    /// was, 0 shut.
    pub(crate) fn run(&self, line: &Line, opening: impl Fn(f64) -> f64) -> Result<Handoff, Refused> {
        let positive = |v: f64| v.is_finite() && v > 0.0;
        let sizes = [line.length, line.bore, line.wave, line.density, line.speed, line.head, self.step, self.length];
        if !sizes.into_iter().all(positive) || !line.friction.is_finite() || line.friction < 0.0 || !(1..=100_000).contains(&self.cells) {
            return Err(Refused::Model("the line or its window has a size that isn't usable".into()));
        }
        let n = self.cells as usize;
        let dx = line.length / f64::from(self.cells);
        let courant = line.wave * self.step / dx;
        if courant > 1.0 + 1e-12 {
            return Err(Refused::StepTooLong(format!("in {} s a wave crosses {courant:.3} cells, and it may cross one at most", self.step)));
        }
        let (b, drag) = (line.wave / GRAVITY, line.friction * line.wave * self.step / (2.0 * GRAVITY * line.bore));
        let slope = line.friction * line.speed * line.speed / (2.0 * GRAVITY * line.bore);
        let mut head: Vec<f64> = (0..=self.cells).map(|k| line.head - slope * dx * f64::from(k)).collect();
        let mut speed = vec![line.speed; n + 1];
        let still = head[n];
        if still <= 0.0 {
            return Err(Refused::Model("the tank's head doesn't reach the valve at this speed".into()));
        }
        let (mut valve, mut low) = (vec![still], still);
        for steps in 0..=self.budget {
            if self.step * f64::from(steps) >= self.length * (1.0 - 1e-12) {
                let top = valve.iter().copied().fold(f64::MIN, f64::max);
                let rise = (top - still) * line.density * GRAVITY;
                return Ok(Handoff { trigger: self.trigger.clone(), steps, seconds: self.step * f64::from(steps), rise, low, valve, head, speed });
            }
            // Where the characteristics that meet at each point left the last time level: `courant` of a cell away.
            let from = |v: &[f64], k: usize, side: usize| if courant >= 1.0 { v[side] } else { v[k] + courant * (v[side] - v[k]) };
            let plus = |k: usize| {
                let (h, v) = (from(&head, k, k - 1), from(&speed, k, k - 1));
                h + b * v - drag * v * v.abs()
            };
            let minus = |k: usize| {
                let (h, v) = (from(&head, k, k + 1), from(&speed, k, k + 1));
                h - b * v + drag * v * v.abs()
            };
            let (mut h, mut v) = (vec![0.0; n + 1], vec![0.0; n + 1]);
            h[0] = line.head;
            v[0] = (h[0] - minus(0)) / b;
            for k in 1..n {
                let (p, m) = (plus(k), minus(k));
                h[k] = 0.5 * (p + m);
                v[k] = 0.5 * (p - m) / b;
            }
            // The valve passes speed·opening·√(h/still), met with the wave arriving from the line: h = p − b·v.
            let (p, open) = (plus(n), opening(self.step * f64::from(steps + 1)).clamp(0.0, 1.0));
            let c = line.speed * open * line.speed * open / still;
            let root = |p: f64| 0.5 * ((c * b * c * b + 4.0 * c * p).sqrt() - c * b);
            v[n] = if p >= 0.0 { root(p) } else { -root(-p) };
            h[n] = p - b * v[n];
            valve.push(h[n]);
            low = h.iter().copied().fold(low, f64::min);
            (head, speed) = (h, v);
        }
        Err(Refused::Unvalidated(format!("the window opened by {} used its {} steps before its end condition held", self.trigger, self.budget)))
    }
}
