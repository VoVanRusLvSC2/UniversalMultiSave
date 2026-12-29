//! Transfers for field-backed UI. Preparation restores parents before children.
//! Capture and readback use the same row, owner bindings and array axes.
mod control;
mod dialog;
#[cfg(test)]
mod tests;
use super::{window_recipes, Output, Phase, Plan, Row};
use crate::templates::fill;
pub use control::{Control, Frame, Panel, Position};
pub use dialog::Dialog;

// Legacy Galaxy files use @param. Replace markers once, before inserting any
// authored string. In particular names like "@factory" are legitimate keys.
fn render(template: &str, values: &[(&str, &str)]) -> String {
    fill(&template.replace('@', "$"), values)
}

pub fn worker_image(child: &str, recipe: &(String, String), capture: Option<&str>) -> String {
    let (parent, create) = recipe;
    let error = if capture.is_some() {
        "UMS.Block"
    } else {
        "UMS.VerifyError"
    };
    let values = [
        ("child", child),
        ("parent", parent.as_str()),
        ("create", create.as_str()),
        ("error", error),
    ];
    let mut result = render(galaxy!("WorkerImageGuard"), &values);
    if let Some(body) = capture {
        result.push_str(body)
    } else {
        result += &render(galaxy!("WorkerImagePrepare"), &values);
    }
    result
}

fn qualified(plan: &Plan, path: &str) -> String {
    let root = path.split(['[', '.']).next().unwrap_or(path);
    if plan.conflicts.contains(root) {
        format!("@global@{path}")
    } else {
        path.to_owned()
    }
}

pub fn refresh(row: &Row, index: bool) -> String {
    let track = if index && row.kind == "Control" && row.phase == Phase::Refresh {
        format!(" UMSW_Track(k,{});", row.field)
    } else {
        String::new()
    };
    render(
        galaxy!("RefreshUI").trim(),
        &[
            ("track", &track),
            ("kind", &row.kind),
            ("field", &row.field),
        ],
    )
    .replace('\n', &format!("\n{}", row.pad))
}

pub fn timer(plan: &Plan, row: &Row, private: bool) -> String {
    let v = &row.field;
    let mut code = String::new();
    if plan.retire_timers.contains(&row.path) {
        code+=&format!("if (UMS_LoadInt(k)==-1 && {v}!=null) {{ UMSX_RetirePrivateTimer({v}); {v}=null; }} else ");
    }
    if private {
        code += &format!("if ({v}==null && UMS_LoadInt(k)==1) {{ {v}=TimerCreate(); }} ");
    }
    code + &format!("UMSX_Timer(k,{v},false);")
}

pub fn countdown(plan: &Plan, row: &Row, direct: Option<Vec<String>>) -> Result<String, String> {
    let v = &row.field;
    let mut code = String::new();
    if let Some(args) = direct {
        let owner = args.first().ok_or("missing countdown clock")?;
        let params = args.join(",");
        code = format!(
            r#"if (UMS_LoadBool(k+"Live")) {{ if ({v}<=0 && {owner}!=null) {{ {v}=TimerWindowCreate({params}); }} else if ({v}>0 && {owner}!=null) {{ TimerWindowSetTimer({v},{owner}); }} }} else if ({v}>0) {{ TimerWindowDestroy({v}); {v}=0; }}"#
        );
    } else if let Some(recipe) = plan.windows.get(&row.family) {
        let ctor = window_recipes::guarded(recipe, v)?;
        code = format!(
            r#"if (UMS_LoadBool(k+"Live") && {v}>0 && UMS_LoadInt(k+"WindowBorder")==0 && UMSX_WindowBorder({v})!=0) {{ TimerWindowDestroy({v}); {v}=0; }} if (UMS_LoadBool(k+"Live") && {v}<=0) {{ {ctor} }}"#
        );
        if plan.owned_windows.contains(&row.family) {
            return Ok(code
                + &format!(
                    r#" else if (!UMS_LoadBool(k+"Live")) {{ {v}=UMSF49_RetireWindow(k,{v}); }}"#
                ));
        }
    }
    Ok(code
        + &format!(
            r#" if (!UMS_LoadBool(k+"Live") && {v}>0) {{ TimerWindowShow({v},PlayerGroupAll(),false); }}"#
        ))
}
