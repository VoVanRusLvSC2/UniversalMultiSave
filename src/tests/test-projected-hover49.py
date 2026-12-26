"""A wildcard hover listener must resolve the current control after ID changes."""
from ums_scenario.verification.click_routes import describe, verify_click_routes
from ums_scenario.parser.lexer import tokens, pairs

callback="""bool OnClick(bool conditions,bool actions){
    if (EventDialogControl()==gv_menu.box[2]) { grant(); }
    return true;
}"""
listen="TriggerAddEventDialogControl(gt_click,c_playerAny,c_invalidDialogControlId,c_triggerControlEventTypeClick);"
source="""struct Menu { int[4] box; };
Menu gv_menu;
trigger gt_click;
""" +callback+'\nvoid InitMap(){gt_click=TriggerCreate("OnClick");'+listen+'}'
rows=["LiveControl48\tControl\tgv_menu.box[i0]\tgv_window\tc_triggerControlTypeButton"]

for event in ["MouseEnter","MouseExit"]:
    script=source.replace("c_triggerControlEventTypeClick","c_triggerControlEventType"+event)
    report=rows.copy()
    fields={"gv_menu.box[i0]"}
    describe(script,{"gt_click":"OnClick"},fields,report,fields)
    assert len(report)==2 and "ProjectedPointer49" in report[-1],report
    def verify(text):
        stream=list(tokens(text))
        return verify_click_routes(stream,pairs(stream),report)
    from ums_scenario.verification.graph_controls import verified_routes
    mixed = report + ["ChildClick49\tControl\tgv_other\tgt_other\tOther"]
    assert verified_routes(mixed, projected_only=True) == {("gv_menu.box[i0]", "OnClick")}
    assert verify(script)==1
    for damaged in (script.replace(event,"Click"),script.replace("TriggerAddEventDialogControl(",listen.replace("TypeClick","Type"+event)+"TriggerAddEventDialogControl("),script.replace("box[2]","box[1]"),
                    script.replace("c_invalidDialogControlId","7"),
                    script.replace("c_playerAny","1")):
        try:
            verify(damaged)
        except ValueError:
            continue
        raise AssertionError(damaged)
print("PASS projected hover subscriptions require exact event, wildcard audience and slot")
