//! One bounded argument contract feeds both CLI and JSON input surfaces.
use super::{SurfaceError, checked_text, object};
use fpline_envelope::{JsonValue, json};
use std::collections::{BTreeMap, BTreeSet};

/// Deliberately closed schema profile. Numbers retain their JSON token; domain
/// units, date semantics and normalization still belong to the owning handler.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ArgumentKind {
    String,
    Boolean,
    Number,
    StringEnum(Vec<String>),
    Object,
    Array,
}

impl ArgumentKind {
    fn type_name(&self) -> &'static str {
        match self {
            Self::String | Self::StringEnum(_) => "string",
            Self::Boolean => "boolean",
            Self::Number => "number",
            Self::Object => "object",
            Self::Array => "array",
        }
    }

    fn accepts(&self, value: &JsonValue) -> bool {
        match (self, value) {
            (Self::String, JsonValue::String(_))
            | (Self::Boolean, JsonValue::Bool(_))
            | (Self::Number, JsonValue::Number(_))
            | (Self::Object, JsonValue::Object(_))
            | (Self::Array, JsonValue::Array(_)) => true,
            (Self::StringEnum(values), JsonValue::String(value)) => values.contains(value),
            _ => false,
        }
    }

    fn parse(&self, text: &str) -> Result<JsonValue, SurfaceError> {
        let value = match self {
            Self::String | Self::StringEnum(_) => JsonValue::string(text),
            _ => json::parse(text.as_bytes()).map_err(|_| SurfaceError::InvalidArgument)?,
        };
        if !self.accepts(&value) {
            return Err(SurfaceError::InvalidArgument);
        }
        Ok(value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Argument {
    /// JSON property name. The CLI spelling replaces underscores with hyphens.
    pub name: String,
    pub kind: ArgumentKind,
    pub required: bool,
    /// Zero-based positional index, or None for a named long option.
    pub position: Option<usize>,
    pub description: String,
    pub unit: Option<String>,
    pub basis: Option<String>,
}

impl Argument {
    pub(super) fn shared(name: &str, kind: ArgumentKind, required: bool, why: &str) -> Self {
        Self {
            name: name.into(), kind, required, position: None,
            description: why.into(), unit: None, basis: None,
        }
    }

    pub(super) fn option(&self) -> String {
        format!("--{}", self.name.replace('_', "-"))
    }

    fn schema(&self) -> JsonValue {
        let mut fields = BTreeMap::from([
            ("type".into(), JsonValue::string(self.kind.type_name())),
            ("description".into(), JsonValue::string(&self.description)),
        ]);
        if let ArgumentKind::StringEnum(values) = &self.kind {
            fields.insert("enum".into(), JsonValue::Array(values.iter().map(JsonValue::string).collect()));
        }
        if let Some(unit) = &self.unit {
            fields.insert("x-fpline-unit".into(), JsonValue::string(unit));
        }
        if let Some(basis) = &self.basis {
            fields.insert("x-fpline-basis".into(), JsonValue::string(basis));
        }
        fields.insert("x-fpline-cli".into(), match self.position {
            Some(position) => object([("position", JsonValue::unsigned(position as u64))]),
            None => object([("option", JsonValue::string(self.option()))]),
        });
        JsonValue::Object(fields)
    }
}

/// Typed schema source; the generated JSON Schema and the parser use precisely
/// these fields. This does not purport to interpret arbitrary JSON Schema.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InputContract {
    pub id: String,
    pub arguments: Vec<Argument>,
}

// A retained fact already identifies its cell. Keep the six required series
// selectors for supplied bundles, and never mix either source of evidence.
const VINTAGE_SERIES: &[&str] = &["source_key", "respondent_id", "schedule", "concept_or_line", "period_key", "as_of"];
const VINTAGE_RETAINED: &[&str] = &["fact_id", "anchor"];

impl InputContract {
    fn vintage_branches(&self) -> Option<[(&'static [&'static str], Vec<&str>); 2]> {
        if self.id != "urn:fpline:survey.vintage.get:input:1" || self.argument("fact_id").is_none() {
            return None;
        }
        let names = self.arguments.iter().map(|arg| arg.name.as_str());
        Some([
            (VINTAGE_SERIES, names.clone().filter(|k| !matches!(*k, "fact_id" | "cut_unix_secs")).collect()),
            (VINTAGE_RETAINED, names.filter(|k| matches!(*k, "fact_id" | "anchor" | "cut_unix_secs")).collect()),
        ])
    }

    pub(super) fn normalize(&mut self) -> Result<(), SurfaceError> {
        if !checked_text(&self.id) || self.arguments.len() > 64 {
            return Err(SurfaceError::InvalidBinding);
        }
        self.arguments.sort_by(|a, b| a.name.cmp(&b.name));
        let mut names = BTreeSet::new();
        let mut positions = BTreeMap::new();
        for arg in &mut self.arguments {
            if !super::identifier(&arg.name) || !names.insert(arg.name.clone())
                || !checked_text(&arg.description)
                || arg.unit.as_ref().is_some_and(|v| !checked_text(v))
                || arg.basis.as_ref().is_some_and(|v| !checked_text(v))
            {
                return Err(SurfaceError::InvalidBinding);
            }
            if let ArgumentKind::StringEnum(values) = &mut arg.kind {
                if values.is_empty() || values.len() > 256
                    || values.iter().any(|v| !checked_text(v))
                {
                    return Err(SurfaceError::InvalidBinding);
                }
                values.sort();
                if values.windows(2).any(|pair| pair[0] == pair[1]) {
                    return Err(SurfaceError::InvalidBinding);
                }
            }
            if let Some(index) = arg.position
                && positions.insert(index, arg.required).is_some()
            {
                return Err(SurfaceError::InvalidBinding);
            }
        }
        let mut optional = false;
        for (expected, (index, required)) in positions.into_iter().enumerate() {
            if index != expected || optional && required {
                return Err(SurfaceError::InvalidBinding);
            }
            optional |= !required;
        }
        Ok(())
    }

    pub(super) fn schema(&self) -> JsonValue {
        let mut schema = BTreeMap::from([
            ("$schema".into(), JsonValue::string("https://json-schema.org/draft/2020-12/schema")),
            ("$id".into(), JsonValue::string(&self.id)),
            ("type".into(), JsonValue::string("object")),
            ("additionalProperties".into(), JsonValue::Bool(false)),
            ("properties".into(), JsonValue::Object(self.arguments.iter()
                .map(|arg| (arg.name.clone(), arg.schema())).collect())),
            ("required".into(), JsonValue::Array(self.arguments.iter().filter(|arg| arg.required)
                .map(|arg| JsonValue::string(&arg.name)).collect())),
        ]);
        if let Some(branches) = self.vintage_branches() {
            let strings = |names: &[&str]| JsonValue::Array(names.iter().map(|s| JsonValue::string(*s)).collect());
            schema.insert("oneOf".into(), JsonValue::Array(branches.into_iter().map(|(required, allowed)| {
                JsonValue::Object(BTreeMap::from([
                    ("required".into(), strings(required)),
                    ("propertyNames".into(), JsonValue::Object(BTreeMap::from([("enum".into(), strings(&allowed))]))),
                ]))
            }).collect()));
        }
        // JSON callers must supply the same positional prefix that argv can
        // express, even when every trailing position is optional.
        let positions: BTreeMap<_, _> = self.arguments.iter()
            .filter_map(|arg| arg.position.map(|index| (index, &arg.name))).collect();
        let mut prior = Vec::new();
        let mut dependencies = BTreeMap::new();
        for name in positions.into_values() {
            if !prior.is_empty() {
                dependencies.insert(name.clone(), JsonValue::Array(prior.clone()));
            }
            prior.push(JsonValue::string(name));
        }
        if !dependencies.is_empty() {
            schema.insert("dependentRequired".into(), JsonValue::Object(dependencies));
        }
        JsonValue::Object(schema)
    }

    pub(super) fn validate(&self, args: &BTreeMap<String, JsonValue>) -> Result<(), SurfaceError> {
        // Validate caller-constructed values before any recursive clone.
        json::encode_object(args).map_err(|_| SurfaceError::Limit)?;
        if args.keys().any(|name| self.argument(name).is_none()) {
            return Err(SurfaceError::UnknownArgument);
        }
        if let Some([series, retained]) = self.vintage_branches() {
            let (required, allowed) = if args.contains_key("fact_id") { retained } else { series };
            if args.keys().any(|key| !allowed.contains(&key.as_str())) {
                return Err(SurfaceError::InvalidArgument);
            }
            if required.iter().any(|key| !args.contains_key(*key)) {
                return Err(SurfaceError::MissingArgument);
            }
        }
        for arg in &self.arguments {
            match args.get(&arg.name) {
                Some(value) if !arg.kind.accepts(value) => return Err(SurfaceError::InvalidArgument),
                None if arg.required => return Err(SurfaceError::MissingArgument),
                _ => {},
            }
        }
        let positions: BTreeMap<_, _> = self.arguments.iter()
            .filter_map(|arg| arg.position.map(|index| (index, args.contains_key(&arg.name)))).collect();
        let mut omitted = false;
        for present in positions.into_values() {
            if present && omitted { return Err(SurfaceError::MissingArgument); }
            omitted |= !present;
        }
        Ok(())
    }

    fn argument(&self, name: &str) -> Option<&Argument> {
        self.arguments.binary_search_by(|arg| arg.name.as_str().cmp(name))
            .ok().map(|index| &self.arguments[index])
    }

    pub(super) fn parse(&self, argv: &[String]) -> Result<BTreeMap<String, JsonValue>, SurfaceError> {
        let mut args = BTreeMap::new();
        let mut positional = 0;
        let positions: BTreeMap<_, _> = self.arguments.iter()
            .filter_map(|arg| arg.position.map(|index| (index, arg))).collect();
        let mut options = true;
        let mut tokens = argv.iter();
        while let Some(token) = tokens.next() {
            if options && token == "--" {
                options = false;
                continue;
            }
            let (arg, value) = if options && token.starts_with("--") {
                let (name, explicit) = token[2..].split_once('=')
                    .map_or((&token[2..], None), |(name, value)| (name, Some(value)));
                // Underscore aliases would create more than one CLI spelling.
                if name.contains('_') {
                    return Err(SurfaceError::UnknownArgument);
                }
                let arg = self.argument(&name.replace('-', "_"))
                    .filter(|arg| arg.position.is_none()).ok_or(SurfaceError::UnknownArgument)?;
                let value = match (&arg.kind, explicit) {
                    (ArgumentKind::Boolean, None) => JsonValue::Bool(true),
                    (_, Some(value)) => arg.kind.parse(value)?,
                    (_, None) => {
                        let next = tokens.next().filter(|next| !next.starts_with("--"))
                            .ok_or(SurfaceError::MissingArgument)?;
                        arg.kind.parse(next)?
                    },
                };
                (arg, value)
            } else {
                let arg = positions.get(&positional).ok_or(SurfaceError::UnknownArgument)?;
                positional += 1;
                (*arg, arg.kind.parse(token)?)
            };
            if args.insert(arg.name.clone(), value).is_some() {
                return Err(SurfaceError::DuplicateArgument);
            }
        }
        self.validate(&args)?;
        Ok(args)
    }

    pub(super) fn render(&self, args: &BTreeMap<String, JsonValue>) -> Result<Vec<String>, SurfaceError> {
        self.validate(args)?;
        let mut options = Vec::new();
        let mut positions = BTreeMap::new();
        for arg in &self.arguments {
            let Some(value) = args.get(&arg.name) else { continue; };
            let text = match value {
                JsonValue::String(text) => text.clone(),
                _ => String::from_utf8(json::encode(value).map_err(|_| SurfaceError::Limit)?)
                    .map_err(|_| SurfaceError::InvalidArgument)?,
            };
            if text.contains('\0') { return Err(SurfaceError::InvalidArgument); }
            if let Some(index) = arg.position {
                positions.insert(index, text);
            } else {
                // Equals is unambiguous even for a string starting with '--'.
                options.push(format!("{}={text}", arg.option()));
            }
        }
        if !positions.is_empty() {
            options.push("--".into());
            options.extend(positions.into_values());
        }
        Ok(options)
    }
}
