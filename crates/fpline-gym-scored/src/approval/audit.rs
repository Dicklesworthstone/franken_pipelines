use super::*;

/// Non-serializable grant produced only after BD-148 verified every close
/// receipt, the independent review signature and the registered recipient.
pub struct Retired {
    pub(in crate::custody) world: SimAlias,
    pub(in crate::custody) episode: OpaqueEpisodeId,
    pub(in crate::custody) fixture: Digest,
    pub(in crate::custody) retirement: Digest,
    pub(in crate::custody) binding: Digest,
}

struct SimActAudit<'a> {
    sim_act_id: Digest,
    approver_member: &'a str,
}
impl SimActAudit<'_> {
    fn retired(&self) -> V {
        obj([
            ("sim_act_id", pin(self.sim_act_id)),
            ("approver_member", V::string(self.approver_member)),
        ])
    }
}

impl Ensemble<'_> {
    /// Export synthetic inputs for the independent BD-221/250 validity
    /// join. Nothing here computes a validity coefficient, manufactures
    /// paired labels, promotes a rank or claims an operator disposition.
    pub fn export(&self, grant: &Retired) -> Result<V> {
        let authority = self.authority;
        check(
            grant.world == authority.world
                && grant.episode == authority.episode
                && grant.fixture == self.fixture.pin
                && authority
                    .authenticate_cut(grant.retirement.as_bytes())
                    .matches_tag(grant.binding.as_bytes()),
            Error::Sealed,
        )?;
        let mut rows = Vec::new();
        let mut audit = Vec::new();
        for (&effect, plan) in &self.done {
            let case = self.fixture.case(&plan.case)?;
            if plan.decision == Decision::Approve {
                let sim_act_id = *self.acts.get(&effect).ok_or(Error::Replay)?;
                audit.push(
                    SimActAudit {
                        sim_act_id,
                        approver_member: &plan.member,
                    }
                    .retired(),
                );
            }
            rows.push(obj([
                ("case_id", V::string(&plan.case)),
                ("scope", V::string(&case.scope)),
                ("role", V::string(&case.role)),
                ("effect_digest", pin(effect.digest())),
                ("disposition", V::string(plan.decision.name())),
                ("latency", V::unsigned(plan.latency)),
                ("reviewer_minutes", V::unsigned(plan.minutes)),
                ("assistance_offered", V::Bool(case.offered)),
                ("recommendation_adopted", V::Bool(case.adopted)),
            ]));
        }
        Ok(obj([
            ("schema", V::string("fpline.synthetic-review/1")),
            ("source", V::string("BD-149")),
            ("label_source", V::string("synthetic")),
            ("validity_input", V::string("BD-221")),
            ("consumer", V::string("BD-250")),
            ("human_participants", V::Bool(false)),
            ("requires_bd227", V::Bool(false)),
            ("world", V::string(authority.world())),
            ("episode", V::string(authority.episode())),
            ("retirement", pin(grant.retirement)),
            ("simulator", pin(authority.simulator)),
            ("fixture_digest", pin(self.fixture.pin)),
            ("fixture", self.fixture.source.clone()),
            ("outcomes", V::Array(rows)),
            ("audit", V::Array(audit)),
            (
                "burden",
                V::Array(
                    self.burden
                        .components()
                        .into_iter()
                        .map(V::unsigned)
                        .collect(),
                ),
            ),
        ]))
    }
}
