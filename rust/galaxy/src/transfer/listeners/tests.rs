use super::*;
use crate::inventory::policy::Field;

fn batch() -> replay::Batch {
    replay::Batch {
        guard: "run".into(),
        ops: [
            "clear run inverted",
            "create area[0] rect 0 1 2 3",
            "bind area[0] a true",
            "bind area[0] z false",
            "bind area[0] a false",
            "vacant area[1]",
        ]
        .iter()
        .map(|s| s.split_whitespace().map(String::from).collect())
        .collect(),
        handlers: vec![("z".into(), "Last".into()), ("a".into(), "First".into())],
    }
}

#[test]
fn initial_shape_requires_a_unique_owned_scalar_and_literal_coordinates() {
    let mut plan = batch();
    plan.guard = "stage.run".into();
    plan.ops.pop();
    for op in &mut plan.ops {
        op[1] = if op[0] == "clear" {
            "stage.run"
        } else {
            "stage.pad"
        }
        .into();
    }
    let keys = HashMap::from([("stage.pad".into(), 55)]);
    let row = |s: &str| s.split_whitespace().map(String::from).collect::<Vec<_>>();
    for invalid in [
        "initial other.pad rect 1 2 3 4",
        "initial stage.bad rect 1 2 3 4",
        "initial stage.pad rect 1 2 3 F()",
        "initial stage.pad circle 1 2",
    ] {
        plan.ops.push(row(invalid));
        assert!(plan.render(1, &keys, true).is_err());
        plan.ops.pop();
    }
    let init = row("initial stage.pad rect -4 -3 -2 -1");
    plan.ops.push(init.clone());
    let code = plan.render(1, &keys, true).unwrap();
    assert!(code.contains("if (stage.pad==null)"));
    assert!(!code.contains("stage.pad=null;"));
    assert_eq!(code.matches("stage.pad=umsbArea1;").count(), 2);
    assert_eq!(code.matches("RegionGetBoundsMin(umsbArea1)").count(), 2);
    assert!(code.find("RegionRect(-4,-3,-2,-1)") < code.find("TriggerDestroy(z)"));
    plan.ops.push(init);
    assert!(plan.render(1, &keys, true).is_err());
}

#[test]
fn independent_factory_and_subscription_order() {
    let plan = batch();
    let code = plan
        .render(1, &HashMap::from([("area[0]".into(), 55)]), true)
        .unwrap();
    assert!(code.find("TriggerCreate(\"Last\")") < code.find("TriggerCreate(\"First\")"));
    assert_eq!(code.matches("TriggerCreate(").count(), 2);
    assert_eq!(code.matches("TriggerAddEventUnitRegion(").count(), 3);
    assert!(
        code.find("(a,null,area[0],true)").unwrap() < code.find("(z,null,area[0],false)").unwrap()
    );
    assert!(code.contains("if (umsbNew1==null) { TriggerDestroy(umsbNew0); return false; }"));
    assert!(code.contains("TriggerDestroy(umsbNew0); TriggerDestroy(umsbNew1);"));
    assert!(
        code.find("TriggerIsEnabled(umsbNew1)").unwrap() < code.find("TriggerDestroy(z)").unwrap()
    );
    assert!(code.contains("DataTableGetTrigger(true,\"UMS.eventRegion.FirstOwner\")==a)"));
    assert!(code.contains("bool absent=!run;"));
    assert!(code.contains("if (area[1]!=null)"));
    assert!(code.contains("UMS.listen50.1.3.T"));
    assert!(code.contains("UMS.eventRegion.FirstMany\")!=true"));
}

#[test]
fn reject_ambiguous_replay() {
    let mut plan = batch();
    let keys = HashMap::from([("area[0]".into(), 55)]);
    assert!(plan.render(1, &HashMap::new(), false).is_err());
    plan.ops.swap(1, 2);
    assert!(plan.render(1, &keys, false).is_err());
    plan.ops.swap(1, 2);
    plan.handlers.pop();
    assert!(plan.render(1, &keys, false).is_err());
}

#[test]
fn require_whole_array_and_exclusive_handlers() {
    let mut plan = batch();
    let fields = [
        ("run", "bool"),
        ("a", "trigger"),
        ("z", "trigger"),
        ("area[i0]", "region"),
    ]
    .into_iter()
    .map(|(path, kind)| Field {
        path: path.into(),
        kind: kind.into(),
        axes: if kind == "region" {
            vec![("i0".into(), "2".into())]
        } else {
            vec![]
        },
    })
    .collect();
    let mut facts = ownership::Inventory::new(fields, Names::new(), Names::new());
    let last = plan.ops.pop().unwrap();
    assert!(facts.candidate(&plan.ops, &[]).is_none());
    plan.ops.push(last);
    assert!(facts.candidate(&plan.ops, &["Other(area);"]).is_none());
    let choice = facts.candidate(&plan.ops, &[]).unwrap();
    assert!(facts.commit(&choice, vec![]).is_none());
    assert_eq!(
        facts.commit(&choice, plan.handlers.clone()),
        Some(plan.handlers)
    );
    assert!(facts.candidate(&plan.ops, &[]).is_none());
    assert!(!ownership::unshadowed(&["RegionCircle".into()]));
}

#[test]
fn receipt_matches_exact_ast_site_after_unicode() {
    let source = "// 🚀\nvoid Init(){TriggerAddEventUnitRegion(owner,null,r,true);}";
    let mut plan = batch();
    plan.handlers = vec![("owner".into(), "On".into())];
    plan.ops = vec![vec![
        "bind".into(),
        "r".into(),
        "owner".into(),
        "true".into(),
    ]];
    let plans = [plan];
    let targets = observation::targets(&plans, &[], &Names::new()).unwrap();
    let at = source[..source.find(observation::EVENT).unwrap()]
        .chars()
        .count();
    let run = |p| {
        observation::observe(
            &[observation::Component {
                source,
                calls: [p].into(),
            }],
            &plans,
            &[],
            &targets,
        )
        .unwrap()
    };
    assert!(run(at + 1).text.is_empty());
    assert_eq!(run(at).batches, [1]);
    assert!(run(at).text[0].1.contains("UMS.listen50.1.1.T"));
}

#[test]
fn circle_occurrences_must_match_including_duplicates() {
    let call = "TriggerAddEventUnitRegion(t,null,RegionCircle(p,1.0),true);";
    let run = |count| {
        let runtime = format!("void F(){{{}}}", call.repeat(count));
        let input = circles::Inputs {
            calls: runtime
                .match_indices(observation::EVENT)
                .map(|(pos, _)| pos)
                .collect(),
            plans: BTreeMap::from([(
                "t".into(),
                (
                    "On".into(),
                    vec![vec!["p".into(), "1.0".into(), "true".into()]; 2],
                ),
            )]),
            libraries: vec![],
            private: Names::new(),
            included: Names::new(),
            reserved: Names::new(),
        };
        input.instrument(&runtime, |_, _, _| Ok(false)).unwrap()
    };
    assert!(run(1).is_none());
    assert!(run(3).is_none());
    let (text, plans) = run(2).unwrap();
    assert_eq!(plans.len(), 1);
    assert_eq!(text.matches("UMSC47_Circle1(p,1.0)").count(), 2);
}
