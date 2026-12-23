"""Parallel component reads preserve deterministic results and surface I/O errors."""
from pathlib import Path
from tempfile import TemporaryDirectory
from ums_scenario.undo import component_hashes, digest
from ums_scenario.frontend.recovery_ast import index

with TemporaryDirectory() as folder:
    root=Path(folder)
    left={}
    right={}
    for i in range(137):
        name=str(i)
        path=root/name
        path.write_bytes(bytes([i])*i)
        if i%7:
            left[name]=path
        if i%11:
            right[name]=path if i%3 else root/"0"
    for a,b in [({},{}),({"a":root/"1"},{}),(left,right),(right,left)]:
        expected=[(k,digest(a.get(k)),digest(b.get(k))) for k in sorted(a.keys()|b.keys())]
        assert list(component_hashes(a,b))==expected
    right["z"]=root/"not-found"
    try:
        list(component_hashes(left,right))
    except FileNotFoundError:
        pass
    else:
        raise AssertionError("Unreadable component accepted")
print("PASS bounded component verification across multiple batches, missing sides and read failure")

source='// 😀🚀\nvoid One(){ Run("🎯🎯"); Next(); }'
tree=index(source)
assert not tree["errors"]
assert [source[start:end] for start,end,*_ in tree["calls"]]==['Run("🎯🎯")','Next()']
print("PASS adjacent non-BMP characters preserve call boundaries")
