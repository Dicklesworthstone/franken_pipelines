use crate::{
    EnvelopeError, JsonValue, Mode, anchored, array, integer, no_fields, object,
    optional_text, optional_value, take, text, token,
};
use fpline_registry::{Idempotency, VerbClass, VerbRow, WorldId};
use std::{collections::BTreeMap, fmt};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Disposition { ReadOrCompute, CallerSubmit, HumanReview, AwaitOutcome, Terminal }
impl Disposition {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReadOrCompute => "read_or_compute",
            Self::CallerSubmit => "caller_submit",
            Self::HumanReview => "human_review",
            Self::AwaitOutcome => "await_outcome",
            Self::Terminal => "terminal",
        }
    }
    fn parse(value: &str) -> Result<Self, EnvelopeError> {
        match value {
            "read_or_compute" => Ok(Self::ReadOrCompute),
            "caller_submit" => Ok(Self::CallerSubmit),
            "human_review" => Ok(Self::HumanReview),
            "await_outcome" => Ok(Self::AwaitOutcome),
            "terminal" => Ok(Self::Terminal),
            _ => Err(EnvelopeError::InvalidAction("disposition".into())),
        }
    }
    fn callable(self) -> bool { !matches!(self, Self::AwaitOutcome | Self::Terminal) }
}
fn segment(value: &str) -> Result<(), EnvelopeError> {
    if value.is_empty() || value.len() > 256
        || !value.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    {
        Err(EnvelopeError::InvalidAction("noncanonical key component".into()))
    } else { Ok(()) }
}
pub(crate) fn verb_name(value: &str) -> Result<(), EnvelopeError> {
    if value.len() > 256 || !value.contains('.') || value.split('.').any(|part| {
        part.is_empty() || !part.as_bytes()[0].is_ascii_lowercase()
            || !part.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }) {
        Err(EnvelopeError::InvalidAction("verb_id".into()))
    } else { Ok(()) }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct KeySpec {
    family: String, scope: String, subject: String, tcoord: String,
    generation: u64, supersede_key: Option<IdempotencyKey>,
}
impl KeySpec {
    pub fn new(family: impl Into<String>, scope: impl Into<String>, subject: impl Into<String>,
        tcoord: impl Into<String>, generation: u64) -> Result<Self, EnvelopeError>
    {
        let result=Self { family:family.into(),scope:scope.into(),subject:subject.into(),
            tcoord:tcoord.into(),generation,supersede_key:None };
        for value in [&result.family,&result.scope,&result.subject,&result.tcoord] { segment(value)?; }
        Ok(result)
    }
    pub fn superseding(mut self, previous: IdempotencyKey) -> Result<Self, EnvelopeError> {
        if previous.spec.family != self.family || previous.spec.scope != self.scope
            || previous.spec.subject != self.subject || previous.spec.tcoord != self.tcoord
            || previous.spec.generation >= self.generation
        {
            return Err(EnvelopeError::InvalidAction("supersede key coordinates or generation".into()));
        }
        self.supersede_key=Some(previous);
        Ok(self)
    }
    pub fn bind(&self, world: &WorldId) -> Result<IdempotencyKey, EnvelopeError> {
        if self.supersede_key.as_ref().is_some_and(|key| &key.world != world) {
            return Err(EnvelopeError::WorldMismatch);
        }
        let mut spec=self.clone();
        spec.supersede_key=None;
        Ok(IdempotencyKey { world:world.clone(),spec:Box::new(spec) })
    }
    pub fn family(&self) -> &str { &self.family }
    pub fn generation(&self) -> u64 { self.generation }
    pub fn supersede_key(&self) -> Option<&IdempotencyKey> { self.supersede_key.as_ref() }
    fn to_value(&self) -> JsonValue {
        let mut map=BTreeMap::from([
            ("family".into(),JsonValue::string(&self.family)),
            ("scope".into(),JsonValue::string(&self.scope)),
            ("subject".into(),JsonValue::string(&self.subject)),
            ("tcoord".into(),JsonValue::string(&self.tcoord)),
            ("gen".into(),JsonValue::unsigned(self.generation)),
        ]);
        if let Some(key)=&self.supersede_key {
            map.insert("supersede_key".into(),JsonValue::string(key.to_string()));
        }
        JsonValue::Object(map)
    }
    fn from_value(value: JsonValue) -> Result<Self,EnvelopeError> {
        let mut map=object(value,"key_spec")?;
        let family=text(take(&mut map,"family")?,"family")?;
        let scope=text(take(&mut map,"scope")?,"scope")?;
        let subject=text(take(&mut map,"subject")?,"subject")?;
        let tcoord=text(take(&mut map,"tcoord")?,"tcoord")?;
        let generation=integer(take(&mut map,"gen")?,"gen")?;
        let previous=optional_text(map.remove("supersede_key"),"supersede_key")?;
        no_fields(&map)?;
        let spec=Self::new(family,scope,subject,tcoord,generation)?;
        match previous {
            None=>Ok(spec),
            Some(key)=>spec.superseding(IdempotencyKey::parse(&key)?),
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IdempotencyKey { world: WorldId, spec: Box<KeySpec> }
impl IdempotencyKey {
    pub fn parse(value: &str) -> Result<Self,EnvelopeError> {
        if value.len()>2048 { return Err(EnvelopeError::Limit); }
        let parts:Vec<_>=value.split(':').collect();
        let ["fpline1",world,family,scope,subject,tcoord,generation]=parts.as_slice() else {
            return Err(EnvelopeError::InvalidAction("idempotency key grammar".into()));
        };
        let generation=generation.strip_prefix('g')
            .filter(|g| !g.is_empty() && (g.len()==1 || !g.starts_with('0')))
            .and_then(|g| g.parse::<u64>().ok())
            .ok_or_else(||EnvelopeError::InvalidAction("idempotency key generation".into()))?;
        let world=WorldId::parse(world).map_err(|_|EnvelopeError::InvalidAction("key world".into()))?;
        let result=KeySpec::new(*family,*scope,*subject,*tcoord,generation)?.bind(&world)?;
        if result.to_string()!=value {
            return Err(EnvelopeError::InvalidAction("noncanonical idempotency key".into()));
        }
        Ok(result)
    }
    pub fn world(&self)->&WorldId { &self.world }
    pub fn family(&self)->&str { &self.spec.family }
    pub fn scope(&self) -> &str { &self.spec.scope }
    pub fn subject(&self) -> &str { &self.spec.subject }
    pub fn time_coordinate(&self) -> &str { &self.spec.tcoord }
    pub fn generation(&self) -> u64 { self.spec.generation }

    /// §44.4. The identity owner supplies the slot at the applicable cut.
    /// A slot and the underlying respondent are never interchangeable keys.
    pub fn matches_filing_scope(&self, respondent: &str, slot: Option<&str>) -> bool {
        matches!(self.family(), "fc" | "pkt") && segment(respondent).is_ok()
            && !respondent.starts_with("SYS-")
            && slot.is_none_or(|s| s.starts_with("SYS-") && s.len() > 4)
            && self.scope() == slot.unwrap_or(respondent)
    }
}
impl fmt::Display for IdempotencyKey {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        write!(f,"fpline1:{}:{}:{}:{}:{}:g{}",self.world,self.spec.family,
            self.spec.scope,self.spec.subject,self.spec.tcoord,self.spec.generation)
    }
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub enum ActionKey { #[default] None, Spec(KeySpec), Bound(IdempotencyKey) }

/// Routing must come from the trusted surface registry, never from payload text.
/// The BD-017 skeleton lacks mcp_tool, so the owning surface supplies that field
/// explicitly until BD-044's complete binding registry is available.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct McpRoute { pub cluster: String, pub tool: String }
impl McpRoute {
    fn validate(&self)->Result<(),EnvelopeError>{
        for value in [&self.cluster,&self.tool] {
            if value=="none" || value.is_empty() || value.len()>128
                || !value.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b,b'_'|b'-'))
            { return Err(EnvelopeError::InvalidAction("MCP route".into())); }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct ActionBindings {
    pub workflow_run: Option<String>, pub workflow_ref: Option<String>,
    pub episode: Option<String>, pub decision_point: Option<String>, pub cursor: Option<String>,
}
impl ActionBindings {
    fn fields(&self)->[(&'static str,&Option<String>);5] {
        [("workflow_run",&self.workflow_run),("workflow_ref",&self.workflow_ref),
         ("episode",&self.episode),("decision_point",&self.decision_point),("cursor",&self.cursor)]
    }
    fn validate(&self,args:&BTreeMap<String,JsonValue>)->Result<(),EnvelopeError>{
        for (name,value) in self.fields() {
            if let Some(value)=value {
                if name == "cursor" {
                    // PageTokenCodec tokens are bounded by MAX_TOKEN_BYTES (16 KiB), not the 512-byte short-token cap.
                    if value.is_empty() || value.len() > 16 * 1024 || value.chars().any(char::is_control) {
                        return Err(EnvelopeError::InvalidField(name.into()));
                    }
                } else {
                    token(value,name)?;
                }
                if name=="workflow_run" && !value.starts_with("wfr_")
                    || name=="episode" && !value.starts_with("ep_")
                { return Err(EnvelopeError::InvalidAction(format!("{name} prefix"))); }
                if matches!(name,"workflow_run"|"episode") {
                    fpline_registry::RuntimeId::parse(value)
                        .map_err(|_|EnvelopeError::InvalidAction(format!("{name} identity")))?;
                }
                if let Some(argument)=args.get(name)
                    && argument!=&JsonValue::String(value.clone())
                { return Err(EnvelopeError::InvalidAction(format!("{name} disagrees with args"))); }
            } else if args.contains_key(name) {
                return Err(EnvelopeError::InvalidAction(format!("missing {name} binding")));
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug)]
pub struct ActionSpec {
    pub schema_version: u32,
    pub args: BTreeMap<String,JsonValue>,
    pub anchor: Option<String>,
    pub route: Option<McpRoute>,
    pub key: ActionKey,
    pub bindings: ActionBindings,
    pub why: String,
}
pub struct ActionContext<'a> {
    pub world: &'a WorldId,
    pub mode: Mode,
    pub principal: &'a str,
    pub interactive: bool,
    /// Version supplied by the trusted surface binding, not by response JSON.
    pub expected_schema_version: u32,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Action {
    verb_id: Option<String>, schema_version: Option<u32>, class: Option<VerbClass>,
    args: BTreeMap<String,JsonValue>, anchor: Option<String>, route: Option<McpRoute>,
    key: ActionKey, bindings: ActionBindings, disposition: Disposition,
    reason_code: Option<String>, why: String,
}
/// A decoded action becomes callable only after validation against trusted state.
pub struct AuthorizedAction<'a> { action: &'a Action }
impl<'a> AuthorizedAction<'a> { pub fn action(&self)->&'a Action { self.action } }
impl Action {
    /// Build a wire suggestion from trusted registry metadata. This does not
    /// confer authority: dispatch still requires authorize with the independently
    /// loaded owning-surface route and active caller context.
    pub fn from_registry(row:&VerbRow,spec:ActionSpec,context:&ActionContext<'_>)
        ->Result<Self,EnvelopeError>
    {
        let disposition=match row.class {
            VerbClass::Read|VerbClass::Compute=>Disposition::ReadOrCompute,
            VerbClass::Prepare|VerbClass::Record=>Disposition::CallerSubmit,
            VerbClass::Admin=>Disposition::HumanReview,
        };
        let result=Self { verb_id:Some(row.id.clone()),schema_version:Some(spec.schema_version),
            class:Some(row.class),args:spec.args,anchor:spec.anchor,route:spec.route,
            key:spec.key,bindings:spec.bindings,disposition,reason_code:None,why:spec.why };
        result.validate()?;
        result.authorize(row,result.route.as_ref(),context)?;
        Ok(result)
    }
    pub fn wait(disposition:Disposition,reason_code:impl Into<String>,why:impl Into<String>)
        ->Result<Self,EnvelopeError>
    {
        let result=Self{verb_id:None,schema_version:None,class:None,args:BTreeMap::new(),
            anchor:None,route:None,key:ActionKey::None,bindings:ActionBindings::default(),
            disposition,reason_code:Some(reason_code.into()),why:why.into()};
        result.validate()?;
        Ok(result)
    }
    pub fn verb_id(&self)->Option<&str>{self.verb_id.as_deref()}
    pub fn disposition(&self)->Disposition{self.disposition}
    pub fn reason_code(&self)->Option<&str>{self.reason_code.as_deref()}
    pub fn args(&self)->&BTreeMap<String,JsonValue>{&self.args}
    pub fn key(&self)->&ActionKey{&self.key}
    pub fn anchor(&self)->Option<&str>{self.anchor.as_deref()}
    pub fn bindings(&self)->&ActionBindings{&self.bindings}
    pub fn why(&self)->&str{&self.why}
    pub fn authorize<'a>(&'a self,row:&VerbRow,expected_route:Option<&McpRoute>,
        context:&ActionContext<'_>)->Result<AuthorizedAction<'a>,EnvelopeError>
    {
        self.validate()?;
        if !self.disposition.callable() {
            return Err(EnvelopeError::InvalidAction("wait/terminal is not callable".into()));
        }
        context.mode.validate_world(context.world)?;
        if self.verb_id.as_deref()!=Some(row.id.as_str()) || self.class!=Some(row.class)
            || self.schema_version!=Some(context.expected_schema_version)
            || !row.modes.contains(&context.mode.registry_mode())
        { return Err(EnvelopeError::RegistryMismatch("verb, class or mode".into())); }
        token(context.principal,"principal")?;
        if row.required_principal.as_ref().is_some_and(|p|p!=context.principal)
            || self.disposition==Disposition::HumanReview && !context.interactive
        { return Err(EnvelopeError::RegistryMismatch("principal or interactive entitlement".into())); }
        if self.route.as_ref()!=expected_route
            || (row.mcp_cluster=="none")!=self.route.is_none()
            || self.route.as_ref().is_some_and(|r|r.cluster!=row.mcp_cluster)
        { return Err(EnvelopeError::RegistryMismatch("MCP routing".into())); }
        match (&self.key,row.idempotency) {
            (ActionKey::None,Idempotency::None)=>{},
            (ActionKey::Spec(spec),Idempotency::Required)=>{
                if row.key_family.as_deref()!=Some(spec.family()) {
                    return Err(EnvelopeError::RegistryMismatch("key family".into()));
                }
                spec.bind(context.world)?;
            },
            (ActionKey::Bound(key),Idempotency::Required)=>{
                if key.world()!=context.world { return Err(EnvelopeError::WorldMismatch); }
                if row.key_family.as_deref()!=Some(key.family()) {
                    return Err(EnvelopeError::RegistryMismatch("key family".into()));
                }
            },
            _=>return Err(EnvelopeError::InvalidAction("keyed invocation requires exactly one key".into())),
        }
        Ok(AuthorizedAction{action:self})
    }
    fn validate(&self)->Result<(),EnvelopeError>{
        // ActionSpec accepts in-process values as well as bounded decoded input.
        // Refuse excessive depth/size before to_value can clone the argument tree.
        crate::json::encode_object(&self.args)?;
        crate::envelope::reject_audit_fields(&self.args, 0)?;
        token(&self.why,"why")?;
        self.bindings.validate(&self.args)?;
        if let Some(anchor)=&self.anchor {
            anchored(anchor)?;
            if let Some(argument)=self.args.get("anchor")
                && argument!=&JsonValue::String(anchor.clone())
            { return Err(EnvelopeError::InvalidAction("anchor disagrees with args".into())); }
        } else if self.args.contains_key("anchor") {
            return Err(EnvelopeError::InvalidAction("missing anchor binding".into()));
        }
        if self.disposition.callable() {
            verb_name(self.verb_id.as_deref().ok_or_else(||EnvelopeError::InvalidAction("missing verb".into()))?)?;
            if self.schema_version.is_none_or(|v|v==0) || self.class.is_none() || self.reason_code.is_some() {
                return Err(EnvelopeError::InvalidAction("callable schema/class/reason".into()));
            }
            let class=self.class.ok_or_else(||EnvelopeError::InvalidAction("class".into()))?;
            if !matches!((class,self.disposition),
                (VerbClass::Read|VerbClass::Compute,Disposition::ReadOrCompute)
                | (VerbClass::Prepare|VerbClass::Record,Disposition::CallerSubmit)
                | (VerbClass::Admin,Disposition::HumanReview))
            { return Err(EnvelopeError::InvalidAction("class/disposition mismatch".into())); }
            if let Some(route)=&self.route {route.validate()?;}
            if matches!(class,VerbClass::Read|VerbClass::Compute) && !matches!(&self.key,ActionKey::None) {
                return Err(EnvelopeError::InvalidAction("read/compute cannot carry write key".into()));
            }
        } else {
            if self.verb_id.is_some() || self.schema_version.is_some() || self.class.is_some()
                || self.anchor.is_some() || self.route.is_some() || !self.args.is_empty()
                || !matches!(&self.key,ActionKey::None)
                || self.bindings!=ActionBindings::default()
            {return Err(EnvelopeError::InvalidAction("wait/terminal carries callable fields".into()));}
            token(self.reason_code.as_deref().ok_or_else(||EnvelopeError::InvalidAction("missing reason_code".into()))?,"reason_code")?;
        }
        Ok(())
    }
    pub fn to_value(&self)->JsonValue{
        let mut map=BTreeMap::from([
            ("verb_id".into(),optional_value(&self.verb_id)),
            ("schema_version".into(),self.schema_version.map_or(JsonValue::Null,|v|JsonValue::unsigned(v.into()))),
            ("class".into(),self.class.map_or(JsonValue::Null,|v|JsonValue::string(v.as_str()))),
            ("args".into(),JsonValue::Object(self.args.clone())),
            ("anchor".into(),optional_value(&self.anchor)),
            ("mcp_cluster".into(),self.route.as_ref().map_or(JsonValue::Null,|r|JsonValue::string(&r.cluster))),
            ("mcp_tool".into(),self.route.as_ref().map_or(JsonValue::Null,|r|JsonValue::string(&r.tool))),
            ("disposition".into(),JsonValue::string(self.disposition.as_str())),
            ("why".into(),JsonValue::string(&self.why)),
        ]);
        match &self.key {
            ActionKey::None=>{},
            ActionKey::Spec(spec)=>{map.insert("key_spec".into(),spec.to_value());},
            ActionKey::Bound(key)=>{map.insert("idempotency_key".into(),JsonValue::string(key.to_string()));},
        }
        for (name,value) in self.bindings.fields() {
            if let Some(value)=value {map.insert(name.into(),JsonValue::string(value));}
        }
        if let Some(reason)=&self.reason_code {map.insert("reason_code".into(),JsonValue::string(reason));}
        JsonValue::Object(map)
    }
    pub(crate) fn from_value(value:JsonValue)->Result<Self,EnvelopeError>{
        let mut map=object(value,"action")?;
        let verb_id=optional_text(Some(take(&mut map,"verb_id")?),"verb_id")?;
        let version=take(&mut map,"schema_version")?;
        let schema_version=if version==JsonValue::Null {None} else {
            Some(u32::try_from(integer(version,"schema_version")?).map_err(|_|EnvelopeError::InvalidAction("schema_version".into()))?)
        };
        let class=optional_text(Some(take(&mut map,"class")?),"class")?.map(|v|match v.as_str(){
            "read"=>Ok(VerbClass::Read),"compute"=>Ok(VerbClass::Compute),"prepare"=>Ok(VerbClass::Prepare),
            "record"=>Ok(VerbClass::Record),"admin"=>Ok(VerbClass::Admin),
            _=>Err(EnvelopeError::InvalidAction("class".into())),
        }).transpose()?;
        let args=object(take(&mut map,"args")?,"args")?;
        let anchor=optional_text(Some(take(&mut map,"anchor")?),"anchor")?;
        let cluster=optional_text(Some(take(&mut map,"mcp_cluster")?),"mcp_cluster")?;
        let tool=optional_text(Some(take(&mut map,"mcp_tool")?),"mcp_tool")?;
        let route=match (cluster,tool) {
            (None,None)=>None,(Some(cluster),Some(tool))=>Some(McpRoute{cluster,tool}),
            _=>return Err(EnvelopeError::InvalidAction("MCP routing must be a pair".into())),
        };
        let disposition=Disposition::parse(&text(take(&mut map,"disposition")?,"disposition")?)?;
        let why=text(take(&mut map,"why")?,"why")?;
        let key_spec=map.remove("key_spec").filter(|v|v!=&JsonValue::Null);
        let key_bound=optional_text(map.remove("idempotency_key"),"idempotency_key")?;
        let key=match (key_spec,key_bound) {
            (None,None)=>ActionKey::None,
            (Some(spec),None)=>ActionKey::Spec(KeySpec::from_value(spec)?),
            (None,Some(key))=>ActionKey::Bound(IdempotencyKey::parse(&key)?),
            _=>return Err(EnvelopeError::InvalidAction("both key_spec and idempotency_key supplied".into())),
        };
        let bindings=ActionBindings {
            workflow_run:optional_text(map.remove("workflow_run"),"workflow_run")?,
            workflow_ref:optional_text(map.remove("workflow_ref"),"workflow_ref")?,
            episode:optional_text(map.remove("episode"),"episode")?,
            decision_point:optional_text(map.remove("decision_point"),"decision_point")?,
            cursor:optional_text(map.remove("cursor"),"cursor")?,
        };
        let reason_code=optional_text(map.remove("reason_code"),"reason_code")?;
        no_fields(&map)?;
        let result=Self{verb_id,schema_version,class,args,anchor,route,key,bindings,disposition,reason_code,why};
        result.validate()?;
        Ok(result)
    }
}
pub(crate) fn decode_actions(value:JsonValue,field:&str)->Result<Vec<Action>,EnvelopeError>{
    array(value,field)?.into_iter().map(Action::from_value).collect()
}
