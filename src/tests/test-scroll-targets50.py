"""Validate scroll capture at the actual target and only within one loop."""
from ums_scenario.compiler.visual_waits import pin_scroll_controls as pin

getter = "DialogControlLastCreated()"
position = f"DialogControlSetPosition({getter}, PlayerGroupAll(), 1, 0, i);"
loop = "while (true) {\n " + position + "\n Wait(0.03,c_timeReal);\n}"
prefix = '// 🌗\ntextValue = StringToText("DialogControlLastCreated()");\n'
for header in ["while (true)", "for (i=1; i<=80; i+=1)", "for (\n; i<10;\n i+=1)"]:
    source = prefix + "    " + loop.replace("while (true)", header)
    output, decl = pin(source, "")
    key = "uwScrollControl" + str(len(prefix))
    assert decl.strip() == f"int {key};", decl
    assert output == prefix + f"{key}={getter};\n    " + source[len(prefix)+4:].replace(getter,key)

for bad in [
    loop.replace("true", "NextDialog()"),
    loop.replace("Wait(", "Other(); Wait("),
    loop.replace("Wait(", "if (flag) Wait("),
    loop.replace("PlayerGroupAll()", "Players()"),
    loop.replace("i);", getter+");"),
    "if (ready) " + loop,
    "// " + loop.replace("\n"," "),
    loop.replace("Wait(0.03,c_timeReal);", 's="Wait(0.03,c_timeReal);";'),
]:
    assert pin(bad,"")== (bad,""),bad
annotated = loop.replace(getter,"DialogControlLastCreated /* stay */ ( )")
result, _ = pin(annotated,"")
assert "/* stay */" in result and "Position(uwScrollControl0" in result
assert result.count(getter)==1
result, decl = pin(loop+"\n"+loop,"")
assert decl.count("int uwScrollControl")==2 and result.count(getter)==2
assert pin(loop,"int uwScrollControl0;")== (loop,"int uwScrollControl0;")
print("Checked AST loop headers, targets, trivia, shadow calls and offsets")
