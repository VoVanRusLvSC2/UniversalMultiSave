"""Key instrumentation must target the actual expression exactly once."""
from ums_scenario.frontend.calls import calls
from ums_scenario.presentation import index_table_names

for key in ["key", 'Next("a,b", ids[Seat(i,j)])', 'StringToText("🚀")']:
    for trivia in [f"/* , {key} */ ", f"// {key}\n  ", ""]:
        source = f"DataTableSetInt(true, {trivia}{key} /* end */, Value());"
        expected = f"DataTableSetInt(true, {trivia}UMSX_TableKey({key}) /* end */, Value());"
        assert index_table_names(source) == expected
        assert index_table_names(expected) == expected
        call, = calls(source, prefix="DataTableSet")
        assert tuple(source[a:b] for a,b in call.spans) == call.args
        assert call.args[1] == key

unrelated = """// DataTableSetInt(true, key, 0);
DataTableSetInt(false, key, 0);
DataTableSetString(true, "UMS.Log", "DataTableSetInt(true, key, 0)");
"""
assert index_table_names(unrelated) == unrelated
batch = "\n".join(f"DataTableSetInt(true, /* key{i} */ key{i}, 0);" for i in range(500))
assert index_table_names(batch) == "\n".join(
    f"DataTableSetInt(true, /* key{i} */ UMSX_TableKey(key{i}), 0);" for i in range(500))
