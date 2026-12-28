"""Map-side lists start empty during reconstruction and are populated by the seat journal."""
from collections import Counter
from ums_scenario.fields import generate
from ums_scenario.parser.lexer import tokens, pairs
from ums_scenario.presentation import observe_actions
from ums_scenario.verification.registered_controls import verify


def constructor(kind, position, count):
    steps = ['DialogControlAddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Row/%s"));' % i
             for i in range(count)]
    steps.append('DialogControlSelectItem(DialogControlLastCreated(),PlayerGroupAll(),1);')
    steps.insert(position, 'gv_menu=DialogControlLastCreated();')
    return """
int gv_menu;
int gv_window;
void Make() {
    DialogCreate(500,500,c_anchorCenter,0,0,false);
    gv_window=DialogLastCreated();
    DialogControlCreate(DialogLastCreated(),c_triggerControlType%s);
    DialogControlSetVisible(DialogControlLastCreated(),PlayerGroupAll(),true);
    DialogControlSetSize(DialogControlLastCreated(),PlayerGroupAll(),240,330);
    DialogControlSetPosition(DialogControlLastCreated(),PlayerGroupAll(),c_anchorTop,0,36);
    %s
    DialogControlCreate(DialogLastCreated(),c_triggerControlTypeSlider);
}
int Pick(int p) { return DialogControlGetSelectedItem(gv_menu,p); }
""" % (kind, "\n    ".join(steps))


def check(text, rows):
    stream = list(tokens(text))
    verify(stream, pairs(stream), rows)


def rejected(text, rows):
    try:
        check(text, rows)
    except ValueError:
        return
    raise AssertionError("broken list accepted")


for kind, count in (("Pulldown", 2), ("ListBox", 25)):
    for position in (0, 1, count, count+1):
        script = constructor(kind,position,count)
        code, report = generate(script, [], [], expanded=True)
        assert "Supported\tControl\tgv_menu\tBuilder stock control." in report, report[:500]
        assert "Row/0" not in code and "UMSX_AddItem(" not in code
        assembled = observe_actions(script, {}, Counter(), {})+"\n"+code
        rows = report.splitlines()
        check(assembled, rows)
        # A leading extra row is unsafe even when the expected rows all
        # follow the assignment. A matching suffix cannot prove the count.
        if position==0:
            for column in (3,5):
                edited = list(rows)
                i = next(i for i,row in enumerate(rows) if row.startswith("BuilderRows50\t"))
                parts = rows[i].split("\t")
                parts[column] = "0"+parts[column]
                edited[i] = "\t".join(parts)
                rejected(assembled,edited)
            claim = "gv_menu=DialogControlLastCreated();"
            extra = 'UMSX_AddItem(DialogControlLastCreated(),PlayerGroupAll(),StringExternal("Extra"));'
            rejected(assembled.replace(claim,extra+claim,1), rows)
        rejected(assembled, [r for r in rows if not r.startswith("BuilderRows50\t")])
        for before, after in (("Row/1\"", "Row/0\""), ("UMSX_AddItem(", "DialogControlAddItem("),
                              ("All(),1);", "All(),2);"), ("ListCapture(k,gv_menu,", "ListCapture(k,wrong,"),
                              ("Missing list label","Bad list label"), ("gv_menu=DialogControlLastCreated();", "wrong=DialogControlLastCreated();")):
            assert before in assembled, before
            rejected(assembled.replace(before,after,1), rows)

bad = constructor("ListBox",3,2)
for before, after in (("StringExternal", "BuildLabel"), ("DialogLastCreated(),c_triggerControlTypeSlider",
                      "DialogControlLastCreated(),c_triggerControlTypeSlider"), ("PlayerGroupAll()", "PlayerGroupSingle(2)"),
                      ("return DialogControlGetSelectedItem(gv_menu,p);", "return Unknown(gv_menu,p);"),
                      ("gv_menu=DialogControlLastCreated()", "Wait(1.0,c_timeGame);gv_menu=DialogControlLastCreated()")):
    assert before in bad
    _, report = generate(bad.replace(before,after), [], [], expanded=True)
    assert "BuilderRows50\t" not in report, after
print("PASS map-side list constructors, exact row ordering and selection, guard corruption and hidden cursor reads")


for kind in ("ListBox", "Pulldown"):
    script = constructor(kind,0,3).replace("gv_menu=DialogControlLastCreated();", "")
    pos = script.index("DialogControlSetVisible")
    script = script[:pos]+"gv_menu=DialogControlLastCreated();\n    "+script[pos:]
    script = script.replace("c_anchorTop,0,36", "c_anchorTop,0,-36")
    code, report = generate(script, [], [], expanded=True)
    assert "Supported\tControl\tgv_menu\tBuilder stock control." in report, report[:500]
    rows = report.splitlines()
    assembled = observe_actions(script, {}, Counter(), {})+"\n"+code
    check(assembled, rows)
    rejected(assembled, [r for r in rows if not r.startswith("ListLayout50\t")])
    rejected(assembled.replace("240,330","240,331"), rows)
    rejected(assembled, rows+[next(r for r in rows if r.startswith("ListLayout50\t"))])
print("PASS early builder publication and signed layout offsets")
