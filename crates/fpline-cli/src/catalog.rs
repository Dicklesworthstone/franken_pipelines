use fpline_verbs::StackSnapshot as Snapshot;
use fpline_verbs::wire::{JsonValue, json};
use fpline_verbs::Registry;
use fpline_verbs::{Argument, ArgumentKind, CommandBinding, InputContract, OutputSchema, SurfaceCatalog};
use std::collections::BTreeMap;

const VERBS: &str = include_str!("../catalog/verbs.toml");
const REFUSALS: &str = "registry = \"refusals\"\nschema_version = 1\nepoch = 1\nrefusals = []\n";
const SCHEMA: &[u8] = include_bytes!("../catalog/stack-show.schema.json");
pub const VERB: &str = "stack.show";

pub type Handler = fn(&Snapshot, Option<&str>) -> Option<BTreeMap<String, JsonValue>>;

pub fn build(snapshot: &Snapshot) -> Result<SurfaceCatalog<Handler>, Box<dyn std::error::Error>> {
    let verbs = Registry::load("offline-verbs.toml", VERBS)?;
    let refusals = Registry::load("offline-refusals.toml", REFUSALS)?;
    let binding = CommandBinding {
        verb_id: VERB.into(),
        handler_id: "stack_show".into(),
        description: "Inspect foundation policy pins from the binary's public build-time snapshot.".into(),
        input: InputContract {
            id: "urn:fpline:stack.show:input:1".into(),
            arguments: vec![Argument {
                name: "row".into(),
                kind: ArgumentKind::StringEnum(snapshot.ids()),
                description: "Foundation row ID. Omit to list all public rows.".into(),
                unit: None, basis: None, required: false, position: None,
            }],
        },
        workflow_ref: false,
        prepare_stage: None,
    };
    let output = OutputSchema {
        id: "urn:fpline:stack.show:output:1".into(),
        document: json::parse(SCHEMA)?,
    };
    let handlers = BTreeMap::from([("stack_show".into(), Snapshot::show as Handler)]);
    Ok(SurfaceCatalog::new(&verbs, &refusals, vec![binding], handlers, vec![output])?)
}
