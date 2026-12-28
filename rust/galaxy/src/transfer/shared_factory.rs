//! Emit one factory for plain dialogs, shared controls and attached buttons.
//! Never run a second substitution pass over authored Galaxy arguments.
use super::shared_routes::Setters;
use crate::keys::binding_key;

pub enum Parent<'a> {
    Seats {
        path: &'a str,
        width: usize,
        derived: bool,
    },
    Attached {
        path: &'a str,
        first: &'a str,
    },
}

pub struct Constructor {
    pub name: String,
    pub args: Vec<String>,
    pub setters: Setters,
}

pub struct Recipe {
    pub body: String,
    pub guard: String,
    pub function: String,
}

pub fn emit(path: &str, kind: &str, ctor: Constructor, parent: Option<Parent<'_>>) -> Recipe {
    let key = binding_key(path, kind);
    let mut args = ctor.args;
    let mut function = ctor.name;
    let mut scan = String::new();
    let mut verify = "";
    let mut guard = String::new();
    let mut ownership = String::new();
    let child = parent.is_some();
    if let Some(parent) = parent {
        let (owner, width, derived) = match parent {
            Parent::Seats {
                path: owner,
                width,
                derived,
            } => {
                let id = binding_key(owner, "Dialog");
                guard = format!(" || (mask>0 && UMS_LoadInt(\"{id}Slots47\")<=1)");
                (owner, width, derived)
            }
            Parent::Attached { path: owner, first } => {
                let id = binding_key(owner, "Dialog");
                guard = format!(" || ((mask>0)!=UMS_LoadBool(\"{id}Live\"))");
                // All sibling arrays are filled by PlayerGroupAll in the same
                // turn. A non-empty but different mask means the bank is torn.
                if path != first {
                    let sibling = binding_key(first, "Control");
                    guard.push_str(&format!(" || mask+1!=UMS_LoadInt(\"{sibling}Slots47\")"));
                }
                (owner, 1, false)
            }
        };
        let handle = owner.replace("[i0]", "[slot]");
        scan = galaxy!("SharedUIParent")
            .replace("@count", &width.to_string())
            .replace("@handle[slot]", &handle);
        verify = galaxy!("SharedUIVerify").trim_end();
        if !derived {
            ownership = galaxy!("SharedUIOwner")
                .replace("@key", &key)
                .replace("@handle", &handle)
                .replace("@count", &width.to_string());
        }
        args.insert(0, "owner".into());
        function.insert_str(0, "UMSX_");
    }
    let create = format!("{function}({})", args.join(","));
    let setters = ctor
        .setters
        .into_iter()
        .map(|(method, params)| {
            let prefix = if child && method != "DialogControlSelectItem" {
                "UMSX_"
            } else {
                ""
            };
            format!("        {prefix}{method}(id,{});", params.join(","))
        })
        .collect::<Vec<_>>()
        .join("\n");
    let template = galaxy!("SharedUIFactory")
        .replace("@key", &key)
        .replace("@parent", scan.trim_end())
        .replace("@verify", verify);
    let (left, right) = template.split_once("@setters").expect("factory setters");
    let mut body = left.replace("@create", &create);
    body.push_str(&setters);
    body.push_str(right);
    body.push_str(&ownership);
    Recipe {
        body,
        guard,
        function,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn authored_arguments_cannot_introduce_template_markers() {
        let ctor = Constructor {
            name: "NewButton".into(),
            args: vec![r#""@setters""#.into()],
            setters: vec![("SetText".into(), vec![r#""@create""#.into()])],
        };
        let out = emit(
            "buttons[i0]",
            "Control",
            ctor,
            Some(Parent::Seats {
                path: "dialogs[i0]",
                width: 8,
                derived: false,
            }),
        );
        assert!(out.body.contains(r#"UMSX_NewButton(owner,"@setters")"#));
        assert!(out.body.contains(r#"UMSX_SetText(id,"@create");"#));
        assert!(out.body.contains("dialogs[slot]"));
        assert!(!out.body.contains("dialogs[i0]"));
    }
}
