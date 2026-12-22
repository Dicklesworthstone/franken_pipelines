//! One set of exogenous keys per paired window, separate per-run sampling
//! keys, independent blinding nonces and opaque identifiers. No Debug
//! implementation on anything containing opening material.
use super::*;
use authority::{seed_commitment, truth_commitment};

/// Implemented by the host with the OS random source. Neither a CLI seed
/// nor an actor parameter can be used as this source.
pub trait Entropy {
    fn next(&mut self) -> Result<[u8; 32]>;

    /// Called only after validating the full freeze, reservation and input.
    /// A durable source binds these words to the request before returning.
    fn window(&mut self, _request: Digest, count: usize) -> Result<Vec<[u8; 32]>> {
        (0..count).map(|_| self.next()).collect()
    }
}

struct Prepared(std::vec::IntoIter<[u8; 32]>);
impl Entropy for Prepared {
    fn next(&mut self) -> Result<[u8; 32]> {
        self.0.next().ok_or(Error::Entropy)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Domain {
    Generation,
    Scenario,
    Persona,
    Observation,
    Public,
}
impl Domain {
    const ALL: [Self; 5] = [
        Self::Generation,
        Self::Scenario,
        Self::Persona,
        Self::Observation,
        Self::Public,
    ];
    fn context(self) -> &'static str {
        match self {
            Self::Generation => "fpline.gym.truth.v1",
            Self::Scenario => "fpline.gym.scenario.v1",
            Self::Persona => "fpline.gym.persona.v1",
            Self::Observation => "fpline.gym.obs.v1",
            Self::Public => "fpline.gym.observable.v1",
        }
    }
    fn observable(self) -> bool {
        matches!(self, Self::Public | Self::Observation)
    }
}

#[derive(Default)]
struct KeySet(BTreeMap<[u8; 8], bool>);
impl KeySet {
    /// Compare the actual truncated keys, independent of counter or event.
    fn add(&mut self, domain: Domain, output: Digest) -> Result<()> {
        let mut short = [0; 8];
        short.copy_from_slice(&output.as_bytes()[..8]);
        let seen = self.0.entry(short).or_insert(domain.observable());
        check(*seen == domain.observable(), Error::Collision)
    }
}

#[derive(Clone)]
struct Keys {
    root: [u8; 32],
    nonce: [u8; 32],
}
impl Keys {
    fn event(&self, domain: Domain, window: &str, event: &str) -> Digest {
        let mut input = [0; 64];
        input[..32].copy_from_slice(&self.root);
        input[32..].copy_from_slice(&self.nonce);
        let key = derive_key(domain.context(), &input);
        // Neither identifier permits a NUL. There is no arm, wall clock,
        // call count, episode id, retry number or mutable RNG position here.
        keyed_hash(&key, format!("{window}\0{event}").as_bytes())
    }
}

#[derive(Clone)]
pub(super) struct EpisodeBinding {
    pub episode: OpaqueEpisodeId,
    pub world: SimAlias,
    pub principal: String,
    pub run: u32,
    sampling: [u8; 32],
}
impl EpisodeBinding {
    fn new(principal: &str, run: u32, source: &mut dyn Entropy) -> Result<Self> {
        let handle = source.next()?;
        let alias = source.next()?;
        let sampling = source.next()?;
        let mut scenario = String::from("w");
        const BASE32: &[u8; 32] = b"abcdefghijklmnopqrstuvwxyz234567";
        for b in &alias[..6] {
            scenario.push(BASE32[usize::from(b & 31)] as char);
        }
        let world = SimAlias::parse(&format!("sim.{scenario}.{}", hex(&alias[6..10])))?;
        let episode = OpaqueEpisodeId::parse(&format!("ep_{}", hex(&handle[..16])))?;
        Ok(Self {
            episode,
            world,
            principal: principal.to_owned(),
            run,
            sampling,
        })
    }
    fn sealed(&self) -> V {
        obj([
            ("episode", V::string(self.episode.as_str())),
            ("world", V::string(self.world.as_str())),
            ("principal", V::string(&self.principal)),
            ("run", V::unsigned(self.run.into())),
            ("sampling", V::string(hex(&self.sampling))),
        ])
    }
}

/// Private to a single scorer-owned window. The public seal covers both
/// the run pairing map and the domain material via the blinded manifest.
#[derive(Clone)]
pub(super) struct Window {
    pub bindings: Vec<EpisodeBinding>,
    pub seed: Digest,
    pub truth: Digest,
    pub ensemble: Digest,
    pub member: Digest,
    pub draw_request: Digest,
    keys: Keys,
    seed_nonce: [u8; 32],
    truth_nonce: [u8; 32],
    manifest: V,
    sealed: V,
}
impl Window {
    pub fn draw(
        plan: &Plan,
        attempt: Digest,
        debit: Option<Digest>,
        input: &V,
        source: &mut dyn Entropy,
    ) -> Result<Self> {
        input.keys(&["lane", "member", "truth", "scenario_draws", "stop"])?;
        let member_id = input.id("member")?;
        check(
            matches!(input.field("truth")?, V::Object(m) if !m.is_empty()),
            Error::Invalid,
        )?;
        check(
            input.rows("scenario_draws")?.len() == plan.events.len(),
            Error::Invalid,
        )?;
        let mut ids = BTreeSet::new();
        for event in input.rows("scenario_draws")? {
            let id = event.id("event")?;
            check(plan.events.contains(id) && ids.insert(id), Error::Invalid)?;
        }
        check(
            matches!(input.field("stop")?, V::Null | V::Number(_)),
            Error::Invalid,
        )?;
        if !matches!(input.field("stop")?, V::Null) {
            input.unsigned("stop")?;
        }
        let draw_request = content(input)?;
        let request = content(&obj([
            ("attempt", pin(attempt)),
            ("reservation", debit.map_or(V::Null, pin)),
            ("sealed_input", pin(draw_request)),
        ]))?;
        let runs: usize = plan.arms.values().map(|arm| arm.runs as usize).sum();
        let count = 5 + 3 * runs;
        let words = source.window(request, count)?;
        check(words.len() == count, Error::Entropy)?;
        let source = &mut Prepared(words.into_iter());
        let keys = Keys {
            root: source.next()?,
            nonce: source.next()?,
        };
        let seed_nonce = source.next()?;
        let truth_nonce = source.next()?;
        let identity_nonce = source.next()?;
        let mut used = KeySet::default();
        let mut domains = vec![];
        for domain in Domain::ALL {
            for event in &plan.events {
                used.add(domain, keys.event(domain, &plan.window, event))?;
            }
            domains.push(V::string(domain.context()));
        }
        let mut bindings = vec![];
        let mut worlds = BTreeSet::new();
        let mut episodes = BTreeSet::new();
        for arm in plan.arms.values() {
            for run in 0..arm.runs {
                let row = EpisodeBinding::new(&arm.principal, run, source)?;
                check(
                    worlds.insert(row.world.as_str().to_owned())
                        && episodes.insert(row.episode.as_str().to_owned()),
                    Error::Collision,
                )?;
                // Agent-side sampling is observable, even when the sample
                // sequence is not released by the submitting policy.
                used.add(Domain::Public, Digest::from_bytes(row.sampling))?;
                bindings.push(row);
            }
        }
        check(source.0.len() == 0, Error::Entropy)?;
        shuffle(&mut bindings, &plan.window, &identity_nonce)?;
        let manifest = obj([
            ("schema", V::string("fpline.scorer.paired_window/1")),
            ("window", V::string(&plan.window)),
            ("sealed_input", pin(draw_request)),
            ("attempt", pin(attempt)),
            ("reservation", debit.map_or(V::Null, pin)),
            ("root", V::string(hex(&keys.root))),
            ("domain_nonce", V::string(hex(&keys.nonce))),
            ("identity_nonce", V::string(hex(&identity_nonce))),
            ("domains", V::Array(domains)),
            (
                "events",
                V::Array(plan.events.iter().map(V::string).collect()),
            ),
            (
                "runs",
                V::Array(bindings.iter().map(EpisodeBinding::sealed).collect()),
            ),
        ]);
        let seed = seed_commitment(content(&manifest)?, &seed_nonce);
        let truth = truth_commitment(content(input.field("truth")?)?, &truth_nonce);
        let ensemble = keyed_hash(
            &identity_nonce,
            format!("ensemble\0{}", plan.ensemble).as_bytes(),
        );
        let member = keyed_hash(&identity_nonce, format!("member\0{member_id}").as_bytes());
        Ok(Self {
            keys,
            manifest,
            seed_nonce,
            truth_nonce,
            seed,
            truth,
            ensemble,
            member,
            draw_request,
            sealed: input.clone(),
            bindings,
        })
    }
    pub fn event(&self, domain: Domain, plan: &Plan, id: &str) -> Result<Digest> {
        check(plan.events.contains(id), Error::Invalid)?;
        Ok(self.keys.event(domain, &plan.window, id))
    }
    pub fn binding(&self, principal: &str, run: u32) -> Result<&EpisodeBinding> {
        self.bindings
            .iter()
            .find(|b| b.principal == principal && b.run == run)
            .ok_or(Error::Foreign)
    }
    pub fn owner(&self, principal: &str, episode: &str) -> Result<&EpisodeBinding> {
        self.bindings
            .iter()
            .find(|b| b.principal == principal && b.episode.as_str() == episode)
            .ok_or(Error::Foreign)
    }
    pub fn open(&self) -> V {
        obj([
            ("manifest", self.manifest.clone()),
            ("seed_nonce", V::string(hex(&self.seed_nonce))),
            ("truth_nonce", V::string(hex(&self.truth_nonce))),
            ("sealed", self.sealed.clone()),
        ])
    }
}

/// Fisher-Yates with a nonce-keyed stream for this round only. Neither
/// outcomes nor the agent's number of calls affect the display order.
fn shuffle<T>(values: &mut [T], round: &str, nonce: &[u8; 32]) -> Result<()> {
    let key = derive_key("fpline.gym.order.v1", nonce);
    let mut cursor = 0_u64;
    for i in (1..values.len()).rev() {
        let bound = (i + 1) as u64;
        let reject = bound.wrapping_neg() % bound;
        let j = loop {
            let word = keyed_hash(&key, format!("{round}\0{cursor}").as_bytes());
            cursor = cursor.checked_add(1).ok_or(Error::Entropy)?;
            let n = u64::from_le_bytes(
                word.as_bytes()[..8]
                    .try_into()
                    .map_err(|_| Error::Entropy)?,
            );
            if n >= reject {
                break (n % bound) as usize;
            }
        };
        values.swap(i, j);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Read;
    struct Os(std::fs::File);
    impl Entropy for Os {
        fn next(&mut self) -> Result<[u8; 32]> {
            let mut buf = [0; 32];
            self.0.read_exact(&mut buf).map_err(|_| Error::Entropy)?;
            check(buf != [0; 32], Error::Entropy)?;
            Ok(buf)
        }
    }

    #[test]
    fn shuffle_is_nonce_keyed_and_complete() -> Result<()> {
        let original = (0..256).collect::<Vec<_>>();
        let mut first = original.clone();
        let mut replay = original.clone();
        let mut alternate = original.clone();
        let mut other_round = original.clone();
        shuffle(&mut first, "a", &[1; 32])?;
        shuffle(&mut replay, "a", &[1; 32])?;
        shuffle(&mut alternate, "a", &[2; 32])?;
        shuffle(&mut other_round, "b", &[1; 32])?;
        assert_eq!(first, replay);
        assert_ne!(first, alternate);
        assert_ne!(first, other_round);
        first.sort_unstable();
        assert_eq!(first, original);
        Ok(())
    }
    #[test]
    fn alias_unlinkable() -> Result<()> {
        let mut os = Os(std::fs::File::open("/dev/urandom").map_err(|_| Error::Entropy)?);
        let mut worlds = BTreeSet::new();
        let mut episodes = BTreeSet::new();
        for _ in 0..10_000 {
            let b = EpisodeBinding::new("same-member", 0, &mut os)?;
            assert!(b.episode.as_str().starts_with("ep_"));
            assert!(b.world.as_str().starts_with("sim.w"));
            assert!(worlds.insert(b.world.as_str().to_owned()));
            assert!(episodes.insert(b.episode.as_str().to_owned()));
        }
        assert_eq!((worlds.len(), episodes.len()), (10000, 10000));
        Ok(())
    }

    #[test]
    fn keys_cover_all_counters_and_event_order_is_irrelevant() -> Result<()> {
        let keys = Keys {
            root: [7; 32],
            nonce: [13; 32],
        };
        let mut index = KeySet::default();
        let mut observed = BTreeMap::new();
        for event in 0..512 {
            for domain in Domain::ALL {
                let output = keys.event(domain, "window", &event.to_string());
                index.add(domain, output)?;
                observed.insert((domain, event), output);
            }
        }
        for event in (0..512).rev() {
            for domain in Domain::ALL.into_iter().rev() {
                let id = event.to_string();
                let output = keys.event(domain, "window", &id);
                assert_eq!(observed[&(domain, event)], output);
                assert_ne!(output, keys.event(domain, "window2", &id));
                assert_ne!(
                    output,
                    Keys {
                        nonce: [14; 32],
                        root: keys.root
                    }
                    .event(domain, "window", &id)
                );
            }
        }
        let mut conflict = index;
        let mut bytes = observed[&(Domain::Generation, 3)].into_bytes();
        bytes[31] ^= 1;
        assert_eq!(
            conflict.add(Domain::Public, Digest::from_bytes(bytes)),
            Err(Error::Collision)
        );
        Ok(())
    }
}
