"""Exercise numeric UserData routines extracted from a packed game copy.

Private input stays local. Counts refer to simulated XML layouts, including
a second permutation without the implicit default instance.
"""
from pathlib import Path
import argparse
import json
import re
import xml.etree.ElementTree as ET

import mpyq
import quickjs


def exercise(source, xml, passes=100):
    declarations = {}
    for item in ET.fromstring(xml).findall("CUser"):
        ids = [row.get("Id") or row.find("Id").get("value") for row in item.findall("Instances")]
        for field in item.findall("Fields"):
            def value(k):
                child=field.find(k)
                return field.get(k) or (child.get("value") if child is not None else None)
            if field.find("Flags[@index='Modifiable'][@value='1']") is not None:
                declarations[item.get("id"),value("Id")] = (ids,int(value("Count") or 1),value("Type"))
    vm=quickjs.Context()
    vm.eval("""
    let ids, width, bank, cells, writes;
    const IntToString=String;
    const UserDataInstanceCount=()=>ids.length;
    const UserDataInstance=(_,i)=>ids[i-1];
    const UserDataFieldValueCount=()=>width,UserDataFieldIsModifiable=()=>true;
    const UserDataFieldType=()=>4;
    const UMS_SaveInt=(k,v)=>bank[k]=v,UMS_SaveReal=UMS_SaveInt,UMS_SaveString=UMS_SaveInt;
    const UMS_LoadInt=k=>bank[k],UMS_LoadReal=UMS_LoadInt,UMS_LoadString=UMS_LoadInt;
    function cell(t,s,f,j){
        if(!ids.includes(s)||j<1||j>width)throw Error("cell outside layout");
        return JSON.stringify([t,s,f,j]);
    }
    function UserDataGetInt(t,s,f,j){return cells[cell(t,s,f,j)];}
    function UserDataSetInt(t,s,f,j,v){writes++;cells[cell(t,s,f,j)]=v;}
    const UserDataGetFixed=UserDataGetInt,UserDataSetFixed=UserDataSetInt;
    function check(fn,key,t,f,names,count,steps){
        ids=names;width=count;bank={};cells={};writes=0;
        for(const s of ids) for(let j=1;j<=width;j++)cells[cell(t,s,f,j)]=j===1?0:j;
        const original=JSON.stringify(cells);
        if(!fn(key,t,f,0))throw Error("capture");
        for(let i=0;i<steps;i++){
            for(const k in cells)cells[k]+=10;
            if(!fn(key,t,f,1)||!fn(key,t,f,2)||JSON.stringify(cells)!==original)throw Error("restore");
        }
        if(writes!==steps*ids.length*width)throw Error("cell coverage");
        return writes;
    }
    """)
    functions={}
    for m in re.finditer(r"(?ms)^bool (UMSD47_(Int|Fixed))\(.*?^}",source):
        body=re.sub(r"\b(?:int|string) (?=\w+[,)])","",m[0])
        body=re.sub(r"(?m)^\s*(?:int|string) ","\nlet ",body)
        vm.eval(body.replace("bool "+m[1],"function "+m[1],1))
        functions[m[1]]=vm.get(m[1])
    sites=re.findall(r'if \(!(UMSD47_(?:Int|Fixed))\("([^"]+)","([^"]+)","([^"]+)",0\)\)',source)
    if not sites or len({site[1] for site in sites})!=len(sites):
        raise ValueError("No unique numeric bindings")
    total=0
    for fn,key,kind,field in sites:
        names,count,typ=declarations[kind,field]
        if typ!=fn.split("_")[1] or not names or count<1:
            raise ValueError("XML and generated numeric binding differ")
        for group in (names,[n for n in names if n!="[Default]"]):
            total+=vm.get("check")(functions[fn],key,kind,field,vm.parse_json(json.dumps(group)),count,passes)
    return dict(numericFields=len(sites),passesPerLayout=passes,simulatedWrites=total)


if __name__=="__main__":
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("archive",type=Path)
    archive=mpyq.MPQArchive(str(cli.parse_args().archive))
    print(json.dumps(exercise(archive.read_file("MapScript.galaxy").decode("utf-8-sig"),
                              archive.read_file("Base.SC2Data\\GameData\\UserData.xml"))))
