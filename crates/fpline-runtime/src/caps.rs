//! Compile-time capability rows and region capability specs (§39.9, BD-022).
//!
//! `CapSet<SPAWN, TIME, RANDOM, IO, REMOTE>` narrows monotonically through
//! `asupersync::cx::cap::SubsetOf`. Widening is rejected at compile time.

use asupersync::cx::Cx;
use asupersync::cx::cap::{CapSet, SubsetOf};
use fpline_core::determinism::{ClassifiedOutput, OutputClass};
use std::fmt;

/// `<0,1,0,1,0>` — TIME only as journaled `TimeEvidence`, plus storage IO.
pub type LedgerWriterCaps = CapSet<false, true, false, true, false>;
/// `<0,1,0,1,0>` — Cross-context commit combiner; journals its time.
pub type CombinerCaps = CapSet<false, true, false, true, false>;
/// `<0,0,0,1,0>` — Stage -> verify -> root-last CAS publish.
pub type ObjectStoreCaps = CapSet<false, false, false, true, false>;
/// `<1,0,0,1,0>` — fsqlite / segment-fallback projectors.
pub type ProjectionCaps = CapSet<true, false, false, true, false>;
/// `<0,1,0,1,1>` — Sole REMOTE-capable region; politeness-governed harvest.
pub type HarvestCaps = CapSet<false, true, false, true, true>;
/// `<0,0,0,0,0>` — Pure deterministic identities, screens and posting laws.
pub type LawCaps = CapSet<false, false, false, false, false>;
/// `<0,0,0,0,0>` — Engine runs receive explicit seed, `now` and `Checkpoint`.
pub type EngineRunCaps = CapSet<false, false, false, false, false>;
/// `<0,1,0,1,0>` — FA bridge and simworker subprocess wrappers.
pub type SubprocessBridgeCaps = CapSet<false, true, false, true, false>;
/// `<0,0,0,1,0>` — Lexical search subprocess region (`fsfs`).
pub type SearchCaps = CapSet<false, false, false, true, false>;
/// `<1,0,0,1,0>` — Episode host under virtual clock only.
pub type EpisodeHostCaps = CapSet<true, false, false, true, false>;
/// `<0,1,0,0,0>` — Prepares `EFFECT-*` documents; never actuates.
pub type EffectCaps = CapSet<false, true, false, false, false>;
/// `<1,1,1,1,0>` — CLI/doctor/MCP/TUI service operations; `fplined`'s sole RANDOM region.
pub type OperationsCaps = CapSet<true, true, true, true, false>;

/// Exact capability flags in §39.9 order: `[SPAWN, TIME, RANDOM, IO, REMOTE]`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub struct CapabilityRow {
    pub spawn: bool,
    pub time: bool,
    pub random: bool,
    pub io: bool,
    pub remote: bool,
}

impl CapabilityRow {
    pub const fn new(spawn: bool, time: bool, random: bool, io: bool, remote: bool) -> Self {
        Self {
            spawn,
            time,
            random,
            io,
            remote,
        }
    }

    pub const fn has(self, cap: CapabilityKind) -> bool {
        match cap {
            CapabilityKind::Spawn => self.spawn,
            CapabilityKind::Time => self.time,
            CapabilityKind::Random => self.random,
            CapabilityKind::Io => self.io,
            CapabilityKind::Remote => self.remote,
        }
    }

    pub const fn is_subset_of(self, superset: Self) -> bool {
        (!self.spawn || superset.spawn)
            && (!self.time || superset.time)
            && (!self.random || superset.random)
            && (!self.io || superset.io)
            && (!self.remote || superset.remote)
    }

    pub const fn require(self, region: RegionKind, cap: CapabilityKind) -> Result<(), CapabilityDenied> {
        if self.has(cap) {
            Ok(())
        } else {
            Err(CapabilityDenied { region, capability: cap })
        }
    }
}

impl ClassifiedOutput for CapabilityRow {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Individual runtime capability bit.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum CapabilityKind {
    Spawn,
    Time,
    Random,
    Io,
    Remote,
}

impl CapabilityKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Spawn => "SPAWN",
            Self::Time => "TIME",
            Self::Random => "RANDOM",
            Self::Io => "IO",
            Self::Remote => "REMOTE",
        }
    }
}

/// Typed runtime denial when a region requests a capability absent from its §39.9 row.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CapabilityDenied {
    pub region: RegionKind,
    pub capability: CapabilityKind,
}

impl fmt::Display for CapabilityDenied {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "region {} denied capability {}",
            self.region.name(),
            self.capability.as_str()
        )
    }
}

impl std::error::Error for CapabilityDenied {}

impl ClassifiedOutput for CapabilityDenied {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// All §39.9 leaf and supervisor regions inside `fplined`.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash)]
pub enum RegionKind {
    Node,
    Storage,
    Authority,
    LedgerWriter,
    Combiner,
    ObjectStore,
    Projection,
    Harvest,
    Law,
    EngineRun,
    FaBridge,
    SimWorker,
    Search,
    EpisodeHost,
    Effect,
    Operations,
}

impl RegionKind {
    pub const ALL_LEAVES: [Self; 13] = [
        Self::LedgerWriter,
        Self::Combiner,
        Self::ObjectStore,
        Self::Projection,
        Self::Harvest,
        Self::Law,
        Self::EngineRun,
        Self::FaBridge,
        Self::SimWorker,
        Self::Search,
        Self::EpisodeHost,
        Self::Effect,
        Self::Operations,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Node => "NodeRegion",
            Self::Storage => "StorageRegion",
            Self::Authority => "AuthorityRegion",
            Self::LedgerWriter => "LedgerWriterRegion",
            Self::Combiner => "CombinerRegion",
            Self::ObjectStore => "ObjectStoreRegion",
            Self::Projection => "ProjectionRegion",
            Self::Harvest => "HarvestRegion",
            Self::Law => "LawRegion",
            Self::EngineRun => "EngineRunRegion",
            Self::FaBridge => "FaBridgeRegion",
            Self::SimWorker => "SimWorkerRegion",
            Self::Search => "SearchRegion",
            Self::EpisodeHost => "EpisodeHostRegion",
            Self::Effect => "EffectRegion",
            Self::Operations => "OperationsRegion",
        }
    }

    /// Exact §39.9 capability row for leaf regions; supervisor regions carry no direct leaf grants.
    pub const fn capability_row(self) -> CapabilityRow {
        match self {
            Self::Node | Self::Storage | Self::Authority => {
                CapabilityRow::new(true, false, false, false, false)
            }
            Self::LedgerWriter | Self::Combiner | Self::FaBridge | Self::SimWorker => {
                CapabilityRow::new(false, true, false, true, false)
            }
            Self::ObjectStore | Self::Search => {
                CapabilityRow::new(false, false, false, true, false)
            }
            Self::Projection | Self::EpisodeHost => {
                CapabilityRow::new(true, false, false, true, false)
            }
            Self::Harvest => CapabilityRow::new(false, true, false, true, true),
            Self::Law | Self::EngineRun => CapabilityRow::new(false, false, false, false, false),
            Self::Effect => CapabilityRow::new(false, true, false, false, false),
            Self::Operations => CapabilityRow::new(true, true, true, true, false),
        }
    }

    pub const fn require(self, cap: CapabilityKind) -> Result<(), CapabilityDenied> {
        self.capability_row().require(self, cap)
    }
}

impl ClassifiedOutput for RegionKind {
    const OUTPUT_CLASS: OutputClass = OutputClass::Exact;
}

/// Compile-time monotone narrowing of an `asupersync::Cx` into a target region capability set.
///
/// Attempting to widen a restricted `Cx` fails compilation via `SubsetOf`.
pub fn narrow_cx<Target, Source>(cx: &Cx<Source>) -> Cx<Target>
where
    Target: SubsetOf<Source>,
{
    cx.restrict::<Target>()
}

/// Narrow a full root `Cx` into each §39.9 region capability context.
pub fn law_cx(root: &Cx) -> Cx<LawCaps> {
    narrow_cx::<LawCaps, _>(root)
}

pub fn ledger_writer_cx(root: &Cx) -> Cx<LedgerWriterCaps> {
    narrow_cx::<LedgerWriterCaps, _>(root)
}

pub fn combiner_cx(root: &Cx) -> Cx<CombinerCaps> {
    narrow_cx::<CombinerCaps, _>(root)
}

pub fn object_store_cx(root: &Cx) -> Cx<ObjectStoreCaps> {
    narrow_cx::<ObjectStoreCaps, _>(root)
}

pub fn projection_cx(root: &Cx) -> Cx<ProjectionCaps> {
    narrow_cx::<ProjectionCaps, _>(root)
}

pub fn harvest_cx(root: &Cx) -> Cx<HarvestCaps> {
    narrow_cx::<HarvestCaps, _>(root)
}

pub fn operations_cx(root: &Cx) -> Cx<OperationsCaps> {
    narrow_cx::<OperationsCaps, _>(root)
}

pub fn effect_cx(root: &Cx) -> Cx<EffectCaps> {
    narrow_cx::<EffectCaps, _>(root)
}
