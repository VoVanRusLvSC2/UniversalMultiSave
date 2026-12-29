//! CUser cells use independent keys even when there is no corresponding
//! Galaxy global. Field order is part of the UMS12 schema.
use crate::templates::render;

pub type Field = (String, String, String, String);

pub const CODECS: &[(&str, &str)] = &[
    ("int", "Int"),
    ("fixed", "Real"),
    ("color", "Color"),
    ("abilcmd", "Command"),
    ("string", "String"),
    ("text", "Text"),
];

pub fn calls(rows: &[Field], mode: u8) -> Vec<String> {
    let error = if mode == 2 {
        "UMS.VerifyError"
    } else {
        "UMS.Block"
    };
    let exit = if mode == 1 {
        "return false;"
    } else {
        "return;"
    };
    rows.iter()
        .enumerate()
        .map(|(i, (category, field, kind, _))| {
            render(
                galaxy!("UserCall"),
                &[
                    ("kind", kind),
                    ("key", &format!("UD47.{i}.")),
                    ("mode", &mode.to_string()),
                    ("error", error),
                    ("exit", exit),
                    ("category", category),
                    ("field", field),
                ],
            )
        })
        .collect()
}

pub fn routine(kind: &str, codec: &str) -> String {
    let args = "category,instance,field,j";
    let getter = format!("UserDataGet{kind}({args})");
    let mut value = format!("UMS_Load{codec}(k)");
    let mut save = format!("UMS_Save{codec}(k,{getter});");
    let check=match codec {
        "Pair"=>{
            let first=format!("UserDataGetUserType({args})");
            let second=format!("UserDataGetUserInstance({args})");
            save=format!(r#"UMS_SaveString(k,{first}); UMS_SaveString(k+"I",{second});"#);
            value=r#"UMS_LoadString(k),UMS_LoadString(k+"I")"#.into();
            format!(r#"if ({first}!=UMS_LoadString(k) || {second}!=UMS_LoadString(k+"I")) {{ return false; }}"#)
        }
        "Command"=>format!("if (AbilityCommandGetAbility({getter})!=UMS_LoadString(k) || AbilityCommandGetCommand({getter})!=UMS_LoadInt(k)) {{ return false; }}"),
        "Color"=>(0..4).map(|i|format!("if (ColorGetComponent({getter},{i})!=ColorGetComponent({value},{i})) {{ return false; }}")).collect::<Vec<_>>().join(" "),
        // A localized text handle cannot be compared to its rendered string.
        "Text"=>String::new(),
        _=>format!("if ({getter}!={value}) {{ return false; }}")
    };
    let load = format!("UserDataSet{kind}({args},{value});");
    render(
        galaxy!("UserField"),
        &[
            ("kind", kind),
            ("save", &save),
            ("load", &load),
            ("check", &check),
        ],
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn catalog_keys_are_data_even_when_they_look_like_markers() {
        let rows = [(
            r#""@field""#.into(),
            r#""@category""#.into(),
            "Int".into(),
            "Int".into(),
        )];
        let body = &calls(&rows, 1)[0];
        assert!(body.contains(r#""UD47.0.","@field","@category",1"#));
        assert!(body.contains("return false;"));
    }
}
