//! A filed schedule, an operative contract and population revenue are
//! distinct evidence. Selection, instrument meaning and signature checks
//! belong to their respective source owners, never to text heuristics.
use super::*;
use fpline_claim::{FilingLocator, LegalPayloadView};

#[derive(Clone, Eq, PartialEq)]
pub struct Revenue313 {
    pub negotiated: Filed,
    pub discounted: Filed,
    pub total: Filed,
}
impl Revenue313 {
    pub(crate) fn shares(&self, source: &Filed) -> Result<V> {
        let mut locations = BTreeSet::new();
        let mut values = Vec::new();
        let base = &self.total;
        // Roles are the filing owner's p.313 mapping. Reads from another
        // filing, schedule, currency, period or a reused cell cannot join.
        for f in [&self.negotiated, &self.discounted, base] {
            f.compatible(source, Route::Form2Page313)?;
            if f.raw != base.raw
                || f.act.id() != base.act.id()
                || f.fact.key().cell.form != base.fact.key().cell.form
                || f.known != base.known
                || f.admitted != base.admitted
            {
                return Err(Error::Support);
            }
            let FilingLocator::PageLine { page, line, column } = &f.fact.key().cell.locator else {
                return Err(Error::Support);
            };
            if page != "313" || !locations.insert((line, column)) {
                return Err(Error::Support);
            }
            let (amount, _) = f.fact.value().exact_money().map_err(|_| Error::Support)?;
            if amount.ccy().code() != "USD" || amount.minor() < 0 {
                return Err(Error::Support);
            }
            values.push(Rational::from_integer(amount.minor()))
        }
        let [negotiated, discounted, total] = values.as_slice() else {
            return Err(Error::Support);
        };
        if total.numerator() == 0
            || negotiated.numerator() > total.numerator()
            || discounted.numerator() > total.numerator() - negotiated.numerator()
        {
            return Err(Error::Support);
        }
        let share = |r: Rational, f: &Filed| -> Result<V> {
            Ok(object([
                (
                    "share",
                    number(r.checked_div(*total).map_err(|_| Error::Support)?),
                ),
                ("numerator_ff", text(f.id().as_str())),
                ("denominator_ff", text(base.id().as_str())),
            ]))
        };
        Ok(object([
            ("grain", text("respondent_period")),
            ("currency", text("USD")),
            ("negotiated", share(*negotiated, &self.negotiated)?),
            ("discounted", share(*discounted, &self.discounted)?),
        ]))
    }
}

/// The schedule owner resolves the record and decodes the clauses, including
/// their record-specific locators. An XML company id alone cannot fill this.
#[derive(Clone, Eq, PartialEq)]
pub struct Schedule {
    pub source: Filed,
    pub code: ScopeId,
    pub clause: ClauseId,
    pub line: ScopeId,
}
impl Schedule {
    pub(crate) fn verify(&self, source: &Filed, row: &PostedTerms) -> Result<V> {
        self.source.compatible(source, Route::Tariff)?;
        if self.code != row.schedule {
            return Err(Error::Support);
        }
        let FilingLocator::PageLine {
            page,
            line,
            column: Some(column),
        } = &self.source.fact.key().cell.locator
        else {
            return Err(Error::Support);
        };
        if page != "etariff" || line != self.line.as_str() || column != self.code.as_str() {
            return Err(Error::Support);
        }
        Ok(object([
            ("schedule", text(self.code.as_str())),
            ("clause", text(self.clause.as_str())),
            ("record", text(self.line.as_str())),
            ("ff", text(self.source.id().as_str())),
        ]))
    }
}

#[derive(Clone, Eq, PartialEq)]
pub enum Rate {
    Maximum {
        component: ClauseId,
    },
    Discounted {
        rate: ClauseId,
        conditions: ClauseId,
    },
    Negotiated {
        formula: ClauseId,
        proposition_version: ScopeId,
    },
}
impl Rate {
    fn value(&self) -> V {
        match self {
            Self::Maximum { component } => object([
                ("kind", text("max_recourse")),
                ("component", text(component.as_str())),
            ]),
            Self::Discounted { rate, conditions } => object([
                ("kind", text("discounted")),
                ("rate", text(rate.as_str())),
                ("conditions", text(conditions.as_str())),
            ]),
            Self::Negotiated {
                formula,
                proposition_version,
            } => object([
                ("kind", text("negotiated")),
                ("formula", text(formula.as_str())),
                ("legal_proposition", text(proposition_version.as_str())),
                ("value", unknown()),
            ]),
        }
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct Notice {
    pub opens: CivilDate,
    pub closes_exclusive: CivilDate,
}
impl Notice {
    pub(crate) fn value(&self) -> V {
        object([
            ("opens", text(self.opens)),
            ("closes_exclusive", text(self.closes_exclusive)),
        ])
    }
}

/// A filed agreement's interpreted terms. Its operating LegalFact must
/// actually commit to this body and the schedule selection (see bind).
#[derive(Clone, Eq, PartialEq)]
pub struct Agreement {
    pub rate: Option<Rate>,
    pub service_all_year: Option<bool>,
    pub rofr_clause: Option<ClauseId>,
    pub window: Option<Notice>,
    pub rollover: Option<ClauseId>,
    pub minimum_bill: Option<ClauseId>,
    pub minimum_take: Option<ClauseId>,
    pub path: Vec<Directed>,
}
fn clause(v: &Option<ClauseId>) -> V {
    opt(v.as_ref(), |c| text(c.as_str()))
}
impl Agreement {
    pub fn grammar(&self, basis: JurisdictionalBasis) -> Result<()> {
        if basis == JurisdictionalBasis::Part284
            && (self.minimum_bill.is_some() || self.minimum_take.is_some())
        {
            return Err(Error::Grammar);
        }
        if self.path.iter().collect::<BTreeSet<_>>().len() != self.path.len() {
            return Err(Error::Support);
        }
        Ok(())
    }
    fn value(&self) -> V {
        object([
            ("rate", opt(self.rate.as_ref(), Rate::value)),
            ("year_round", opt(self.service_all_year, V::Bool)),
            ("rofr_clause", clause(&self.rofr_clause)),
            ("window", opt(self.window.as_ref(), Notice::value)),
            ("rollover", clause(&self.rollover)),
            ("minimum_bill", clause(&self.minimum_bill)),
            ("minimum_take", clause(&self.minimum_take)),
            (
                "segments",
                if self.path.is_empty() {
                    unknown()
                } else {
                    V::Array(self.path.iter().map(Directed::value).collect())
                },
            ),
        ])
    }
    /// The authority commits to the reported contract and service interval,
    /// including its exact path, before a consumer can attach these terms.
    pub fn commitment(&self, row: &IndexLine, schedule: &Schedule) -> Result<Digest> {
        self.grammar(JurisdictionalBasis::Part284)?;
        let (end, _) = row.terms.term()?;
        pin(&object([
            ("schema", text("fpline.capacity-agreement/1")),
            ("scope", row.detail.scope.value()),
            ("instrument", row.terms.value(end)),
            ("schedule", schedule.verify(&row.detail, &row.terms)?),
            ("terms", self.value()),
        ]))
    }
}
#[derive(Clone, Eq, PartialEq)]
pub struct Authority {
    pub(crate) terms: Agreement,
    pub(crate) fact: LegalView,
    pub(crate) restrictions: SourceRestrictions,
    commitment: Digest,
    admission: Digest,
    known: QueryCut,
}
impl Authority {
    pub fn bind(
        terms: Agreement,
        row: &IndexLine,
        schedule: &Schedule,
        legal: &LegalFact,
        admission: &FilingAdmission,
        known: &QueryCut,
        view: &ViewContext<'_>,
    ) -> Result<Self> {
        let commitment = terms.commitment(row, schedule)?;
        let (fact, material) = authorized(SourceRestrictions::from_legal(legal, view))?;
        let FilingRespondent::Cid(cid) = row.detail.scope.respondent() else {
            return Err(Error::Support);
        };
        let same_issuer = match fact.issuer() {
            Issuer::Transporter(owner) | Issuer::Operator(owner) => owner == cid,
            Issuer::ContractParties(parties) => parties.contains(cid),
            Issuer::Ferc => true,
            _ => false,
        };
        if !legal.verify_identity()
            || !same_issuer
            || fact.kind() != LegalKind::ContractTerm
            || fact.world() != row.detail.scope.world()
            || !fact.status().final_without_review()
            || !fact.conditions().is_empty()
            || !fact.refund_conditions().is_empty()
            || !fact
                .provenance()
                .sources
                .contains(&schedule.source.raw.sha256)
            || !fact
                .time()
                .effective()
                .contains_interval(row.terms.term()?.1)
            || !matches!(fact.payload(), LegalPayloadView::Right{subject,terms}
                if subject.as_str()==row.terms.contract.as_str() && *terms==commitment)
        {
            return Err(Error::Authority);
        }
        check_cut(&schedule.source.known, known)?;
        check_cut(known, &row.detail.known)?;
        let admitted = admission.fingerprint().map_err(|_| Error::Replay)?;
        if !admission
            .restrictions
            .rights
            .sources()
            .iter()
            .any(|r| r.source.as_bytes() == schedule.source.raw.sha256.as_bytes())
        {
            return Err(Error::Grant);
        }
        if admission.sequence > known.sequence()
            || known.at() > view.viewer.at()
            || !admission.available_to_decider.available_by(known.at())
            || !fact.time().publication_time().available_by(known.at())
            || !fact
                .time()
                .record_time()
                .supported()
                .available_by(known.at())
        {
            return Err(Error::Future);
        }
        let restrictions = material
            .join(&admission.restrictions)
            .map_err(|_| Error::Grant)?;
        access(fact.world(), &restrictions, fact.id().digest(), view)?;
        Ok(Self {
            terms,
            fact,
            restrictions,
            commitment,
            admission: admitted,
            known: known.clone(),
        })
    }
}
#[derive(Clone, Default, Eq, PartialEq)]
pub struct Joins {
    pub tariff: Option<Schedule>,
    pub agreement: Option<Authority>,
    pub revenue: Option<Revenue313>,
}
pub(crate) struct Finding {
    pub(crate) value: V,
    pub(crate) eligible: Option<(Notice, ClauseId, LegalView)>,
    pub(crate) path: Vec<Directed>,
}
impl Joins {
    pub fn sources(&self) -> impl Iterator<Item = &Filed> {
        self.tariff.iter().map(|s| &s.source).chain(
            self.revenue
                .iter()
                .flat_map(|r| [&r.total, &r.negotiated, &r.discounted]),
        )
    }
    pub(crate) fn evaluate(&self, line: &IndexLine, end: CivilDate) -> Result<Finding> {
        let row = &line.terms;
        let tariff = self
            .tariff
            .as_ref()
            .map(|s| s.verify(&line.detail, row))
            .transpose()?;
        let revenue = self
            .revenue
            .as_ref()
            .map(|s| s.shares(&line.detail))
            .transpose()?;
        let mut rate = if row.negotiated == Some(true) {
            object([
                ("kind", text("negotiated")),
                ("formula", unknown()),
                ("legal_proposition", unknown()),
                ("value", unknown()),
                ("value_evidence", text("Assumed")),
                ("flag_ff", text(line.detail.id().as_str())),
            ])
        } else {
            unknown()
        };
        let mut rofr = unknown();
        let mut eligible = None;
        let mut path = Vec::new();
        let mut agreement = unknown();
        if let Some(authority) = &self.agreement {
            let a = &authority.terms;
            check_cut(&authority.known, &line.detail.known)?;
            let schedule = self.tariff.as_ref().ok_or(Error::Authority)?;
            if authority.commitment != a.commitment(line, schedule)? {
                return Err(Error::Authority);
            }
            if let Some(r) = &a.rate {
                if row
                    .negotiated
                    .is_some_and(|flag| flag != matches!(r, Rate::Negotiated { .. }))
                {
                    return Err(Error::Support);
                }
                rate = r.value()
            }
            path = a.path.clone();
            agreement = object([
                ("lf", text(authority.fact.id())),
                ("admission", text(authority.admission)),
                ("known", cut_value(&authority.known)),
                ("terms", a.value()),
            ]);
            if let (Some(c), Some(r), Some(annual)) = (&a.rofr_clause, &a.rate, a.service_all_year)
            {
                let anniversary = add_months(row.start, 12)?;
                let qualifies = if annual {
                    end >= anniversary && matches!(r, Rate::Maximum { .. })
                } else {
                    end > anniversary
                };
                if qualifies {
                    let window = a.window.as_ref().ok_or(Error::Orphan)?;
                    if window.opens < row.start
                        || window.opens >= window.closes_exclusive
                        || window.closes_exclusive > end
                    {
                        return Err(Error::Orphan);
                    }
                    eligible = Some((window.clone(), c.clone(), authority.fact.clone()));
                }
                rofr = object([
                    ("eligible", V::Bool(qualifies)),
                    ("clause", text(c.as_str())),
                    (
                        "notice_window",
                        opt(eligible.as_ref(), |(window, _, _)| window.value()),
                    ),
                ])
            }
        }
        let value = object([
            ("schedule", tariff.unwrap_or_else(unknown)),
            ("page313", revenue.unwrap_or_else(unknown)),
            ("agreement", agreement),
            ("rate_basis", rate),
            ("rofr", rofr),
        ]);
        Ok(Finding {
            value,
            eligible,
            path,
        })
    }
}
