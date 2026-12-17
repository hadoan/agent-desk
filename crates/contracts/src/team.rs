//! Team protocol v1. The desktop supplies a flat operation tag. HTTP carries
//! the same tag in the route and only the operation's own fields in the body.
//! Neither form grants a caller authority to supply an actor or a workspace.
use serde::{Deserialize, Deserializer, Serialize, de::Error};
use std::collections::BTreeMap;
use ts_rs::TS;

type Fields = BTreeMap<String, String>;
pub const MAX_BODY: usize = 8192;

/// Parse wire objects without silently accepting duplicate JSON keys,
/// including duplicates that differ only by a Unicode escape.
pub type HttpFields = crate::DistinctFields<16>;

impl HttpFields {
    pub fn operation(self, name: &str) -> Result<TeamOperation, &'static str> {
        TeamOperation::parse(name, self.0)
    }
}

macro_rules! operations {
    ($($variant:ident $wire:literal [$($key:ident),*] [$($opt:ident),*];)*)=>{
        #[derive(Clone, Debug, PartialEq, Eq, Serialize, TS)]
        #[serde(tag="operation",deny_unknown_fields)]
        #[ts(tag="operation")]
        pub enum TeamOperation {
            $(
                #[serde(rename=$wire)]
                #[ts(rename=$wire)]
                $variant {
                    $($key:String,)*
                    $(#[serde(skip_serializing_if="Option::is_none")]
                    #[ts(optional)]
                    $opt:Option<String>,)*
                },
            )*
        }

        impl TeamOperation{
            pub const SPECS: &'static [crate::CommandSpec] = &[
                $(crate::CommandSpec {name:$wire,required:&[$(stringify!($key)),*],optional:&[$(stringify!($opt)),*]},)*
            ];
            pub fn into_args(self)->Fields{
                let mut fields=Fields::from([("operation".into(),self.name().into())]);
                match self{
                    $(Self::$variant{$($key,)*$($opt,)*}=>{
                        $(fields.insert(stringify!($key).into(),$key);)*
                        $(if let Some(value)=$opt{fields.insert(stringify!($opt).into(),value);})*
                    },)*
                }
                fields
            }
            pub const fn name(&self)->&'static str {
                match self {$(Self::$variant{..}=>$wire,)*}
            }

            pub fn from_args(args:&Fields)->Result<Self,&'static str>{
                let mut fields=args.clone();
                let name=fields.remove("operation").ok_or("Missing team operation")?;
                Self::parse(&name,fields)
            }

            pub fn parse(operation:&str,mut fields:Fields)->Result<Self,&'static str>{
                if fields.len()>16 || fields.values().any(|s|s.len()>MAX_BODY || s.contains('\0')){
                    return Err("Invalid team fields")
                }
                let typed=match operation{
                    $($wire=>Self::$variant{
                        $($key:fields.remove(stringify!($key)).filter(|s|!s.trim().is_empty()).ok_or(concat!("Missing team field ",stringify!($key)))?,)*
                        $($opt:fields.remove(stringify!($opt)),)*
                    },)*
                    _=>return Err("Unsupported team operation"),
                };
                if !fields.is_empty(){return Err("Invalid team fields")}
                Ok(typed)
            }

            pub fn body(&self)->Result<Vec<u8>,&'static str>{
                // Preserve the original wire format. The tag is only in the URL.
                let mut fields=BTreeMap::<&str,&str>::new();
                match self{
                    $(Self::$variant{$($key,)*$($opt,)*}=>{
                        $(fields.insert(stringify!($key),$key);)*
                        $(if let Some(value)=$opt{fields.insert(stringify!($opt),value);})*
                    },)*
                }
                let bytes=serde_json::to_vec(&fields).map_err(|_|"Invalid team input")?;
                if bytes.len()>MAX_BODY{return Err("Team request exceeds 8 KiB")}
                Ok(bytes)
            }
        }

        #[test]
        fn strict_team_operations_round_trip(){
            $({
                #[allow(unused_mut)]
                let mut fields=Fields::new();
                $(fields.insert(stringify!($key).into(),stringify!($key).into());)*
                let minimal=TeamOperation::parse($wire,fields.clone()).unwrap();
                assert_eq!(minimal.name(),$wire);
                assert_eq!(serde_json::from_slice::<Fields>(&minimal.body().unwrap()).unwrap(),fields);
                $(let mut incomplete=fields.clone();
                incomplete.remove(stringify!($key));
                assert!(TeamOperation::parse($wire,incomplete).is_err());)*
                $(fields.insert(stringify!($opt).into(),String::new());)*
                let full=TeamOperation::parse($wire,fields.clone()).unwrap();
                let mut tagged=fields.clone();
                tagged.insert("operation".into(),$wire.into());
                assert!(TeamOperation::from_args(&tagged).unwrap()==full);
                assert_eq!(full.clone().into_args(),tagged);
                assert_eq!(serde_json::to_value(&full).unwrap(),serde_json::json!(tagged));
                assert!(serde_json::from_value::<TeamOperation>(serde_json::json!(tagged)).unwrap()==full);
                for key in ["agent","actor","workspace","device","operation","version","secret","url","command","args"]{
                    let mut extra=fields.clone();
                    extra.insert(key.into(),"other".to_string());
                    assert!(TeamOperation::parse($wire,extra).is_err());
                }
            })*
        }
    };
}

impl<'de> Deserialize<'de> for TeamOperation {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let fields = HttpFields::deserialize(deserializer)?;
        Self::from_args(&fields.0).map_err(D::Error::custom)
    }
}

operations! {
    Health "health" [] [];
    Tasks "tasks" [] [];
    Reviews "reviews" [] [];
    Claim "claim" [task] [];
    Lease "lease" [task] [];
    Complete "complete" [task,lease] [];
    Relinquish "relinquish" [task,lease] [];
    Decide "decide" [id,fingerprint,decision] [];
    PostList "post_list" [] [];
    PostCreate "post_create" [title,copy,destination,evidence] [];
    PostConfirm "post_confirm" [id,revision,live] [];
    PostEdit "post_edit" [id,revision,copy,destination] [];
    PostDecide "post_decide" [id,fingerprint,decision] [];
    PostReceipt "post_receipt" [id,fingerprint,receipt] [qualified,prepared_minutes,review_minutes,corrections];
}

#[test]
fn nested_operations_reject_ambiguous_or_misplaced_fields() {
    for raw in [
        r#"{"operation":"tasks","task":"x"}"#,
        r#"{"operation":"tasks","operation":"reviews"}"#,
        r#"{"operation":"claim","task":"ok","t\u0061sk":"other"}"#,
        r#"{"operation":"post_receipt","id":"p","fingerprint":"f","receipt":"x","qualified":null}"#,
        r#"{"operation":"post_confirm","id":"p","live":"ok"}"#,
        r#"{"operation":"lease","task":" "}"#,
        r#"{"operation":"complete","task":"x","lease":"x","version":"2"}"#,
        r#"{"operation":"grant","id":"x","role":"marketing"}"#,
    ] {
        assert!(serde_json::from_str::<TeamOperation>(raw).is_err());
    }
}
