use crate::{
    EnvelopeError, JsonValue, anchored, integer, json, no_fields, object,
    take, text, token,
};
use fpline_registry::{Digest, keyed_hash};
use std::{collections::BTreeMap, fmt};

const PREFIX: &str = "fpline-page1";
const MAX_TOKEN_BYTES: usize = 16 * 1024;
const DOMAIN: &[u8] = b"franken_pipelines.FMT-ENV-1.page.v1\0";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageScope {
    anchor:String,principal:String,policy_epoch:u64,query_fingerprint:Digest,
}
impl PageScope {
    pub fn new(anchor:impl Into<String>,principal:impl Into<String>,policy_epoch:u64,
        query_fingerprint:Digest)->Result<Self,EnvelopeError>
    {
        let anchor=anchor.into();let principal=principal.into();
        anchored(&anchor)?;token(&principal,"principal")?;
        if policy_epoch==0{return Err(EnvelopeError::InvalidField("policy_epoch".into()));}
        Ok(Self{anchor,principal,policy_epoch,query_fingerprint})
    }
    pub fn anchor(&self)->&str{&self.anchor}
    pub fn principal(&self)->&str{&self.principal}
    pub fn policy_epoch(&self)->u64{self.policy_epoch}
    pub fn query_fingerprint(&self)->Digest{self.query_fingerprint}
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PageCursor { scope:PageScope,sort_key:String }
impl PageCursor {
    pub fn scope(&self)->&PageScope{&self.scope}
    pub fn sort_key(&self)->&str{&self.sort_key}
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ScopeChange { Anchor, Principal, PolicyEpoch, Query }
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum PageError { InvalidToken, RestartRequired(ScopeChange) }
impl fmt::Display for PageError {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        match self {
            Self::InvalidToken=>f.write_str("invalid continuation token"),
            Self::RestartRequired(change)=>write!(f,"continuation requires restart: {change:?}"),
        }
    }
}
impl std::error::Error for PageError {}

/// The service supplies a secret key. Tokens authenticate the entire authorized
/// cut and cursor; this codec does not grant access to the underlying records.
pub struct PageTokenCodec { key:[u8;32] }
impl fmt::Debug for PageTokenCodec {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{
        f.write_str("PageTokenCodec { key: [redacted] }")
    }
}
impl PageTokenCodec {
    pub const fn new(key:[u8;32])->Self{Self{key}}
    pub fn issue(&self,scope:&PageScope,sort_key:impl Into<String>)->Result<String,EnvelopeError>{
        let sort_key=sort_key.into();token(&sort_key,"sort_key")?;
        let value=JsonValue::Object(BTreeMap::from([
            ("v".into(),JsonValue::unsigned(1)),
            ("anchor".into(),JsonValue::string(&scope.anchor)),
            ("principal".into(),JsonValue::string(&scope.principal)),
            ("policy_epoch".into(),JsonValue::unsigned(scope.policy_epoch)),
            ("query_fingerprint".into(),JsonValue::string(scope.query_fingerprint.to_hex())),
            ("sort_key".into(),JsonValue::string(sort_key)),
        ]));
        let body=json::encode(&value)?;
        let token=format!("{PREFIX}.{}.{}",hex(&body),self.mac(&body));
        if token.len()>MAX_TOKEN_BYTES{return Err(EnvelopeError::Limit);}
        Ok(token)
    }
    fn mac(&self,body:&[u8])->Digest{
        let mut input=Vec::with_capacity(DOMAIN.len()+body.len());
        input.extend_from_slice(DOMAIN);input.extend_from_slice(body);
        keyed_hash(&self.key,&input)
    }
    pub fn resume(&self,token:&str,expected:&PageScope)->Result<PageCursor,PageError>{
        let cursor = self.authenticated_cursor(token)?;
        if cursor.scope.anchor() != expected.anchor() {
            return Err(PageError::RestartRequired(ScopeChange::Anchor));
        }
        Self::check_reader(cursor, expected.principal(), expected.policy_epoch(), expected.query_fingerprint())
    }

    /// Authenticate the caller and query before returning the retained cut.
    /// A continuation may use this cut even after the service head advances.
    pub fn resume_at_pinned_cut(
        &self, token: &str, principal: &str, policy_epoch: u64, query_fingerprint: Digest,
    ) -> Result<PageCursor, PageError> {
        Self::check_reader(self.authenticated_cursor(token)?, principal, policy_epoch, query_fingerprint)
    }

    fn authenticated_cursor(&self, token: &str) -> Result<PageCursor, PageError> {
        if token.len()>MAX_TOKEN_BYTES{return Err(PageError::InvalidToken);}
        let mut parts=token.split('.');
        if parts.next()!=Some(PREFIX){return Err(PageError::InvalidToken);}
        let body=unhex(parts.next().ok_or(PageError::InvalidToken)?)?;
        let mac=Digest::parse_hex(parts.next().ok_or(PageError::InvalidToken)?)
            .map_err(|_|PageError::InvalidToken)?;
        if parts.next().is_some(){return Err(PageError::InvalidToken);}
        let computed=self.mac(&body);
        let mismatch=mac.as_bytes().iter().zip(computed.as_bytes())
            .fold(0_u8,|acc,(left,right)|acc|(left^right));
        if mismatch!=0{return Err(PageError::InvalidToken);}
        decode_cursor(&body).map_err(|_| PageError::InvalidToken)
    }

    fn check_reader(
        cursor: PageCursor, principal: &str, policy_epoch: u64, query_fingerprint: Digest,
    ) -> Result<PageCursor, PageError> {
        let actual=&cursor.scope;
        let changed=if actual.principal!=principal{Some(ScopeChange::Principal)}
            else if actual.policy_epoch!=policy_epoch{Some(ScopeChange::PolicyEpoch)}
            else if actual.query_fingerprint!=query_fingerprint{Some(ScopeChange::Query)}
            else {None};
        if let Some(change)=changed{return Err(PageError::RestartRequired(change));}
        Ok(cursor)
    }
}
fn decode_cursor(bytes:&[u8])->Result<PageCursor,EnvelopeError>{
    let mut map=object(json::parse(bytes)?,"page token")?;
    if integer(take(&mut map,"v")?,"v")?!=1{
        return Err(EnvelopeError::InvalidField("page version".into()));
    }
    let anchor=text(take(&mut map,"anchor")?,"anchor")?;
    let principal=text(take(&mut map,"principal")?,"principal")?;
    let policy=integer(take(&mut map,"policy_epoch")?,"policy_epoch")?;
    let query=text(take(&mut map,"query_fingerprint")?,"query_fingerprint")?;
    let query=Digest::parse_hex(&query).map_err(|_|EnvelopeError::InvalidField("query_fingerprint".into()))?;
    let sort_key=text(take(&mut map,"sort_key")?,"sort_key")?;token(&sort_key,"sort_key")?;
    no_fields(&map)?;
    Ok(PageCursor{scope:PageScope::new(anchor,principal,policy,query)?,sort_key})
}
fn hex(bytes:&[u8])->String{
    let mut value=String::with_capacity(bytes.len()*2);
    const DIGITS:&[u8;16]=b"0123456789abcdef";
    for byte in bytes {
        value.push(DIGITS[(byte>>4) as usize] as char);
        value.push(DIGITS[(byte&15) as usize] as char);
    }
    value
}
fn unhex(value:&str)->Result<Vec<u8>,PageError>{
    if value.is_empty()||!value.len().is_multiple_of(2){return Err(PageError::InvalidToken);}
    fn nibble(byte:u8)->Result<u8,PageError>{
        match byte {b'0'..=b'9'=>Ok(byte-b'0'),b'a'..=b'f'=>Ok(byte-b'a'+10),_=>Err(PageError::InvalidToken)}
    }
    value.as_bytes().as_chunks::<2>().0.iter().map(|p|Ok(nibble(p[0])?<<4|nibble(p[1])?)).collect()
}
