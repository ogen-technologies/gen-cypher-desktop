//! Typed wire protocol. Public commands cannot carry paths, secrets or native tokens.
use crate::{colors::Color, error::*};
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
    pub color: Color,
    pub desktop: bool,
    pub ids: Vec<String>,
    pub profile: String,
    pub key_ids: Vec<String>,
    pub mode: String,
    pub epoch: String,
    pub expected: Option<crate::storage::Stamp>,
    // Only the native shell can describe the confirmation that was shown.
    pub confirmed_coverage: Option<bool>,
}

macro_rules! contract {
    ($($kind:ident => $tag:literal { $($(#[$attr:meta])* $field:ident : $ty:ty),* }),* $(,)?) => {
        #[derive(Default,Clone,Copy,Debug,PartialEq,Eq)]
        pub enum Op {#[default] Unspecified, $($kind,)* ExecuteBatch,ExportSet,CommitProfileRemoval,CommitRingRemoval,UpdateBundle}
        impl Op {
            pub fn as_str(self)->&'static str { match self {$(Self::$kind=>$tag,)*Self::Unspecified=>"",Self::ExecuteBatch=>"executeBatch",Self::ExportSet=>"exportSet",Self::CommitProfileRemoval=>"commitProfileRemoval",Self::CommitRingRemoval=>"commitRingRemoval",Self::UpdateBundle=>"updateBundle"}}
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
Suspend => "suspend" {},
Resume => "resume" {},
AuthorizeResume => "authorizeResume" { id: String, desktop: bool, profile: String, epoch: String },
ConfirmRing => "confirmRing" { id: String, desktop: bool, profile: String, epoch: String },
OpenResumable => "openResumable" { id: String, desktop: bool, profile: String },
DisableResume => "disableResume" { profile: String, epoch: String },
Cancel => "cancel" {  },
TpmAccess => "tpmAccess" {  },
Add => "add" {  },
Clear => "clear" {  },
ClearClipboard => "clearClipboard" { },
CopyText => "copyText" { id: String, epoch: String, #[serde(default)] profile: String },
Remove => "remove" { id: String },
Session => "session" {  },
Open => "open" { id: String },
New => "new" { name: String },
OpenDesktop => "openDesktop" { id: String },
NewDesktop => "newDesktop" { name: String },
Generate => "generate" { name: String, key_bytes: u16 },
Select => "select" { id: String },
SetRingColor => "setRingColor" { epoch: String, #[serde(default)] profile: String, id: String, color: Color },
SetKeyColor => "setKeyColor" { epoch: String, #[serde(default)] profile: String, id: String, color: Color },
Rename => "rename" { id: String, name: String },
Delete => "delete" { id: String, epoch: String, #[serde(default)] profile: String },
Import => "import" {  },
Export => "export" { #[serde(default)] id: String },
TestBackup => "testBackup" {  },
TestOpenBackups => "testOpenBackups" {epoch: String, #[serde(default)] profile: String},
ProfileOpen => "profileOpen" { id: String },
ProfileNew => "profileNew" { name: String },
ProfileImport => "profileImport" {  },
ProfileRename => "profileRename" { profile: String, name: String },
ProfileRemove => "profileRemove" { profile: String },
PrepareRingRemoval => "prepareRingRemoval" { id: String, desktop: bool, epoch: String, #[serde(default)] profile: String },
PrepareProfileRemoval => "prepareProfileRemoval" { ids: Vec<String> },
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
FocusRing => "focusRing" { id: String, desktop: bool, epoch: String, #[serde(default)] profile: String },
PrepareLockedRingRemoval => "prepareLockedRingRemoval" { id: String, desktop: bool, epoch: String, #[serde(default)] profile: String },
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
    ExecuteBatch {
        id: String,
    },
    CommitKeyRemoval {
        id: String,
        epoch: String,
        profile: String,
        covered: bool,
    },
    CommitRingRemoval {
        id: String,
    },
    CommitProfileRemoval {
        id: String,
    },
    ExportSet {
        key_ids: Vec<String>,
    },
    UpdateBundle {
        epoch: String,
        profile: String,
        expected: crate::storage::Stamp,
    },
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
            Self::Internal(Internal::CommitKeyRemoval {
                id,
                epoch,
                profile,
                covered,
            }) => Fields {
                op: Op::Delete,
                id: id.clone(),
                epoch: epoch.clone(),
                profile: profile.clone(),
                confirmed_coverage: Some(*covered),
                ..Default::default()
            },
            Self::Internal(Internal::CommitRingRemoval { id }) => Fields {
                op: Op::CommitRingRemoval,
                id: id.clone(),
                ..Default::default()
            },
            Self::Internal(Internal::CommitProfileRemoval { id }) => Fields {
                op: Op::CommitProfileRemoval,
                id: id.clone(),
                ..Default::default()
            },
            Self::Internal(Internal::ExecuteBatch { id }) => Fields {
                op: Op::ExecuteBatch,
                id: id.clone(),
                ..Default::default()
            },
            Self::Internal(Internal::UpdateBundle {
                epoch,
                profile,
                expected,
            }) => Fields {
                op: Op::UpdateBundle,
                epoch: epoch.clone(),
                profile: profile.clone(),
                expected: Some(*expected),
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
impl Op {
    // Checked independently on both sides of the native prompt. Private
    // follow-up commands have the same requirements as their public intents.
    pub(crate) fn check_session(self, suspended: bool, current: bool, any: bool) -> Result<()> {
        if suspended {
            return check(
                matches!(self, Self::Resume | Self::Init | Self::Lock),
                LOCKED,
            );
        }
        check(self != Self::Resume, LOCKED)?;
        let restricted = match self {
            Self::ProfilePattern | Self::ProfileRemove | Self::ProfileBackup => any,
            Self::Export
            | Self::ExportSet
            | Self::UpdateBundle
            | Self::Delete
            | Self::PrepareRingRemoval
            | Self::PrepareLockedRingRemoval
            | Self::CommitRingRemoval => current,
            _ => false,
        };
        check(!restricted, REAUTH)
    }
}
impl Fields {
    // GTK is the only source of paths. Enforce cardinality here as well as
    // the token-dependent destination rule in the batch executor.
    pub fn validate_paths(&self, paths: &[String]) -> Result<()> {
        let valid_count = match self.op {
            Op::Add | Op::LibraryAdd | Op::LibraryRelink => (1..=256).contains(&paths.len()),
            Op::Export
            | Op::UpdateBundle
            | Op::ExportSet
            | Op::Import
            | Op::TestBackup
            | Op::TestOpenBackups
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
    fn suspended_commands_and_internal_followups_obey_the_same_policy() {
        for op in [Op::Resume, Op::Init, Op::Lock] {
            assert_eq!(op.check_session(true, false, false), Ok(()));
        }
        assert_eq!(Op::Resume.check_session(false, false, false), Err(LOCKED));
        for op in [
            Op::ExecuteBatch,
            Op::Open,
            Op::CopyText,
            Op::ProfileOpen,
            Op::ConfirmRing,
            Op::DisableResume,
        ] {
            assert_eq!(op.check_session(true, false, false), Err(LOCKED));
        }
        for op in [
            Op::Export,
            Op::ExportSet,
            Op::UpdateBundle,
            Op::CommitRingRemoval,
            Op::Delete,
        ] {
            assert_eq!(op.check_session(false, true, true), Err(REAUTH));
            assert_eq!(op.check_session(false, false, true), Ok(()));
        }
        assert_eq!(
            Op::ProfileBackup.check_session(false, false, true),
            Err(REAUTH)
        );
    }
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
            r#"{"op":"resume","profile":"other"}"#,
            r#"{"op":"suspend","deadline":999999999}"#,
            r#"{"op":"openResumable","id":"x","desktop":true}"#,
            r#"{"op":"authorizeResume","id":"x","desktop":true,"profile":"p"}"#,
            r#"{"op":"executeBatch","id":"token"}"#,
            r#"{"op":"exportSet","keyIds":[]}"#,
            r#"{"op":"export","overwrite":true}"#,
            r#"{"op":"updateBundle","epoch":"a","profile":"","expected":[1,2,3,4,5,6,7]}"#,
            r#"{"op":"commitProfileRemoval","id":"token"}"#,
            r#"{"op":"commitRingRemoval","id":"token"}"#,
            r#"{"op":"prepareRingRemoval","id":"x","desktop":false,"epoch":"","confirmed":true}"#,
            r#"{"op":"prepareRingRemoval","id":"x","desktop":true,"epoch":"","code":"1122"}"#,
            r#"{"op":"prepareRingRemoval","id":"x","epoch":""}"#,
            r#"{"op":"prepareRingRemoval","id":"x","desktop":true}"#,
            r#"{"op":"prepareProfileRemoval","ids":[],"confirmed":true}"#,
            r#"{"op":"prepareProfileRemoval","ids":[],"paths":[]}"#,
            r#"{"op":"generate","name":"key"}"#,
            r#"{"op":"setKeyColor","id":"x","color":"red"}"#,
            r##"{"op":"setKeyColor","id":"x","epoch":"y","color":"#fff"}"##,
            r#"{"op":"setRingColor","id":"x","epoch":"y"}"#,
            r#"{"op":"setRingColor","id":"x","epoch":"y","color":0}"#,
            r#"{"op":"import","paths":["a"]}"#,
            r#"{"op":"delete","id":"1","name":"extra"}"#,
            r#"{"op":"delete","id":"1"}"#,
            r#"{"op":"delete","id":"1","epoch":"a","covered":false}"#,
            r#"{"op":"commitKeyRemoval","id":"1","epoch":"a","profile":"","covered":false}"#,
            r#"{"op":"copyText","epoch":""}"#,
            r#"{"op":"copyText","id":"x","epoch":"","confirmed":true}"#,
            r#"{"op":"copyText","id":"x","epoch":"","path":"/private"}"#,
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
