"""Exercise the same XML traversal used for installed dependencies and map copies."""
from pathlib import Path
from tempfile import TemporaryDirectory
import sys
sys.path.insert(0,str(Path(__file__).resolve().parents[2]/"tools"))
from audit_game_data import inventory, compare

with TemporaryDirectory() as work:
    folder=Path(work)/"Base.SC2Data"/"GameData"
    folder.mkdir(parents=True)
    (folder/"UnitData.xml").write_text("<Catalog><CUnit><LifeMax/></CUnit></Catalog>")
    base=inventory(Path(work))
    (folder/"UnitData.xml").write_text("<Catalog><CUnitHero><PlaneArray/></CUnitHero></Catalog>")
    (folder/"UpgradeData.xml").write_text(
        '<Catalog><CUpgrade default="1" id="Template"/><CUpgrade id="CostOnly"/><CUpgrade id="Test"><EffectArray Reference="Abil,Train,InfoArray[0].Time"/>'
        '<EffectArray><Reference value="Unit,Marine,LifeMax"/></EffectArray>'
        '<EffectArray Reference="unknown"/></CUpgrade></Catalog>')
    local=inventory(Path(work))
    result=compare(base, {"Test":local})
    assert result["mapOnlyClasses"]==["CUnitHero","CUpgrade"]
    assert local["upgradeIds"]==["CostOnly","Test"]
    assert local["fields"]["CUnitHero"]==["PlaneArray"]
    assert local["upgradeTargets"]=={"Abil.InfoArray":1,"Unit.LifeMax":1,"Unresolved":1}
    (folder/"AbilityData.xml").write_text("<Catalog>")
    assert compare(base, {"Test":inventory(Path(work))})["errorCount"]==1
print("PASS catalog classes, map-only subclasses, upgrade targets and unreadable XML")

from audit_game_data import catalog_writes
from ums_scenario.parser.lexer import tokens, pairs
source = """
bool CatalogFieldValueSet(int x);
void UMSX_CatalogLinkReplace(int a,int b,string c,string d);
void UMSX_LoadFields() {
    CatalogLinkReplace(1,2,"A","B");
    UMSX_CatalogLinkReplace(1,2,"A","B");
}
bool UMSX_CatalogFieldValueSet(int x) { return CatalogFieldValueSet(x); }
void Shop() {
    // CatalogReferenceModify(0);
    if (UMSX_CatalogFieldValueSet(1)) { CatalogReferenceModify(1); }
    UMSX_libNtve_gf_CatalogFieldValueSetAsReal(1);
    CatalogLinkReplace(1);
    UMSX_CatalogLinkReplace(1,2,"A","B");
}
"""
stream = list(tokens(source))
audit = catalog_writes(stream,pairs(stream))
assert audit["routed"]=={"CatalogLinkReplace":1,"CatalogFieldValueSet":1,"libNtve_gf_CatalogFieldValueSetAsReal":1}
assert [x["call"] for x in audit["bypass"]]==["CatalogReferenceModify","CatalogLinkReplace"]
assert all(x["owner"]=="Shop" for x in audit["bypass"])
print("PASS emitted catalog routing excludes prototypes, comments and native delegations")

with TemporaryDirectory() as work:
    folder=Path(work)/"Base.SC2Data"
    folder.mkdir()
    (folder/"Extra.xml").write_text(
        '<Catalog><CAbilTrain><InfoArray index="1"><Time value="2"/>'
        '<Resource Minerals="50"/></InfoArray></CAbilTrain>'
        '<CUpgrade><EffectArray Reference="Abil, Train, InfoArray[1].Time"/>'
        '<EffectArray Reference="Abil,Train,"/></CUpgrade></Catalog>')
    (folder/"Layout.xml").write_text("<Layout>")
    audit=inventory(Path(work))
    assert audit["catalogFiles"]==1 and not audit["errors"]
    assert audit["upgradePaths"]=={"Abil.InfoArray[1].Time":1}
    assert audit["upgradeTargets"]["Unresolved"]==1
    assert "InfoArray.Time" in audit["fieldPaths"]["CAbilTrain"]
    assert "InfoArray.Resource.@Minerals" in audit["fieldPaths"]["CAbilTrain"]
    (folder/"Broken.xml").write_text("<Catalog>")
    assert len(inventory(Path(work))["errors"])==1
print("PASS custom catalog names, nested DATA paths and indexed upgrade targets")

with TemporaryDirectory() as work:
    catalog = Path(work)/"UpgradeData.xml"
    catalog.write_text('<Catalog><CUnit><LifeMax/></CUnit><CUpgrade><EffectArray Reference="Unit,A,LifeMax"/></CUpgrade></Catalog>')
    base = inventory(Path(work))
    catalog.write_text('<Catalog><CUnit><LifeMax/><Speed/></CUnit><CUpgrade id="Custom" parent="P">'
                       '<EffectArray Reference="Unit,B,LifeMax"/>'
                       '<EffectArray index="7" Reference="Unit,B,Weapons[2].Range"/>'
                       '<EffectArray index="9" removed="1" Reference="Unit,B,Retired"/>'
                       '<EffectArray index="10" removed="0"/></CUpgrade></Catalog>')
    local = inventory(Path(work))
    delta = compare(base, {"map":local})["differences"]["map"]
    assert delta["additionalFields"]=={"CUnit":["Speed"]}
    assert delta["additionalUpgradeEffects"]==[dict(source="UpgradeData.xml", upgrade="Custom",
        parent="P", index="7", ordinal=1, reference="Unit,B,Weapons[2].Range", target="Unit.Weapons")]
    assert [row["index"] for row in delta["unresolvedUpgradeEffects"]]==["10"]
    assert "Unit.Retired" not in local["upgradeTargets"]
    assert [r["index"] for r in local["removedEffects"]]==["9"]
    assert [r["index"] for r in delta["indexedWithoutReference"]]==["10"]
    assert delta["additionalFieldPaths"]["CUnit"]==["Speed"]
    del base["fieldPaths"]
    assert compare(base, {"m":local})["differences"]["m"]["additionalFieldPaths"] is None
print("PASS per-map class fields, exact upgrade targets, removal and inherited indices")

from audit_game_data import TECH_WRITERS, WRITERS
from ums_scenario.analysis.actions import ACTION_IDS
from ums_scenario.analysis.state_effects import PROPERTIES
assert WRITERS <= PROPERTIES.keys() and all(PROPERTIES[name][1] for name in WRITERS)
assert TECH_WRITERS <= ACTION_IDS.keys() and TECH_WRITERS <= PROPERTIES.keys()
for name in TECH_WRITERS:
    sample=f"""
    void {name}(int p);
    void UMSX_{name}(int p) {{ {name}(p); }}
    void UMSX_TechSet() {{ {name}(1); }}
    void Change() {{ UMSX_{name}(1); {name}(2); }}
    """
    stream=list(tokens(sample))
    row=catalog_writes(stream,pairs(stream))
    assert row["routed"]=={name:1}
    assert [x["owner"] for x in row["bypass"]]==["Change"]
print("PASS technology permission audit distinguishes map writes, native wrappers and rollback")

source = '''
native void TechTreeUpgradeAddLevel(int p, string name, int delta);
void libA55E0401_gf_GuiPlayers(bool lp_save){ TechTreeUpgradeAddLevel(libA55E0401_gv_ums_dest[lv_p],lv_id,lv_level); }
void ums_players(bool save){ TechTreeUpgradeAddLevel(ums_dest[p],id,level); }
void Shop(){
    TechTreeUpgradeAddLevel(0,"A",1);
    TechTreeUpgradeAddLevel(2,"B",-1);
    TechTreeUpgradeAddLevel(Choose(i,j),table[Index(i,j)].name,Delta(a,b));
}
'''
stream=list(tokens(source))
audit=catalog_writes(stream,pairs(stream))
assert [r['scope'] for r in audit['upgrades']]==['neutral','slot','expression']
assert audit['upgrades'][-1]['arguments']==['Choose(i,j)','table[Index(i,j)].name','Delta(a,b)']
assert not audit['bypass'] and not audit['routed']
print('PASS upgrade level audit distinguishes recipients and retains nested argument boundaries')

from audit_game_data import upgrade_path_delta
base_paths = {"upgradePaths": {"Behavior.Modification.WeaponArray[0].Link": 2,
                              "Unit.LifeMax": 3}}
map_paths = {"upgradePaths": {"Behavior.Modification.WeaponArray[0].Link": 1,
                             "Behavior.Modification.WeaponArray[Turret].Link": 4,
                             "Behavior.Modification.WeaponArray[1].Count": 2,
                             "Unit.LifeMax[0]": 1}}
assert upgrade_path_delta(base_paths, map_paths) == {
    "newPaths": {"Behavior.Modification.WeaponArray[1].Count": 2, "Unit.LifeMax[0]": 1},
    "indexVariants": {"Behavior.Modification.WeaponArray[Turret].Link": 4}}
assert upgrade_path_delta({}, map_paths) is None
print("PASS DATA nested upgrade leaves, array shape changes and index variants")

import json
from audit_game_data import unreviewed_actions, UNTRACKED_TECH
signatures=json.loads((Path(__file__).resolve().parents[1]/"ums_scenario/catalog/signatures.json").read_text("utf8"))
assert not unreviewed_actions(signatures)
assert unreviewed_actions({"CatalogNew":{"editor97563":["void"]}})==["CatalogNew"]
assert unreviewed_actions({"TechTreeNew":{"guiFlags":["Action"]}})==["TechTreeNew"]
sample="""
native void TechTreeUnitHelpDefault(int player, bool flag);
void Settings(){
    TechTreeUnitHelpDefault(1,false);
    TechTreeUnitHelp(1,"A",true);
    if (TechTreeGetProduceCap(1,"A",0)>0) { TechTreeSetProduceCap(1,"A",0,2); }
}
"""
stream=list(tokens(sample))
unknown=catalog_writes(stream,pairs(stream))["untracked"]
assert [x["call"] for x in catalog_writes(stream,pairs(stream))["bypass"]]==["TechTreeSetProduceCap"]
assert len(unknown)==2 and {r["call"] for r in unknown}==set(UNTRACKED_TECH)
assert all(r["owner"]=="Settings" and r["reason"] for r in unknown)
print("PASS catalog and tech action inventory flags untracked writes and checks production limit routing")

from audit_game_data import upgrade_dependencies
def effect(source,ref):
    return dict(source=source,upgrade="A",reference=ref)

dep=upgrade_dependencies([dict(arguments=["p",arg,"1"]) for arg in
    ['"A"','"B"','"Missing"','"A"+"B"', 'Lookup(p)', '"A"']]+[dict(arguments=["p"])],
    dict(upgradeIds=["A","B"],upgradeEffects=[effect("base","Unit,Hero,LifeMax")]),
    dict(upgradeIds=["A"],upgradeEffects=[effect("map","Abil,Train,InfoArray[0].Time"),effect("map","")]))
assert dep["counts"]==dict(local=2,installed_candidate=1,missing_literal=1,computed=2,invalid_arity=1)
assert dep["links"]["A"]["targets"]==[("Abil","Train","InfoArray[0].Time"),("Unit","Hero","LifeMax")]
assert dep["links"]["A"]["incompleteReferences"]==1
assert len(dep["sites"])==7 and not dep["links"]["B"]["targets"]
print("PASS emitted upgrade dependencies distinguish local, installed, missing and computed links without assuming overlay order")

from audit_game_data import selector_candidates
ids={"Hero1","Hero01","Hero-3","HeroTwo","Hero2X","Hero-1X"}
assert selector_candidates('(("Hero"+IntToString((reward-17))))',ids)==["Hero-3","Hero1"]
assert selector_candidates('("Hero"+IntToString(n))+"X"',ids)==["Hero-1X","Hero2X"]
assert selector_candidates('"Hero"+Unknown(id)',ids) is None
assert selector_candidates('"Hero"; Dangerous(); return "Hero"',ids) is None
assert selector_candidates('IntToString(n)',ids) is None
assert dep["computedCandidates"]=={'"A"+"B"':[], "Lookup(p)":None}
print("PASS Recovery AST enumerates catalog selector candidates without evaluating arguments or assuming closed dependencies")

from audit_game_data import script_dependencies
with TemporaryDirectory() as temp:
    root=Path(temp)
    (root/"MapScript.galaxy").write_text('void Buy(){TechTreeUpgradeAddLevel(p,"Level"+IntToString(rank),1);}')
    installed=dict(upgradeIds=["Level1","Level-0","Level2147483648"],upgradeEffects=[])
    local=dict(upgradeIds=["Level2"],upgradeEffects=[])
    data=script_dependencies(root,installed,local)["dependencies"]
    assert data["computedCandidates"]=={'"Level"+IntToString(rank)':["Level1","Level2"]}
    assert data["counts"]=={"computed":1} and data["sites"][0]["owner"]=="Buy"
print("PASS map script and DATA integration keeps computed selectors distinct from resolved literals")

stream=list(tokens("""
void Purchase(){TechTreeUpgradeAddLevel(1,"A",1);}
void TechTreeUpgradeAddLevel(int p,string id,int level){CatalogLinkReplace(p,3,"A","B");}
"""))
journal=catalog_writes(stream,pairs(stream))
assert not journal["upgrades"] and journal["shadowed"]==[dict(owner="Purchase",line=2,call="TechTreeUpgradeAddLevel")]
assert journal["bypass"]==[dict(owner="TechTreeUpgradeAddLevel",line=3,call="CatalogLinkReplace")]
print("PASS emitted script audit distinguishes a local same-name body and its actual nested native action")

with TemporaryDirectory() as work:
    catalog=Path(work)/"GameData.xml"
    catalog.write_text('<Catalog><CUnit/><SExisting/></Catalog>')
    base=inventory(Path(work))
    catalog.write_text('<Catalog><CUnit><CardLayouts index="0">'
                       '<LayoutButtons removed="1" index="0"/><LayoutButtons removed="true"/>'
                       '<LayoutButtons removed="0"/></CardLayouts></CUnit>'
                       '<CUpgrade id="Deleted" removed="1"/><SExtra/></Catalog>')
    row=inventory(Path(work))
    result=compare(base, {"custom":row})
    assert result["mapOnlyStructures"]==["SExtra"]
    assert row["removalPaths"]=={"CUnit":{"CardLayouts.LayoutButtons":2},"CUpgrade":{"<entry>":1}}
    assert row["unindexedRemovals"]=={"CUnit":{"CardLayouts.LayoutButtons":1}}
    assert row["upgradeIds"]==[]
print("PASS DATA nested removal directives, entry tombstones and map-only structures")

from audit_game_data import compare_game_copy
with TemporaryDirectory() as work:
    src,game,mod=[Path(work)/name for name in ("source","game","mod")]
    lamp=Path("Base.SC2Data/GameData/LightData.xml")
    for d in (src,game,mod):
        (d/lamp).parent.mkdir(parents=True)
    (mod/lamp).write_text('<Catalog><CLight id="Extra"/></Catalog>')
    (game/lamp).write_text('<Catalog><CLight id="Extra"/></Catalog>')
    a='<CUnit id="A" parent="Base"><AbilArray index="1" removed="1"/></CUnit>'
    b='<CUnit id="B"/>'
    (src/"UnitData.xml").write_text("<Catalog>"+a+b+"</Catalog>")
    for text,expected in [(a+b,[]),(b+a,["unitdata.xml"]),(a.replace("Base","Other")+b,["unitdata.xml"])]:
        (game/"UnitData.xml").write_text("<Catalog>"+text+"</Catalog>")
        assert compare_game_copy(src,game,mod)==expected
    (game/lamp).write_text('<Catalog><CLight id="Fake"/></Catalog>')
    assert lamp.as_posix().lower() in compare_game_copy(src,game,mod)
print("PASS game copy rejects changed DATA parents, ordering and substitute light definitions")

from audit_game_data import USER_ACTIONS
assert len(USER_ACTIONS)==26 and USER_ACTIONS.issubset(signatures)
assert unreviewed_actions({"UserDataNew":{"sdk":["void"]}})==["UserDataNew"]
print("PASS editor CUser mutation inventory includes typed writes, load, reset and external bank saves")
