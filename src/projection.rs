//! The final boundary before WebKit. New native fields stay private by default,
//! including fields added inside nested records, arrays and per-file maps.
use serde_json::Value;

type Projection = fn(&mut Value);

fn record(value: &mut Value, scalars: &[&str], children: &[(&str, Projection)]) {
    let Some(map) = value.as_object_mut() else {
        *value = Value::Null;
        return;
    };
    map.retain(|name, field| {
        if scalars.contains(&name.as_str()) {
            return !field.is_array() && !field.is_object();
        }
        if let Some((_, project)) = children.iter().find(|(key, _)| key == name) {
            project(field);
            return true;
        }
        false
    });
}
fn list(value: &mut Value, project: Projection) {
    if let Some(items) = value.as_array_mut() {
        for item in items {
            project(item);
        }
    } else {
        *value = Value::Null;
    }
}
fn identifiers(value: &mut Value) {
    if let Some(array) = value.as_array_mut() {
        array.retain(|v| v.as_str().is_some_and(identifier));
    } else {
        *value = Value::Null;
    }
}
fn identifier(id: &str) -> bool {
    matches!(id.len(), 24 | 32) && id.bytes().all(|c| c.is_ascii_hexdigit())
}
fn by_file(value: &mut Value, project: Projection) {
    if let Some(map) = value.as_object_mut() {
        map.retain(|id, v| {
            if !identifier(id) {
                return false;
            }
            project(v);
            true
        });
    } else {
        *value = Value::Null;
    }
}
fn fault(v: &mut Value) {
    record(v, &["code", "category", "action"], &[]);
}
fn color(v: &mut Value) {
    if serde_json::from_value::<crate::colors::Color>(v.clone()).is_err() {
        *v = Value::Null;
    }
}
fn ring(v: &mut Value) {
    record(
        v,
        &[
            "id",
            "name",
            "desktop",
            "checksMemoryOnly",
            "order",
            "resumeApproved",
            "confirmationRequired",
        ],
        &[
            ("color", color),
            ("keys", |v| {
                list(v, |k| {
                    record(
                        k,
                        &["id", "name", "saved", "tracked", "covered", "bytes"],
                        &[("color", color)],
                    )
                })
            }),
        ],
    );
}
fn references(v: &mut Value) {
    list(v, |k| record(k, &["id", "bytes"], &[]));
}
fn profile(v: &mut Value) {
    record(
        v,
        &["id", "name"],
        &[
            ("groups", |v| {
                list(v, |group| record(group, &["id", "name"], &[]))
            }),
            ("files", |v| {
                list(v, |file| {
                    record(
                        file,
                        &[
                            "id",
                            "name",
                            "group",
                            "size",
                            "encrypted",
                            "linked",
                            "copyable",
                        ],
                        &[
                            ("recorded", references),
                            ("recovery", |v| {
                                record(v, &["state", "name"], &[("keys", references)])
                            }),
                        ],
                    )
                })
            }),
        ],
    );
}
fn summary(v: &mut Value) {
    record(
        v,
        &["mode", "size", "processed", "elapsed"],
        &[("rows", |v| {
            list(v, |row| {
                record(
                    row,
                    &["id", "status", "detail", "retry"],
                    &[("fault", fault)],
                );
            })
        })],
    );
}
fn workspace(v: &mut Value) {
    record(
        v,
        &["epoch"],
        &[
            ("summary", summary),
            ("added", identifiers),
            ("common", identifiers),
            ("overrides", |v| by_file(v, identifiers)),
            ("matches", |v| {
                by_file(v, |m| {
                    record(
                        m,
                        &["state", "required", "detail", "complete", "changed"],
                        &[("found", identifiers)],
                    )
                })
            }),
            ("savedIds", |v| {
                by_file(v, |id| {
                    if !id.as_str().is_some_and(identifier) {
                        *id = Value::Null
                    }
                })
            }),
            ("results", |v| {
                by_file(v, |result| {
                    if !result.is_string() {
                        *result = Value::Null
                    }
                })
            }),
        ],
    );
}
pub(super) fn project_event(v: &mut Value) {
    match v["kind"].as_str() {
        Some("state") => record(
            v,
            &[
                "kind",
                "revision",
                "key",
                "tpm",
                "tpmStatus",
                "landlock",
                "swap",
                "idleSeconds",
                "sessionPhase",
                "resumeReady",
                "resumeSeconds",
                "resumeAttempts",
                "message",
                "error",
                "lockAck",
                "clipboardMs",
            ],
            &[
                ("fault", fault),
                ("profiles", identifiers),
                ("rings", identifiers),
                ("desktopRings", identifiers),
                ("ringColors", |v| {
                    list(v, |hint| {
                        record(hint, &["id", "desktop"], &[("color", color)])
                    })
                }),
                ("backupTest", |v| {
                    record(v, &["recovered", "matching", "allOpen"], &[])
                }),
                ("ring", ring),
                ("otherRings", |v| list(v, ring)),
                ("profile", profile),
                ("work", workspace),
                ("files", |v| {
                    list(v, |f| {
                        record(
                            f,
                            &[
                                "id",
                                "name",
                                "size",
                                "encrypted",
                                "status",
                                "detail",
                                "copyable",
                            ],
                            &[("recorded", references)],
                        )
                    })
                }),
            ],
        ),
        Some("item") => record(v, &["kind", "id", "detail", "status"], &[("fault", fault)]),
        Some("progress") => record(
            v,
            &[
                "kind",
                "id",
                "phase",
                "done",
                "total",
                "ms",
                "position",
                "count",
                "processed",
                "size",
                "elapsed",
            ],
            &[],
        ),
        Some("fatal") => record(v, &["kind", "message"], &[]),
        _ => *v = serde_json::json!({}),
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nested_metadata_is_opt_in_even_for_recovery_and_failures() {
        let id = "39".repeat(16);
        let mut v = json!({
            "kind":"state","revision":4,"auth":"private",
            "sessionPhase":"unlocked","sessionDeadline":"private","resumeReady":true,
            "files":[{"name":"visible","copyable":true,"path":"private","content":"private"}],
            "clipboardMs":22000,"clipboard":"private",
            "otherRings":[{"order":1,"id":id,"proof":"private","keys":[{"id":id,"name":"visible","sealed":"private"}]}],
            "ringColors":[{"id":id,"desktop":true,"color":"mint","keys":"private"}],
            "ring":{"name":"visible","color":"coral","keys":[{"id":id,"color":"private","blob":"private","name":{"secret":"private"}}]},
            "profile":{"groups":[{"id":id,"secret":"private"}],
                "files":[{"copyable":false,"recovery":{"target":"private","keys":[{"id":id,"blob":"private"}]},"stamp":"private"}]},
            "work":{"matches":{&id:{"trace":"private","found":[id,"private"]}},
                    "overrides":{"private":["private"]},"results":{&id:{"path":"private"}},
                    "summary":{"rows":[{"id":id,"fault":{"code":"NO_SPACE","source":"private"}}]}},
            "ringRemoval":{"token":"private","code":"private"},
            "backupTest":{"recovered":1,"path":"private"}
        });
        project_event(&mut v);
        assert!(!v.to_string().contains("private"));
        assert_eq!(v["ringColors"][0]["color"], "mint");
        assert_eq!(v["ring"]["color"], "coral");
        assert!(v["ring"]["keys"][0]["color"].is_null());
        assert_eq!(v["files"][0]["name"], "visible");
        assert_eq!(v["files"][0]["copyable"], true);
        assert_eq!(v["profile"]["files"][0]["copyable"], false);
        assert_eq!(v["clipboardMs"], 22000);
        assert_eq!(v["otherRings"][0]["order"], 1);
        assert_eq!(v["otherRings"][0]["keys"][0]["id"], id);
        assert_eq!(v["work"]["matches"][&id]["found"], json!([id]));
        assert_eq!(v["work"]["summary"]["rows"][0]["fault"]["code"], "NO_SPACE");
        assert_eq!(v["profile"]["files"][0]["recovery"]["keys"][0]["id"], id);
    }
}
