"""Prepare an isolated Station regression fixture. Never ship this driver with a map."""
from argparse import ArgumentParser
from pathlib import Path
import re
import shutil

TEMPLATES = Path(__file__).with_name("probes")


def template(suffix=""):
    return (TEMPLATES / f"station{suffix}.galaxy").read_text(encoding="utf-8")


def instrument(source, tag, fresh):
    if not re.fullmatch(r"[a-zA-Z0-9]{1,24}", tag):
        raise ValueError("Expected a short alphanumeric probe bank suffix")
    # These are deliberately fixture-specific assertions, independent of production UMS.
    anchors = ("void InitMap () {", "    TriggerAddEventMapInit(gt_UMSStart);",
               "unit uwEntry63;", 'TriggerExecute(uwMap[63],false,false);')
    if any(source.count(s) != 1 for s in anchors[:3]) or anchors[3] in source:
        raise ValueError("Unexpected Station revision or instrumented map")
    funcs = [s for s in source.split("\n}") if "TechTreeUpgradeAddLevel(6," in s]
    if len(funcs) != 12:
        raise ValueError("Expected 12 shop actions")
    purchases, readings, grants = [], [], []
    for i, fn in enumerate(funcs):
        actions = ("PlayerModifyPropertyInt(EventPlayer(),", "TechTreeUpgradeAddLevel(6,",
                   "UMSX_DialogControlSetEnabled(")
        body = "\n".join(line for line in fn.splitlines() if line.strip().startswith(actions))
        control = re.search(r"UMSX_DialogControlSetEnabled\((\w+),", body)
        links = re.findall(r'TechTreeUpgradeAddLevel\(6, "([^"]+)"', body)
        if not control or not links or actions[0] not in body:
            raise ValueError(f"Shop action {i} has changed")
        purchases.append(template("_buy").replace("@N@", str(i)).replace(
            "@BODY@", body.replace("EventPlayer()", "1")))
        grants.extend(links)
        for j, link in enumerate(links[1:], 1):
            readings.append(template("_grant").replace("@N@", str(i)).replace(
                "@J@", str(j)).replace("@LINK@", link))
        readings.append(template("_read").replace("@N@", str(i)).replace(
            "@CONTROL@", control[1]).replace("@LINK@", links[0]))
    if len(set(grants)) != 18 or len(grants) != 18:
        raise ValueError("Expected 18 separate upgrade grants")
    driver = template().replace("@SCENARIO@\n", template("_fresh" if fresh else "_save"))
    driver = driver.replace("BUY", "".join(purchases)).replace("MARK", "".join(readings))
    driver = driver.replace("ProbeTAG", "Probe" + tag)
    source = source.replace(anchors[0], driver + anchors[0])
    return source.replace(anchors[1], anchors[1] + '\n    TriggerAddEventMapInit(TriggerCreate("ArcRun"));')


if __name__ == "__main__":
    cli = ArgumentParser(description=__doc__)
    cli.add_argument("components", type=Path, help="UMS test build with a dedicated offline map ID")
    cli.add_argument("destination", type=Path)
    cli.add_argument("tag")
    cli.add_argument("--fresh", action="store_true", help="Load only, after the first run")
    args = cli.parse_args()
    if args.destination.resolve().is_relative_to(args.components.resolve()):
        cli.error("Use a separate destination")
    script = (args.components / "MapScript.galaxy").read_text(encoding="utf-8-sig")
    result = instrument(script, args.tag, args.fresh)
    shutil.copytree(args.components, args.destination)
    with (args.destination / "MapScript.galaxy").open("w", encoding="utf-8", newline="\n") as out:
        out.write(result)
