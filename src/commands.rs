//! Typed wire protocol. Public commands cannot carry paths, secrets or native tokens.
use crate::error::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Assignment {
    Common,
    Custom,
    Inherit,
}
#[derive(Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Destination {
    Copy,
    Replace,
    Restore,
    Preview,
}
impl From<Assignment> for String {
    fn from(v: Assignment) -> Self {
        match v {
            Assignment::Common => "common",
            Assignment::Custom => "custom",
            Assignment::Inherit => "inherit",
        }
        .into()
    }
}
impl From<Destination> for String {
    fn from(v: Destination) -> Self {
        match v {
            Destination::Copy => "copy",
            Destination::Replace => "replace",
            Destination::Restore => "restore",
            Destination::Preview => "preview",
        }
        .into()
    }
}

// A normalized view for shared validation and the catalog layer. No wire codec.
#[derive(Default)]
pub(crate) struct Fields {
    pub op: Op,
    pub name: String,
    pub id: String,
    pub key_bytes: Option<u16>,
    pub ids: Vec<String>,
    pub profile: String,
    pub key_ids: Vec<String>,
    pub mode: String,
    pub epoch: String,
}

macro_rules! contract {
    ($($kind:ident => $tag:literal { $($(#[$attr:meta])* $field:ident : $ty:ty),* }),* $(,)?) => {
        #[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Op {#[default] Unspecified, $($kind,)* ExecuteBatch,ExportSet}
        impl Op {
            pub fn as_str(self)->&'static str { match self {$(Self::$kind=>$tag,)*Self::Unspecified=>"",Self::ExecuteBatch=>"executeBatch",Self::ExportSet=>"exportSet"}}
        }
        #[derive(Clone,Serialize,Deserialize)]
        #[serde(tag="op",rename_all_fields="camelCase", deny_unknown_fields)]
        pub enum Public {
            $(#[serde(rename=$tag)] $kind { $( $(#[$attr])* $field:$ty, )* },)*
        }
        impl Public {
            pub(crate) fn fields(self)->Fields {
                match self {$(Self::$kind{$($field,)*}=>Fields{op:Op::$kind,$($field: $field.into(),)*..Default::default()},)*}
            }
        }
    };
}
contract! {
Init => "init" {  },
Lock => "lock" {  },
Cancel => "cancel" {  },
TpmAccess => "tpmAccess" {  },
Add => "add" {  },
Clear => "clear" {  },
Remove => "remove" { id: String },
Session => "session" {  },
Open => "open" { id: String },
New => "new" { name: String },
OpenDesktop => "openDesktop" { id: String },
NewDesktop => "newDesktop" { name: String },
Generate => "generate" { name: String, key_bytes: u16 },
Select => "select" { id: String },
Rename => "rename" { id: String, name: String },
Delete => "delete" { id: String },
Import => "import" {  },
Export => "export" { #[serde(default)] id: String },
TestBackup => "testBackup" {  },
ProfileOpen => "profileOpen" { id: String },
ProfileNew => "profileNew" { name: String },
ProfileImport => "profileImport" {  },
ProfileRename => "profileRename" { profile: String, name: String },
ProfileRemove => "profileRemove" { profile: String },
ProfileBackup => "profileBackup" { profile: String },
ProfilePattern => "profilePattern" { profile: String },
LibraryAdd => "libraryAdd" { profile: String, #[serde(default)] id: String },
LibraryRelink => "libraryRelink" { profile: String },
LibrarySave => "librarySave" { profile: String, ids: Vec<String>, #[serde(default)] id: String, #[serde(default)] name: String },
LibraryMove => "libraryMove" { profile: String, ids: Vec<String>, #[serde(default)] id: String },
LibraryForget => "libraryForget" { profile: String, ids: Vec<String> },
LibraryLink => "libraryLink" { profile: String, id: String },
GroupNew => "groupNew" { profile: String, name: String },
GroupRename => "groupRename" { profile: String, id: String, name: String },
GroupRemove => "groupRemove" { profile: String, id: String },
Recover => "recover" { profile: String, id: String },
CloseRing => "closeRing" { epoch: String, #[serde(default)] profile: String },
AssignKeys => "assignKeys" { epoch: String, #[serde(default)] profile: String, mode: Assignment, #[serde(default)] ids: Vec<String>, key_ids: Vec<String> },
ResolveKeys => "resolveKeys" { epoch: String, #[serde(default)] profile: String, ids: Vec<String> },
PrepareBatch => "prepareBatch" { epoch: String, #[serde(default)] profile: String, mode: Destination, ids: Vec<String> }
}
#[derive(Serialize, Deserialize)]
#[serde(
    tag = "op",
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Internal {
    ExecuteBatch { id: String },
    ExportSet { key_ids: Vec<String> },
}
#[derive(Serialize, Deserialize)]
#[serde(untagged)]
pub enum Command {
    Public(Public),
    Internal(Internal),
}
impl Command {
    pub fn fields(&self) -> Fields {
        match self {
            Self::Public(p) => p.clone().fields(),
            Self::Internal(Internal::ExecuteBatch { id }) => Fields {
                op: Op::ExecuteBatch,
                id: id.clone(),
                ..Default::default()
            },
            Self::Internal(Internal::ExportSet { key_ids }) => Fields {
                op: Op::ExportSet,
                key_ids: key_ids.clone(),
                ..Default::default()
            },
        }
    }
    pub fn two_secrets(&self) -> bool {
        matches!(
            self,
            Self::Public(Public::ProfilePattern { .. } | Public::ProfileImport {})
        )
    }
}
impl Fields {
    // GTK is the only source of paths. Enforce cardinality here as well as
    // the token-dependent destination rule in the batch executor.
    pub fn validate_paths(&self, paths: &[String]) -> Result<()> {
        let valid_count = match self.op {
            Op::Add | Op::LibraryAdd | Op::LibraryRelink => (1..=256).contains(&paths.len()),
            Op::Export
            | Op::ExportSet
            | Op::Import
            | Op::TestBackup
            | Op::LibraryLink
            | Op::ProfileImport
            | Op::ProfileBackup => paths.len() == 1,
            Op::ExecuteBatch => paths.len() <= 1,
            _ => paths.is_empty(),
        };
        check(
            valid_count
                && paths.iter().all(|p| {
                    let path = std::path::Path::new(p);
                    p.len() <= 4096
                        && !p.contains('\0')
                        && path.is_absolute()
                        && !path
                            .components()
                            .any(|c| c == std::path::Component::ParentDir)
                }),
            INVALID,
        )
    }

    pub fn validate(&self) -> Result<()> {
        check(
            self.id.len() <= 64
                && self.name.len() <= 256
                && (self.profile.is_empty() || crate::profiles::valid_id(&self.profile))
                && (self.epoch.is_empty() || crate::profiles::valid_id(&self.epoch))
                && self.ids.len() <= 512
                && self.ids.iter().all(|i| i.len() <= 32)
                && (self.op == Op::ExportSet || self.key_ids.len() <= 8)
                && self.key_ids.len() <= 1024
                && self.key_ids.iter().all(|i| crate::profiles::valid_id(i)),
            INVALID,
        )
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Intent {
    pub revision: u64,
    pub request_id: u64,
    pub action: Public,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Request {
    pub revision: u64,
    pub action: Command,
    pub paths: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn paths_belong_only_to_native_picker_operations() {
        let one = "/data/item".to_owned();
        let import = Public::Import {}.fields();
        assert!(import.validate_paths(std::slice::from_ref(&one)).is_ok());
        for invalid in [
            vec![],
            vec![one.clone(), one.clone()],
            vec!["relative".into()],
            vec!["/data/../elsewhere".into()],
        ] {
            assert_eq!(import.validate_paths(&invalid), Err(INVALID));
        }
        assert_eq!(
            Public::Session {}.fields().validate_paths(&[one]),
            Err(INVALID)
        );
    }

    #[test]
    fn browser_boundary_rejects_internal_and_ambiguous_commands() {
        for raw in [
            r#"{"op":"executeBatch","id":"token"}"#,
            r#"{"op":"exportSet","keyIds":[]}"#,
            r#"{"op":"generate","name":"key"}"#,
            r#"{"op":"import","paths":["a"]}"#,
            r#"{"op":"delete","id":"1","name":"extra"}"#,
            r#"{"op":"prepareBatch","mode":"plain","ids":["x"],"epoch":"1"}"#,
            r#"{"op":"libraryForget","ids":["a"]}"#,
        ] {
            assert!(serde_json::from_str::<Public>(raw).is_err(), "{raw}");
        }
        assert!(
            serde_json::from_str::<Public>(r#"{"op":"generate","name":"a","keyBytes":64}"#).is_ok()
        );
    }
}
