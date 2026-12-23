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
        '<Catalog><CUpgrade><EffectArray Reference="Abil,Train,InfoArray[0].Time"/>'
        '<EffectArray><Reference value="Unit,Marine,LifeMax"/></EffectArray>'
        '<EffectArray Reference="unknown"/></CUpgrade></Catalog>')
    local=inventory(Path(work))
    result=compare(base, {"Test":local})
    assert result["mapOnlyClasses"]==["CUnitHero","CUpgrade"]
    assert local["fields"]["CUnitHero"]==["PlaneArray"]
    assert local["upgradeTargets"]=={"Abil.InfoArray":1,"Unit.LifeMax":1,"Unresolved":1}
    (folder/"AbilityData.xml").write_text("<Catalog>")
    assert compare(base, {"Test":inventory(Path(work))})["errorCount"]==1
print("PASS catalog classes, map-only subclasses, upgrade targets and unreadable XML")

from audit_game_data import catalog_writes
from ums_scenario.parser.lexer import tokens, pairs
source = """
bool CatalogFieldValueSet(int x);
bool UMSX_CatalogFieldValueSet(int x) { return CatalogFieldValueSet(x); }
void Shop() {
    // CatalogReferenceModify(0);
    if (UMSX_CatalogFieldValueSet(1)) { CatalogReferenceModify(1); }
    UMSX_libNtve_gf_CatalogFieldValueSetAsReal(1);
    CatalogLinkReplace(1);
}
"""
stream = list(tokens(source))
audit = catalog_writes(stream,pairs(stream))
assert audit["routed"]=={"CatalogFieldValueSet":1,"libNtve_gf_CatalogFieldValueSetAsReal":1}
assert [x["call"] for x in audit["bypass"]]==["CatalogReferenceModify","CatalogLinkReplace"]
assert all(x["owner"]=="Shop" for x in audit["bypass"])
print("PASS emitted catalog routing excludes prototypes, comments and native delegations")
