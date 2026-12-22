//! Pure, source-bound Form 2 gas-account and compressor-station drafts (BD-327).
//!
//! The caller supplies already authorized, immutable Prover/FilingFact projections
//! and the calculation relationships extracted from its pinned taxonomy. This
//! neutral boundary neither admits those records nor certifies their sources.
//! Exact values, full station dimensions, vintages and source commitments survive
//! rendering. Official taxonomy qualification and daemon admission are separate.

mod codec;
mod duration;
mod model;
mod render;
mod xbrl;

pub use duration::{format_operating_duration, parse_operating_duration};
pub use model::*;
pub use render::{render_form2_p508, render_form2_p520};
pub use xbrl::{Form2XbrlFactBinding, Form2XbrlInstance, GYM_XBRL_MARKER, serialize_form2_gym_xbrl};
