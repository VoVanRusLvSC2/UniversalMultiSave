from ums_scenario.analysis.catalog_targets import overlaps

code = """
void CatalogReferenceModify(string ref) {}
void Buy(){
    CatalogReferenceModify("Unit,Test,Speed");
    // CatalogReferenceSet("Unit,Test,Speed",1,"2");
    CatalogFieldValueSet(c_gameCatalogUnit, "Test", "Speed", EventPlayer(), "2");
    CatalogReferenceSet("Unit, Test, Speed",2,"3");
    UMSX_CatalogFieldValueModify(c_gameCatalogUnit, UnitGetType(EventUnit()), "Speed", 0,"1", 1);
    CatalogReferenceSet("Unit,"+name+",Speed", 0,"1");
}
"""
row = overlaps(code, {"upgradeEffects":[{"upgrade":"Move","reference":"Unit,Test,Speed"}]})
assert row["parsed"] and row["counts"]==dict(literalOverlap=2,computedEntrySameField=1,computed=1)
assert {s["owner"] for s in row["sites"]}=={"Buy"}
assert row["sites"][0]["candidateUpgrades"]==["Move"]
assert not overlaps(code+"{")["parsed"]
print("PASS AST catalog targets, direct and computed overlaps, aliases, comments and syntax rejection")

from ums_scenario.analysis.catalog_targets import prime_plan
lines, report = prime_plan(code)
assert lines == ['    UMSX_PrimeCatalog(c_gameCatalogUnit,"Test","Speed",0,c_maxPlayers-1);']
assert sum("CatalogReview" in l for l in report) == 2
lines, report = prime_plan('void Test(){CatalogReferenceSet("Effect,Test,Amount",6,"1");}')
assert lines == ['    UMSX_PrimeCatalog(c_gameCatalogEffect,"Test","Amount",6,6);']
assert not prime_plan('void Test(){CatalogReferenceSet("Unit,Test,Cost[0]",6,"1");}')[0]
print("PASS validated numeric candidates, per-seat deduplication and no player re-evaluation")
