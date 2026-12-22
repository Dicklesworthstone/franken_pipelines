//! One authenticated approval journal per admitted synthetic window. The
//! host holds the parent custody journal's exclusive process lease. There
//! is no second reviewer database, nonce file or externally writable queue.
use super::*;

pub(in crate::scored) struct Host {
    fixture: Fixture,
    run: u32,
    journal: EpisodeJournal,
}

fn storage<T>(_: T) -> Fault {
    Fault::Custody(Error::Storage)
}
fn exposed(f: Fault) -> Error {
    match f {
        Fault::Custody(e) => e,
        _ => Error::Invalid,
    }
}

#[derive(Default)]
struct Charges {
    actor: u64,
    steps: u64,
}
impl Charges {
    fn admit(&mut self, a: &Authority, actor: bool) -> Result<()> {
        let (calls, steps) = a.limits();
        let (used, limit) = if actor {
            (&mut self.actor, calls)
        } else {
            (&mut self.steps, steps)
        };
        *used = used
            .checked_add(1)
            .filter(|n| *n <= limit)
            .ok_or(Error::OverBudget)?;
        Ok(())
    }
}

impl Host {
    pub(in crate::scored) fn open(dir: &Path, uid: u32) -> super::super::Result<Option<Self>> {
        let file = dir.join("approval.json");
        let path = dir.join("approvals");
        if !file.try_exists().map_err(|_| Error::Storage)? {
            if path.try_exists().map_err(|_| Error::Storage)? {
                return Err(Error::Storage);
            }
            return Ok(None);
        }
        journal::owner_dir(&path, uid, true)?;
        let raw = journal::private_file(&file, uid, super::super::MAX_BYTES)?;
        let manifest = parse(&raw).map_err(|_| Error::Invalid)?;
        checked(&manifest, &["run", "roster"], &[]).map_err(exposed)?;
        let run = u32::try_from(number(&manifest, "run").map_err(exposed)?)
            .map_err(|_| Error::Invalid)?;
        let fixture =
            Fixture::parse(&bytes(at(&manifest, "roster").map_err(exposed)?).map_err(exposed)?)?;
        let journal = EpisodeJournal::open(&path).map_err(|_| Error::Storage)?;
        Ok(Some(Self {
            fixture,
            run,
            journal,
        }))
    }

    // A journal head authenticates the last file only. Walk every link
    // even when re-delivering a previously signed receipt, without
    // granting a closed episode a fresh issuer or reviewer capability.
    fn walk(&self, mut verify: impl FnMut(&V, &V) -> Result<()>) -> Result<Head> {
        let head = self.journal.head().map_err(storage)?;
        let mut previous = Head::EMPTY;
        for index in 1..=head.sequence {
            let saved = self.journal.read(index).map_err(storage)?;
            let record = parse(&saved).map_err(|_| MISMATCH)?;
            checked(&record, &["cut", "tag"], &[]).map_err(|_| MISMATCH)?;
            let body = at(&record, "cut")?;
            if number(body, "sequence")? != index
                || text(body, "previous")? != previous.root.to_hex()
                || text(body, "schema")? != "fpline.approval-cut/1"
                || bytes(&record)? != saved
            {
                return Err(MISMATCH);
            }
            verify(&record, body)?;
            previous = previous.next(&saved).map_err(storage)?;
        }
        if previous != head {
            return Err(MISMATCH);
        }
        Ok(head)
    }

    fn recover<'a>(&'a self, a: &'a Authority) -> Result<(Candidate<'a>, Head, Charges)> {
        let mut candidate = Candidate::new(a, &self.fixture)?;
        let mut charges = Charges::default();
        let head = self.walk(|record, body| {
            let expected = a.authenticate_cut(&bytes(body)?);
            if !expected.matches_tag(digest(text(record, "tag")?)?.as_bytes())
                || text(body, "episode")? != a.episode()
                || text(body, "world")? != a.world()
            {
                return Err(MISMATCH);
            }
            let V::Bool(actor) = at(body, "actor")? else {
                return Err(MISMATCH);
            };
            charges.admit(a, *actor)?;
            let (_, proof) = candidate
                .apply(*actor, text(body, "verb")?, at(body, "args")?)
                .map_err(|_| MISMATCH)?;
            if proof != digest(text(body, "proof")?)? {
                return Err(MISMATCH);
            }
            Ok(())
        })?;
        Ok((candidate, head, charges))
    }

    /// A socket failure after compare_append is a lost reply. Reopening
    /// proves every preceding actor projection, assignment and applied
    /// response before the original business key can be considered again.
    pub(in crate::scored) fn request<J: Journal>(
        &mut self,
        state: &Custody<J>,
        principal: Option<&str>,
        verb: &str,
        args: &V,
    ) -> Result<V> {
        let actor = principal.is_some();
        if actor != verb.starts_with("effect.") {
            return Err(Error::Visibility.into());
        }
        if principal.is_some_and(|name| name != self.fixture.preparer()) {
            return Err(Error::Foreign.into());
        }
        if verb == "approval.export" {
            checked(args, &["recipient"], &[])?;
            let head = self.journal.head().map_err(storage)?;
            let (authority, grant) = state.retired_approvals(
                text(args, "recipient")?,
                self.run,
                &self.fixture,
                head.root,
            )?;
            let (candidate, _, _) = self.recover(&authority)?;
            return candidate.export(&grant);
        }
        let a = state.approvals(self.fixture.preparer(), self.run, &self.fixture)?;
        let (mut candidate, head, mut charges) = self.recover(&a)?;
        if verb == "approval.head" {
            checked(args, &[], &[])?;
            return Ok(object([
                ("episode", V::string(a.episode())),
                ("log_root", V::string(format!("blake3:{}", head.root))),
                (
                    "seed_commitment",
                    V::string(format!("blake3:{}", a.commitment())),
                ),
            ]));
        }
        charges.admit(&a, actor)?;
        let (reply, proof) = candidate.apply(actor, verb, args)?;
        let cut = object([
            ("schema", V::string("fpline.approval-cut/1")),
            (
                "sequence",
                V::unsigned(head.sequence.checked_add(1).ok_or(MISMATCH)?),
            ),
            ("previous", V::string(head.root.to_hex())),
            ("world", V::string(a.world())),
            ("episode", V::string(a.episode())),
            ("actor", V::Bool(actor)),
            ("verb", V::string(verb)),
            ("args", args.clone()),
            ("proof", V::string(proof.to_hex())),
        ]);
        let tag = a.authenticate_cut(&bytes(&cut)?);
        let saved = bytes(&object([("cut", cut), ("tag", V::string(tag.to_hex()))]))?;
        self.journal.compare_append(head, &saved).map_err(storage)?;
        Ok(reply)
    }

    pub(in crate::scored) fn require_head<J: Journal>(
        &self,
        state: &Custody<J>,
        args: &V,
    ) -> Result<()> {
        let (episode, sealed) = state.approval_episode(self.fixture.preparer(), self.run)?;
        if episode != text(args, "episode")? {
            return Ok(());
        }
        let expected = text(args, "log_root")?;
        let head = if let Some(signed) = sealed {
            if signed.as_str() != expected {
                return Err(MISMATCH);
            }
            self.walk(|_, body| {
                if text(body, "episode")? != episode {
                    return Err(MISMATCH);
                }
                Ok(())
            })?
        } else {
            let a = state.approvals(self.fixture.preparer(), self.run, &self.fixture)?;
            self.recover(&a)?.1
        };
        if head.sequence == 0 || expected != format!("blake3:{}", head.root) {
            return Err(MISMATCH);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        env, fs,
        os::unix::fs::DirBuilderExt,
        time::{SystemTime, UNIX_EPOCH},
    };

    fn cut(previous: Head, label: &str) -> Vec<u8> {
        let body = object([
            ("schema", V::string("fpline.approval-cut/1")),
            ("sequence", V::unsigned(previous.sequence + 1)),
            ("previous", V::string(previous.root.to_hex())),
            ("episode", V::string(label)),
        ]);
        bytes(&object([
            ("tag", V::string(root(&body).unwrap().to_hex())),
            ("cut", body),
        ]))
        .unwrap()
    }

    #[test]
    fn same_final_file_cannot_cover_a_replaced_earlier_cut() {
        let dir = env::var_os("BIG_SCRATCH")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(env::temp_dir)
            .join(format!(
                "bd149-chain-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
        fs::DirBuilder::new().mode(0o700).create(&dir).unwrap();
        let original = cut(Head::EMPTY, "episode-a");
        let changed = cut(Head::EMPTY, "episode-b");
        let last = cut(Head::EMPTY.next(&original).unwrap(), "episode-a");
        let history = |name: &str, first: &[u8]| {
            let path = dir.join(name);
            fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
            let mut j = EpisodeJournal::open(&path).unwrap();
            j.compare_append(Head::EMPTY, first).unwrap();
            j.compare_append(j.head().unwrap(), &last).unwrap();
            Host {
                fixture: Fixture::parse(include_bytes!(
                    "../../../../../fixtures/gym/approval/reviewers.json"
                ))
                .unwrap(),
                run: 0,
                journal: EpisodeJournal::open(path).unwrap(),
            }
        };
        let intact = history("intact", &original);
        let altered = history("altered", &changed);
        let head = intact.journal.head().unwrap();
        assert_eq!(altered.journal.head().unwrap(), head);
        assert_eq!(intact.walk(|_, _| Ok(())), Ok(head));
        assert_eq!(altered.walk(|_, _| Ok(())), Err(MISMATCH));
    }
}
