import assert from "node:assert/strict";
import fs from "node:fs";
import path from "node:path";
import vm from "node:vm";
import {local,root,sdk_parser,sdk_utils} from "./galaxy-sdk.mjs";
const ctx=vm.createContext({sdk_parser,sdk_utils});
vm.runInContext(fs.readFileSync(path.join(local,"cell_ranges.js"),"utf8"),ctx);
const test=vm.runInContext(`
    (text)=>{
        const file=new sdk_parser.Parser().parseFile("writer.galaxy",text);
        if(file.parseDiagnostics.length) throw Error("syntax");
        const tag=n=>n&&sdk_utils.getKindName(n.kind),spell=n=>text.slice(n.pos,n.end).trim();
        const stack=[file], hits=[];
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="BinaryExpression" && spell(n.operatorToken)==="=" &&
                 tag(n.left)==="ElementAccessExpression") {
                const band=umsWriterBand(n.left,{tag,spell});
                if(band) hits.push(band.join(","));
            }
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        return hits.join(";");
    }
`,ctx);
const raw="int[7] items; void Test(){ int limit; int step; int j; limit=6; step=1; j=1; for( ; ((step>=0 && j<=limit) || (step<=0 && j>=limit)); j+=step) { Make(50*j); Caption(IntToText(j)); items[j]=DialogControlLastCreated(); } }";
assert.equal(test(raw),"j,1,6");
for(const [a,b] of [
    ["step=1","step=0"], ["step=1","step=2"], ["step=1","step=limit"],
    ["j+=step","j-=step"], ["j+=step","j+=j"], ["j<=limit","j<limit"],
    ["j>=limit","j>=step"], ["j=1","j=8"], ["int j;",""],
    ["Make(50*j);","step+=1;"], ["Make(50*j);","limit=7;"], ["Make(50*j);","j=2;"],
    ["Make(50*j);","if(j==2){return;}"], ["items[j]","items[2*j]"]
]) assert.equal(test(raw.replace(a,b)),"",a+" -> "+b);
console.log("writer bounds: accepted normalized loop, rejected 14 variants");
