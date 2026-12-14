use crate::{
    Action, EnvelopeError, Flags, JsonValue, anchored, array, integer, json, no_fields,
    object, optional_text, optional_value, take, text, token,
};
use fpline_registry::{EffectDigest, RefusalRow, WorldId};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Mode { Gym, Shadow, LiveAdvisory }
impl Mode {
    pub const fn as_str(self)->&'static str {
        match self {Self::Gym=>"gym",Self::Shadow=>"shadow",Self::LiveAdvisory=>"live-advisory"}
    }
    fn parse(value:&str)->Result<Self,EnvelopeError>{
        match value {
            "gym"=>Ok(Self::Gym),"shadow"=>Ok(Self::Shadow),"live-advisory"=>Ok(Self::LiveAdvisory),
            _=>Err(EnvelopeError::InvalidField("mode".into())),
        }
    }
    pub(crate) const fn registry_mode(self)->fpline_registry::Mode{
        match self {Self::Gym=>fpline_registry::Mode::Gym,Self::Shadow=>fpline_registry::Mode::Shadow,
            Self::LiveAdvisory=>fpline_registry::Mode::Live}
    }
    pub(crate) fn validate_world(self,world:&WorldId)->Result<(),EnvelopeError>{
        if matches!((self,world),(Self::Gym,WorldId::Sim{..})
            | (Self::Shadow,WorldId::ShadowPublic{..}|WorldId::ShadowOperator{..})
            | (Self::LiveAdvisory,WorldId::Live{..})) {Ok(())} else {Err(EnvelopeError::WorldMismatch)}
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event { Result, Refusal, Progress }
impl Event {
    pub const fn as_str(self)->&'static str{
        match self {Self::Result=>"result",Self::Refusal=>"refusal",Self::Progress=>"progress"}
    }
    fn parse(value:&str)->Result<Self,EnvelopeError>{
        match value {"result"=>Ok(Self::Result),"refusal"=>Ok(Self::Refusal),"progress"=>Ok(Self::Progress),
            _=>Err(EnvelopeError::InvalidField("event".into()))}
    }
    pub const fn is_terminal(self)->bool{!matches!(self,Self::Progress)}
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u8)]
pub enum ExitCode {
    Ok=0,Usage=2,DomainLaw=3,Degraded=4,FoundationIo=5,Conflict=6,
    Authorization=7,Verification=8,Indeterminate=9,
}
impl TryFrom<u8> for ExitCode {
    type Error=EnvelopeError;
    fn try_from(value:u8)->Result<Self,EnvelopeError>{
        match value {
            0=>Ok(Self::Ok),2=>Ok(Self::Usage),3=>Ok(Self::DomainLaw),4=>Ok(Self::Degraded),
            5=>Ok(Self::FoundationIo),6=>Ok(Self::Conflict),7=>Ok(Self::Authorization),
            8=>Ok(Self::Verification),9=>Ok(Self::Indeterminate),
            _=>Err(EnvelopeError::InvalidField("designed exit code".into())),
        }
    }
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum FreshnessPolicy { Warning, RequiredByGate }
impl ExitCode {
    pub fn for_refusal(code:u16,freshness:FreshnessPolicy)->Result<Self,EnvelopeError>{
        match code {
            100..=299|700..=799=>Ok(Self::DomainLaw),
            300..=499|600..=699=>Ok(Self::Authorization),
            505=>Ok(Self::Indeterminate),
            506|540..=543=>Ok(Self::Degraded),
            507=>Ok(if freshness==FreshnessPolicy::RequiredByGate{Self::Verification}else{Self::Ok}),
            560|561=>Ok(Self::Conflict),
            500..=504|508..=521|533=>Ok(Self::Verification),
            _=>Err(EnvelopeError::RegistryMismatch("refusal has no built-in exit mapping".into())),
        }
    }
}
pub(crate) fn code_value(code:u16)->Result<String,EnvelopeError>{
    if !(1..=999).contains(&code){return Err(EnvelopeError::InvalidField("refusal code".into()));}
    Ok(format!("FPLINE-REF-{code:03}"))
}
fn parse_code(value:JsonValue)->Result<u16,EnvelopeError>{
    let value=text(value,"code")?;
    let tail=value.strip_prefix("FPLINE-REF-")
        .filter(|tail|tail.len()==3 && tail.bytes().all(|b|b.is_ascii_digit()))
        .ok_or_else(||EnvelopeError::InvalidField("refusal code".into()))?;
    let code=tail.parse().map_err(|_|EnvelopeError::InvalidField("refusal code".into()))?;
    code_value(code)?;
    Ok(code)
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Warning { code:u16, text:String }
impl Warning {
    pub fn new(code:u16,text:impl Into<String>)->Result<Self,EnvelopeError>{
        code_value(code)?;
        let text=text.into(); token(&text,"warning text")?;
        Ok(Self{code,text})
    }
    pub fn code(&self)->u16{self.code}
    fn to_value(&self)->JsonValue{
        JsonValue::Object(BTreeMap::from([
            ("code".into(),JsonValue::string(format!("FPLINE-REF-{:03}",self.code))),
            ("text".into(),JsonValue::string(&self.text)),
        ]))
    }
    fn from_value(value:JsonValue)->Result<Self,EnvelopeError>{
        let mut map=object(value,"warning")?;
        let code=parse_code(take(&mut map,"code")?)?;
        let value=text(take(&mut map,"text")?,"warning text")?;
        no_fields(&map)?;
        Self::new(code,value)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Refusal {
    code:u16,title:Box<str>,why:Box<str>,evidence:Box<[String]>,fix:Vec<Action>,
    retry_after:Option<u64>,also_failing:Vec<Refusal>,
}
impl Refusal {
    pub fn new(code:u16,title:impl Into<String>,why:impl Into<String>,
        evidence:Vec<String>,fix:Vec<Action>)->Result<Self,EnvelopeError>
    {
        code_value(code)?;
        let title=title.into();let why=why.into();
        token(&title,"refusal title")?;token(&why,"refusal why")?;
        for reference in &evidence {token(reference,"evidence")?;}
        Ok(Self{code,title:title.into_boxed_str(),why:why.into_boxed_str(),
            evidence:evidence.into_boxed_slice(),fix,retry_after:None,also_failing:Vec::new()})
    }
    pub fn from_registry(row:&RefusalRow,evidence:Vec<String>,fix:Vec<Action>)
        ->Result<Self,EnvelopeError>
    {
        ExitCode::try_from(row.exit)?;
        Self::new(row.code,&row.title,&row.why,evidence,fix)
    }
    pub fn with_retry_after(mut self,seconds:u64)->Self{self.retry_after=Some(seconds);self}
    pub fn with_also_failing(mut self,causes:Vec<Self>)->Result<Self,EnvelopeError>{
        self.also_failing=causes;
        self.check_depth(0)?;
        Ok(self)
    }
    fn check_depth(&self,depth:usize)->Result<(),EnvelopeError>{
        if depth>json::MAX_DEPTH{return Err(EnvelopeError::Limit);}
        for cause in &self.also_failing{cause.check_depth(depth+1)?;}
        Ok(())
    }
    pub fn code(&self)->u16{self.code}
    pub fn title(&self)->&str{&self.title}
    pub fn why(&self)->&str{&self.why}
    pub fn fix(&self)->&[Action]{&self.fix}
    pub fn also_failing(&self)->&[Self]{&self.also_failing}
    pub fn registered_exit(&self,row:&RefusalRow)->Result<ExitCode,EnvelopeError>{
        if row.code!=self.code || row.title!=self.title.as_ref() {
            return Err(EnvelopeError::RegistryMismatch("refusal identity".into()));
        }
        ExitCode::try_from(row.exit)
    }
    fn to_value(&self)->JsonValue{
        JsonValue::Object(BTreeMap::from([
            ("code".into(),JsonValue::string(format!("FPLINE-REF-{:03}",self.code))),
            ("title".into(),JsonValue::string(self.title.as_ref())),
            ("why".into(),JsonValue::string(self.why.as_ref())),
            ("evidence".into(),JsonValue::Array(self.evidence.iter().map(JsonValue::string).collect())),
            ("fix".into(),JsonValue::Array(self.fix.iter().map(Action::to_value).collect())),
            ("retry_after".into(),self.retry_after.map_or(JsonValue::Null,JsonValue::unsigned)),
            ("also_failing".into(),JsonValue::Array(self.also_failing.iter().map(Self::to_value).collect())),
        ]))
    }
    fn from_value(value:JsonValue,depth:usize)->Result<Self,EnvelopeError>{
        if depth>json::MAX_DEPTH{return Err(EnvelopeError::Limit);}
        let mut map=object(value,"refusal")?;
        let code=parse_code(take(&mut map,"code")?)?;
        let title=text(take(&mut map,"title")?,"title")?;
        let why=text(take(&mut map,"why")?,"why")?;
        let evidence=array(take(&mut map,"evidence")?,"evidence")?.into_iter()
            .map(|value|text(value,"evidence")).collect::<Result<Vec<_>,_>>()?;
        let fix=crate::action::decode_actions(take(&mut map,"fix")?,"fix")?;
        let retry_after=match map.remove("retry_after") {
            None|Some(JsonValue::Null)=>None,
            Some(value)=>Some(integer(value,"retry_after")?),
        };
        let also_failing=array(take(&mut map,"also_failing")?,"also_failing")?.into_iter()
            .map(|value|Self::from_value(value,depth+1)).collect::<Result<Vec<_>,_>>()?;
        no_fields(&map)?;
        let mut result=Self::new(code,title,why,evidence,fix)?;
        result.retry_after=retry_after;result.also_failing=also_failing;
        Ok(result)
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SimAct { world_id:WorldId,role:String,effect_digest:EffectDigest,actor:String }
impl SimAct {
    pub fn new(world_id:WorldId,role:impl Into<String>,effect_digest:EffectDigest,
        actor:impl Into<String>)->Result<Self,EnvelopeError>
    {
        Mode::Gym.validate_world(&world_id)?;
        let role=role.into();let actor=actor.into();
        token(&role,"role")?;token(&actor,"actor")?;
        Ok(Self{world_id,role,effect_digest,actor})
    }
    pub fn to_value(&self)->JsonValue{
        JsonValue::Object(BTreeMap::from([
            ("world_id".into(),JsonValue::string(self.world_id.to_string())),
            ("role".into(),JsonValue::string(&self.role)),
            ("effect_digest".into(),JsonValue::string(self.effect_digest.to_string())),
            ("actor".into(),JsonValue::string(&self.actor)),
        ]))
    }
    pub fn from_value(value:JsonValue)->Result<Self,EnvelopeError>{
        let mut map=object(value,"sim_act")?;
        let world=text(take(&mut map,"world_id")?,"world_id")?.parse::<WorldId>()
            .map_err(|_|EnvelopeError::InvalidField("sim_act.world_id".into()))?;
        let role=text(take(&mut map,"role")?,"role")?;
        let digest=text(take(&mut map,"effect_digest")?,"effect_digest")?.parse::<EffectDigest>()
            .map_err(|_|EnvelopeError::InvalidField("effect_digest".into()))?;
        let actor=text(take(&mut map,"actor")?,"actor")?;
        no_fields(&map)?;
        Self::new(world,role,digest,actor)
    }
}
#[derive(Clone, Debug)]
pub struct EnvelopeSpec {
    pub event:Event,pub verb:String,pub anchor:Option<String>,pub mode:Mode,
    pub data:BTreeMap<String,JsonValue>,pub certificate:Option<String>,pub warnings:Vec<Warning>,
    pub refusal:Option<Refusal>,pub next_actions:Vec<Action>,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Envelope {
    event:Event,verb:String,anchor:Option<String>,mode:Mode,
    data:BTreeMap<String,JsonValue>,certificate:Option<String>,flags:Flags,
    warnings:Vec<Warning>,refusal:Option<Refusal>,next_actions:Vec<Action>,
}
impl Envelope {
    /// Move a validated frame into its constructor inputs. Rebuilding still
    /// requires `new`, including flag defaults and all event/refusal checks.
    pub fn into_spec(self) -> EnvelopeSpec {
        EnvelopeSpec {
            event: self.event, verb: self.verb, anchor: self.anchor, mode: self.mode,
            data: self.data, certificate: self.certificate, warnings: self.warnings,
            refusal: self.refusal, next_actions: self.next_actions,
        }
    }

    pub fn new(spec:EnvelopeSpec)->Result<Self,EnvelopeError>{
        let result=Self{event:spec.event,verb:spec.verb,anchor:spec.anchor,mode:spec.mode,
            data:spec.data,certificate:spec.certificate,flags:Flags::new(),warnings:spec.warnings,
            refusal:spec.refusal,next_actions:spec.next_actions};
        result.validate()?;
        Ok(result)
    }
    pub fn result(verb:impl Into<String>,anchor:Option<String>,mode:Mode,
        mut data:BTreeMap<String,JsonValue>)->Result<Self,EnvelopeError>
    {
        data.entry("untrusted".into()).or_insert_with(||JsonValue::Array(Vec::new()));
        Self::new(EnvelopeSpec{event:Event::Result,verb:verb.into(),anchor,mode,data,
            certificate:None,warnings:Vec::new(),refusal:None,next_actions:Vec::new()})
    }
    /// Preserve a consuming owner's typed failure at the wire boundary. Quantity
    /// semantics remain with units/money; an Err is never rendered as a result.
    pub fn from_outcome(verb:impl Into<String>,anchor:Option<String>,mode:Mode,
        outcome:Result<BTreeMap<String,JsonValue>,Refusal>)->Result<Self,EnvelopeError>
    {
        let verb=verb.into();
        match outcome {
            Ok(data)=>Self::result(verb,anchor,mode,data),
            Err(refusal)=>Self::new(EnvelopeSpec{
                event:Event::Refusal,verb,anchor,mode,
                data:BTreeMap::from([("untrusted".into(),JsonValue::Array(Vec::new()))]),
                certificate:None,warnings:Vec::new(),refusal:Some(refusal),next_actions:Vec::new(),
            }),
        }
    }
    pub fn with_actions(mut self,actions:Vec<Action>)->Result<Self,EnvelopeError>{
        self.next_actions=actions;self.validate()?;Ok(self)
    }
    /// Restrict an existing refusal to the actions visible to its caller.
    /// Keep the rest of the envelope intact, including nested cause evidence.
    pub fn retain_refusal_actions(&mut self, allowed: impl Fn(&Action) -> bool) {
        fn filter(refusal: &mut Refusal, allowed: &impl Fn(&Action) -> bool) {
            refusal.fix.retain(allowed);
            for cause in &mut refusal.also_failing { filter(cause, allowed); }
        }
        if let Some(refusal) = &mut self.refusal {
            self.next_actions.retain(&allowed);
            filter(refusal, &allowed);
        }
    }
    pub fn with_warning(mut self,warning:Warning)->Self{self.warnings.push(warning);self}
    pub fn event(&self)->Event{self.event}
    pub fn verb(&self)->&str{&self.verb}
    pub fn anchor(&self)->Option<&str>{self.anchor.as_deref()}
    pub fn mode(&self)->Mode{self.mode}
    pub fn data(&self)->&BTreeMap<String,JsonValue>{&self.data}
    pub fn flags(&self)->&Flags{&self.flags}
    pub fn refusal(&self)->Option<&Refusal>{self.refusal.as_ref()}
    pub fn next_actions(&self)->&[Action]{&self.next_actions}
    /// Check a single terminal and its paired RPC exit. A refusal may report
    /// the current head when the requested cut is itself missing or forbidden.
    /// This is distinct from interpreting an OS process's termination status.
    pub fn check_rpc_terminal(
        &self, requested_verb: &str, result_anchor: Option<&str>, exit: ExitCode,
    ) -> Result<(), EnvelopeError> {
        if self.verb() != requested_verb {
            return Err(EnvelopeError::StreamContextChanged);
        }
        if !self.event().is_terminal() {
            return Err(EnvelopeError::MissingTerminal);
        }
        if self.event() == Event::Result && result_anchor.is_some() && self.anchor() != result_anchor {
            return Err(EnvelopeError::StreamContextChanged);
        }
        // Usage and foundation failures can be assigned by the calling
        // surface. Success and indeterminate outcomes are unambiguous.
        if (exit == ExitCode::Ok) != (self.event() == Event::Result)
            || (exit == ExitCode::Indeterminate) != self.refusal().is_some_and(|r| r.code() == 505)
        {
            return Err(EnvelopeError::InvalidField("terminal event and RPC exit disagree".into()));
        }
        Ok(())
    }
    fn validate(&self)->Result<(),EnvelopeError>{
        crate::action::verb_name(&self.verb)?;
        // Bound caller-constructed maps before the typed checks below clone data.
        json::encode_object(&self.data)?;
        reject_audit_fields(&self.data, 0)?;
        if let Some(anchor)=&self.anchor{anchored(anchor)?;}
        if let Some(cert)=&self.certificate {
            token(cert,"certificate")?;
            if !cert.starts_with("cert_") || cert.len()<=5
                || !cert[5..].bytes().all(|b|b.is_ascii_alphanumeric()||matches!(b,b'_'|b'-'))
            {return Err(EnvelopeError::InvalidField("certificate".into()));}
        }
        if (self.event==Event::Refusal)!=self.refusal.is_some() {
            return Err(EnvelopeError::InvalidField("event/refusal agreement".into()));
        }
        let untrusted=self.data.get("untrusted").ok_or_else(||EnvelopeError::MissingField("data.untrusted".into()))?;
        let JsonValue::Array(items)=untrusted else {
            return Err(EnvelopeError::InvalidField("data.untrusted".into()));
        };
        for item in items {
            let mut map=object(item.clone(),"data.untrusted item")?;
            for field in ["source_ref","sha256","lane","text"] {
                let value=text(take(&mut map,field)?,field)?;
                if field=="sha256" && (value.len()!=64 || !value.bytes().all(|b|b.is_ascii_digit()||(b'a'..=b'f').contains(&b))) {
                    return Err(EnvelopeError::InvalidField("untrusted.sha256".into()));
                }
                if field!="text"{token(&value,field)?;}
            }
            no_fields(&map)?;
        }
        if let Some(value)=self.data.get("sim_act"){
            if self.mode!=Mode::Gym{return Err(EnvelopeError::WorldMismatch);}
            SimAct::from_value(value.clone())?;
        }
        Ok(())
    }
    pub fn to_value(&self)->Result<JsonValue,EnvelopeError>{
        Ok(JsonValue::Object(BTreeMap::from([
            ("v".into(),JsonValue::unsigned(1)),
            ("event".into(),JsonValue::string(self.event.as_str())),
            ("verb".into(),JsonValue::string(&self.verb)),
            ("anchor".into(),optional_value(&self.anchor)),
            ("mode".into(),JsonValue::string(self.mode.as_str())),
            ("data".into(),JsonValue::Object(self.data.clone())),
            ("certificate".into(),optional_value(&self.certificate)),
            ("flags".into(),self.flags.to_value()?),
            ("warnings".into(),JsonValue::Array(self.warnings.iter().map(Warning::to_value).collect())),
            ("refusal".into(),self.refusal.as_ref().map_or(JsonValue::Null,Refusal::to_value)),
            ("next_actions".into(),JsonValue::Array(self.next_actions.iter().map(Action::to_value).collect())),
        ])))
    }
    pub fn encode_line(&self)->Result<Vec<u8>,EnvelopeError>{
        let mut bytes=json::encode(&self.to_value()?)?;
        if bytes.len()>=json::MAX_BYTES{return Err(EnvelopeError::Limit);}
        bytes.push(b'\n');Ok(bytes)
    }
    pub fn decode_line(bytes:&[u8])->Result<Self,EnvelopeError>{
        if bytes.len()>json::MAX_BYTES{return Err(EnvelopeError::Limit);}
        let bytes=bytes.strip_suffix(b"\n").ok_or_else(||EnvelopeError::Json("unterminated NDJSON frame".into()))?;
        if bytes.contains(&b'\n')||bytes.contains(&b'\r'){
            return Err(EnvelopeError::Json("envelope is not one NDJSON line".into()));
        }
        Self::from_value(json::parse(bytes)?)
    }
    pub fn from_value(value:JsonValue)->Result<Self,EnvelopeError>{
        // Bound caller-built values as well as values obtained from the parser.
        json::encode(&value)?;
        let mut map=object(value,"envelope")?;
        if integer(take(&mut map,"v")?,"v")?!=1{return Err(EnvelopeError::InvalidField("v".into()));}
        let event=Event::parse(&text(take(&mut map,"event")?,"event")?)?;
        let verb=text(take(&mut map,"verb")?,"verb")?;
        let anchor=optional_text(Some(take(&mut map,"anchor")?),"anchor")?;
        let mode=Mode::parse(&text(take(&mut map,"mode")?,"mode")?)?;
        let data=object(take(&mut map,"data")?,"data")?;
        let certificate=optional_text(Some(take(&mut map,"certificate")?),"certificate")?;
        let flags=Flags::from_value(take(&mut map,"flags")?)?;
        let warnings=array(take(&mut map,"warnings")?,"warnings")?.into_iter()
            .map(Warning::from_value).collect::<Result<Vec<_>,_>>()?;
        let refusal=match take(&mut map,"refusal")?{
            JsonValue::Null=>None,value=>Some(Refusal::from_value(value,0)?),
        };
        let next_actions=crate::action::decode_actions(take(&mut map,"next_actions")?,"next_actions")?;
        no_fields(&map)?;
        let result=Self{event,verb,anchor,mode,data,certificate,flags,warnings,refusal,next_actions};
        result.validate()?;Ok(result)
    }
}
/// Open maps on the actor-visible wire are data and action arguments. The other
/// maps have fixed field sets, including SimAct, warnings and nested refusals.
pub(crate) fn reject_audit_fields(
    map: &BTreeMap<String, JsonValue>, depth: usize,
) -> Result<(), EnvelopeError> {
    if map.contains_key("approver_member") || map.contains_key("sim_act_audit") {
        return Err(EnvelopeError::InvalidField("sealed audit field in actor-visible map".into()));
    }
    for value in map.values() {
        reject_audit_value(value, depth + 1)?;
    }
    Ok(())
}

fn reject_audit_value(value: &JsonValue, depth: usize) -> Result<(), EnvelopeError> {
    if depth > json::MAX_DEPTH {
        return Err(EnvelopeError::Limit);
    }
    match value {
        JsonValue::Object(map) => reject_audit_fields(map, depth)?,
        JsonValue::Array(values) => {
            for value in values {
                reject_audit_value(value, depth + 1)?;
            }
        }
        _ => {}
    }
    Ok(())
}
