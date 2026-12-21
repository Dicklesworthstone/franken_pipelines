//! `fpline-forecast`: a forecast sealed before the answer exists, then opened and scored.
use crate::{Answer, Args, Stop, json};
use fpline_core::{
    CanonicalF64, WorldId,
    hash::{Digest, hash},
};
use fpline_forecast::ledger::{BlindedCommitment, BlindingNonce, ForecastEstimand, ForecastRegistration, RegisteredLaw};
use fpline_forecast::{Gaussian, QuantitySpace, TargetScale, TargetValue};

/// 1 July 2027, when the next yearly index takes effect.
const JULY_2027: i64 = 1_814_400_000;

fn stop(e: impl std::fmt::Display) -> Stop {
    Stop::refused(None, e)
}

fn number(args: &mut Args<'_>) -> Result<CanonicalF64, Stop> {
    CanonicalF64::new(args.num()?).map_err(|e| Stop::refused(None, format!("{e:?}")))
}

fn registration(mean: CanonicalF64, sd: CanonicalF64, words: &str) -> Result<(ForecastRegistration, BlindingNonce, QuantitySpace), Stop> {
    let space = QuantitySpace::new("oil_index_multiplier", "ratio").map_err(stop)?;
    let world = WorldId::parse("shp.site").map_err(|_| Stop::bad("world"))?;
    let frozen = ForecastRegistration::freeze(
        world,
        "Q-RATES-2027-07",
        "industry",
        "anc_site",
        "visitor",
        ForecastEstimand::Observable,
        JULY_2027,
        "ferc:rm93-11:annual-notice",
        RegisteredLaw::Gaussian { space: space.clone(), mean, std_dev: sd },
        vec![],
        false,
    )
    .map_err(stop)?;
    let nonce = BlindingNonce::from_bytes(*hash(words.as_bytes()).as_bytes()).map_err(stop)?;
    Ok((frozen, nonce, space))
}

/// Arguments: mean, standard deviation, the secret words. Returns only what would be published.
pub fn commit(mut args: Args<'_>) -> Answer {
    let (mean, sd) = (number(&mut args)?, number(&mut args)?);
    let (frozen, nonce, _) = registration(mean, sd, args.text()?)?;
    let sealed = BlindedCommitment::commit(&frozen, nonce);
    Ok(json::object([
        ("id", json::text(&sealed.registration_id)),
        ("digest", json::text(&sealed.commitment_digest.to_hex())),
    ]))
}

/// Arguments: the published id and digest, then the mean, standard deviation and secret words now being
/// claimed, then the outcome. The seal is checked before anything is scored.
pub fn open(mut args: Args<'_>) -> Answer {
    let sealed = BlindedCommitment {
        registration_id: args.text()?.to_owned(),
        commitment_digest: args.text()?.parse::<Digest>().map_err(|_| Stop::bad("bad digest"))?,
    };
    let (mean, sd) = (number(&mut args)?, number(&mut args)?);
    let (frozen, nonce, space) = registration(mean, sd, args.text()?)?;
    sealed.verify_reveal(&frozen, nonce).map_err(stop)?;
    let target = |v| TargetValue::new(space.clone(), v);
    let law = Gaussian::new(target(mean), TargetScale::new(target(sd)).map_err(stop)?).map_err(stop)?;
    let score = law.crps(&target(number(&mut args)?)).map_err(stop)?;
    Ok(json::object([("loss", score.loss().finite().map_or_else(|| "null".into(), |v| v.get().to_string()))]))
}
