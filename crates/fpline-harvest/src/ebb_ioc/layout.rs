use super::*;

macro_rules! fields {
    ($($variant:ident => $name:literal),+ $(,)?) => {
        #[derive(Clone,Copy,Debug,Eq,Ord,PartialEq,PartialOrd)]
        pub enum Column { $($variant,)+ }
        impl Column {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];
            pub const fn name(self)->&'static str {
                match self {$(Self::$variant => $name,)+}
            }
        }
    };
}
fields! {
    Pipeline=>"pipeline_name", Cid=>"cid", Filed=>"report_date", Revision=>"revision",
    Quarter=>"quarter_as_of", Unit=>"mdq_unit", StorageUnit=>"msq_unit", Contact=>"contact",
    Footnotes=>"footnote_refs", Shipper=>"shipper_name", ShipperId=>"shipper_id",
    Affiliate=>"affiliate_flag", Schedule=>"rate_schedule", Contract=>"contract_id",
    Effective=>"effective_date", Expiration=>"expiration_date", EvergreenDays=>"evergreen_days",
    Negotiated=>"negotiated_flag", Mdq=>"mdq_raw", Msq=>"msq_raw", Agent=>"agent_name",
    AgentAffiliate=>"agent_affiliate_flag", PointType=>"point_type", Point=>"point_name",
    Qualifier=>"point_qualifier", Location=>"location_code", Zone=>"zone_name",
    Receipt=>"receipt_points", Delivery=>"delivery_points", NoteId=>"footnote_id", Note=>"footnote",
}
use Column::*;

impl Column {
    /// Only fields with a closed grammar may appear as structured scalars.
    /// Other source strings stay in the data-only untrusted text record.
    pub const fn free_text(self) -> bool {
        matches!(
            self,
            Pipeline
                | Contact
                | Shipper
                | Agent
                | Point
                | Zone
                | Note
                | Receipt
                | Delivery
                | Footnotes
        )
    }
}
pub(super) const HEADER: &[Column] = &[
    Pipeline,
    Cid,
    Filed,
    Revision,
    Quarter,
    Unit,
    StorageUnit,
    Contact,
    Footnotes,
];
pub(super) const DETAIL: &[Column] = &[
    Shipper,
    ShipperId,
    Affiliate,
    Schedule,
    Contract,
    Effective,
    Expiration,
    EvergreenDays,
    Negotiated,
    Mdq,
    Msq,
    Footnotes,
];
pub(super) const AGENT: &[Column] = &[Agent, AgentAffiliate, Footnotes];
pub(super) const POINT: &[Column] = &[
    PointType, Point, Qualifier, Location, Zone, Mdq, Msq, Footnotes,
];
pub(super) const NOTE: &[Column] = &[NoteId, Note];

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Delimiter {
    Tab,
    Comma,
    Pipe,
}
impl Delimiter {
    pub(super) const fn byte(self) -> u8 {
        match self {
            Self::Tab => b'\t',
            Self::Comma => b',',
            Self::Pipe => b'|',
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Layout {
    Form549B,
    Flat(FlatMap),
}

/// A host export has a registered column map. A changed heading never gets
/// guessed by normalizing punctuation or accepting a positional fallback.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FlatMap {
    pub(super) version: ScopeId,
    pub(super) delimiter: Delimiter,
    columns: BTreeMap<String, Column>,
    required: BTreeSet<Column>,
}
const KEY_FIELDS: &[Column] = &[
    Cid, Quarter, Contract, Schedule, Shipper, Effective, Expiration, Mdq, Unit,
];
impl FlatMap {
    pub fn new(
        version: &str,
        delimiter: Delimiter,
        fields: &[(&str, Column)],
        extra_required: &[Column],
    ) -> Result<Self> {
        let mut columns = BTreeMap::new();
        let mut unique = BTreeSet::new();
        for &(key, column) in fields {
            if key.is_empty()
                || key.len() > 80
                || key.trim() != key
                || key.contains(['\n', '\r', '\t', '"', ',', '|'])
                || columns.insert(key.to_owned(), column).is_some()
                || !unique.insert(column)
            {
                return Err(Error::Drift);
            }
        }
        let required: BTreeSet<_> = KEY_FIELDS.iter().chain(extra_required).copied().collect();
        if !required.is_subset(&unique) {
            return Err(Error::Drift);
        }
        Ok(Self {
            version: ScopeId::parse(version).map_err(|_| Error::Drift)?,
            delimiter,
            columns,
            required,
        })
    }
    /// Explicit schema mirrors. An owner must pin a different map if the
    /// cleared publisher's actual headings do not agree with these maps.
    pub fn tc_plus(delimiter: Delimiter) -> Result<Self> {
        Self::new(
            "tc-plus-ioc-v1",
            delimiter,
            &[
                ("Pipeline CID", Cid),
                ("Quarter As Of", Quarter),
                ("Shipper Name", Shipper),
                ("Shipper ID", ShipperId),
                ("Affiliate", Affiliate),
                ("Rate Schedule", Schedule),
                ("Contract Number", Contract),
                ("Effective Date", Effective),
                ("Expiration Date", Expiration),
                ("MDQ", Mdq),
                ("MDQ Unit", Unit),
                ("MSQ", Msq),
                ("MSQ Unit", StorageUnit),
                ("Negotiated", Negotiated),
                ("Agent Name", Agent),
                ("Receipt Points", Receipt),
                ("Delivery Points", Delivery),
                ("Footnote", Note),
            ],
            &[],
        )
    }
    pub fn northern(delimiter: Delimiter) -> Result<Self> {
        Self::new(
            "northern-ioc-v1",
            delimiter,
            &[
                ("CID", Cid),
                ("Quarter", Quarter),
                ("Shipper", Shipper),
                ("Shipper ID", ShipperId),
                ("Affiliate", Affiliate),
                ("Schedule", Schedule),
                ("Contract", Contract),
                ("Effective", Effective),
                ("Expiration", Expiration),
                ("Transportation MDQ", Mdq),
                ("Transportation Unit", Unit),
                ("Storage MDQ", Msq),
                ("Storage Unit", StorageUnit),
                ("Negotiated Rate", Negotiated),
                ("Asset Manager", Agent),
                ("Receipt", Receipt),
                ("Delivery", Delivery),
                ("Notes", Note),
            ],
            &[],
        )
    }
    pub(super) fn bind(&self, head: &[String]) -> Result<Vec<Column>> {
        let mut seen = BTreeSet::new();
        let mut out = Vec::with_capacity(head.len());
        for key in head {
            let col = *self.columns.get(key).ok_or(Error::Drift)?;
            if !seen.insert(col) {
                return Err(Error::Drift);
            }
            out.push(col);
        }
        if !self.required.is_subset(&seen) {
            return Err(Error::Drift);
        }
        Ok(out)
    }
}

impl Layout {
    pub fn fingerprint(&self) -> Result<Digest> {
        let Self::Flat(map) = self else {
            return Ok(hash(b"ferc.form-549b.2022-05/hdapf.1"));
        };
        let fields = map
            .columns
            .iter()
            .map(|(k, v)| (k.clone(), V::string(v.name())))
            .collect();
        let required = map.required.iter().map(|v| V::string(v.name())).collect();
        Ok(hash(&encoded(&object([
            ("map", V::string(map.version.as_str())),
            ("delimiter", V::unsigned(map.delimiter.byte().into())),
            ("columns", V::Object(fields)),
            ("required", V::Array(required)),
        ]))?))
    }
}

impl Layout {
    /// Canonical column order is the registered field order. Reordering
    /// optional fields does not change the schema. Unknown headers do.
    pub fn structure(&self) -> crate::vintage::SchemaStructure {
        let mut columns = Vec::new();
        match self {
            Self::Form549B => {
                for (kind, fields) in [
                    ("H", HEADER),
                    ("D", DETAIL),
                    ("A", AGENT),
                    ("P", POINT),
                    ("F", NOTE),
                ] {
                    for column in fields {
                        columns.push((format!("{kind}.{}", column.name()), ty(*column).to_string()))
                    }
                }
            }
            Self::Flat(map) => {
                for (heading, column) in &map.columns {
                    columns.push((
                        heading.clone(),
                        format!("{}.{}", column.name(), ty(*column)),
                    ))
                }
            }
        }
        crate::vintage::SchemaStructure::Tabular { columns }
    }

    /// A failed decode has a separate fingerprint from an admitted
    /// structure, including on a malformed row after a correct heading.
    /// No source strings leave the quarantine under a log label.
    pub fn assess<'a>(
        &self,
        bytes: &'a [u8],
        scope: &IndexScope,
        at: Instant,
    ) -> Result<(crate::vintage::SchemaFingerprint, Result<Index<'a>>)> {
        let parsed = match super::route::check_body(bytes) {
            Ok(()) => parse(bytes, scope, self),
            Err(Error::Drift) => Err(Error::Drift),
            Err(other) => return Err(other),
        };
        let quarantined = parsed.is_err();
        let structure_hash = if quarantined {
            hash(&encoded(&object([
                ("domain", V::string("fpline.ebb.ioc.quarantine/1")),
                ("layout", V::string(self.fingerprint()?.to_hex())),
                ("sample", V::string(sha(bytes)?.to_hex())),
            ]))?)
        } else {
            self.structure()
                .structure_hash()
                .map_err(|_| Error::Drift)?
        };
        let observation = crate::vintage::SchemaFingerprint {
            source_key: SOURCE.to_owned(),
            structure_hash,
            first_seen: at,
            last_seen: at,
            quarantined,
            revalidation_golden_digest: None,
        };
        Ok((observation, parsed))
    }
}
fn ty(column: Column) -> &'static str {
    match column {
        Filed | Quarter | Effective | Expiration => "civil-date",
        Mdq | Msq => "quantity-token",
        Affiliate | AgentAffiliate | Negotiated => "indicator",
        _ if column.free_text() => "untrusted-text",
        _ => "token",
    }
}
