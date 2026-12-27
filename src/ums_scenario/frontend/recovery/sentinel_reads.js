// Only generated, parameterized void actions can be ruled out here.
// Entry points, ambiguous definitions and any dynamic dispatch stay live.
function umsUnusedActions({tag,spell,defs,hiddenCalls,referenced,strings,dynamicCallback}) {
    const unused=new Set();
    if(dynamicCallback) return unused;
    for(const [name,fn] of defs) {
        if(name.startsWith("gf_") && fn?.body && spell(fn.type)==="void" &&
           fn.parameters.length && !strings.has(name) && !referenced.has(name) &&
           !hiddenCalls.has(name)) unused.add(name);
    }
    return unused;
}

// Empty handles may still participate in option checks. Passing an int by
// value cannot install a control into that global. Visit every use, including
// the helper body, to reject indirect writes, shadowing and missing bodies.
function umsSentinelReads(file,{tag,spell,call,defs,hiddenCalls,sdkUI,sentinels,written,escaped,shadows,
        writers,unusedActions,containingFunction}) {
    const candidates=new Map();
    if(hiddenCalls.has("c_invalidDialogControlId")) return [];
    for(const [name,kind] of sentinels) {
        if(kind!=="Control" || !/^gv_[a-zA-Z0-9_]+$/.test(name) ||
           shadows.has(name)) continue;
        const writer=writers.get(name);
        if(written.has(name)) {
            if(!unusedActions.has(writer)) continue;
        } else if(!escaped.has(name)) continue;
        candidates.set(name,{declared:false,reads:new Set(),writer});
    }
    if(!candidates.size) return [];
    umsEveryNode(file,n=>{
        if(tag(n)!=="Identifier") return true;
        const id=spell(n), entry=candidates.get(id);
        if(!entry) return true;
        const p=n.parent;
        if(tag(p)==="VariableDeclaration" && p.name===n && p.parent===file &&
           !entry.declared && spell(p.type)==="int" && !p.initializer) {
            entry.declared=true;
            return true;
        }
        if(entry.writer && containingFunction(n)===entry.writer) {
            entry.reads.add(entry.writer);
            return true;
        }
        if(tag(p)==="BinaryExpression") {
            if(p.left===n && spell(p.operatorToken)==="=" && spell(p.right)==="c_invalidDialogControlId") return true;
            if(["==","!="].includes(spell(p.operatorToken))) return true;
        }
        if(tag(p)==="CallExpression") {
            const fn=call(p), at=p.arguments.indexOf(n), helper=defs.get(fn);
            if(at===0 && sdkUI(p) && umsControlArities.get(fn)===p.arguments.length ||
               at>=0 && helper?.body && !hiddenCalls.has(fn) &&
               helper.parameters.length===p.arguments.length && spell(helper.parameters[at].type)==="int") {
                entry.reads.add(fn);
                return true;
            }
        }
        candidates.delete(id);
        return true;
    });
    return [...candidates].filter(([,e])=>e.declared && e.reads.size)
        .map(([id,e])=>[id,[...e.reads].sort()]);
}
