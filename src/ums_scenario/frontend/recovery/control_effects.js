// Gather writes to a resolved control, including implicit writes made before
// the handle was copied to the field. Unknown uses remain visible as escapes.
function umsControlEffects({tag,spell,call,defs,sdkUI,hiddenCalls,containingFunction,visibilityOnly,borrowedReads}) {
    const uses=new Map(), factories=new Map(), helpers=new Map();
    function observe(id,node) {
        if(!uses.has(id)) uses.set(id,[]);
        uses.get(id).push(node);
    }
    function factory(site,creator,assign,end=0,scratch=null) { factories.set(site,[creator,assign,end,scratch]); }
    function helper(name) {
        if(helpers.has(name)) return helpers.get(name);
        const fn=defs.get(name), writes=new Set();
        const stack=fn?.body ? [fn.body] : [];
        if(!stack.length) writes.add("?"+name);
        while(stack.length) {
            const n=stack.pop();
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
            if(tag(n)!=="CallExpression") continue;
            const f=call(n);
            if(["DialogControlLastCreated","DialogControlCreate","PlayerGroupAll","FixedToInt","IntToFixed"].includes(f)
                && !hiddenCalls.has(f) && !defs.has(f)) continue;
            if(sdkUI(n) && call(n.arguments[0])==="DialogControlLastCreated") writes.add(f);
            else writes.add("?"+f);
        }
        helpers.set(name,writes);
        return writes;
    }
    function collect(rows,owners) {
        const result=new Map();
        for(const [site] of rows) {
            const id=owners[site][0];
            if(!result.has(id)) result.set(id,{writes:new Set(),events:new Set(),makers:new Set(),unknown:new Set()});
            const group=result.get(id);
            if(!factories.has(site)) {group.unknown.add("origin");continue;}
            const [origin,assign,end,scratch]=factories.get(site);
            const name=call(origin);
            group.makers.add(name);
            if(!sdkUI(origin)) for(const op of helper(name)) group.writes.add(op);
            if(name==="libNtve_gf_CreateDialogItemLabel" && spell(origin.arguments[8])!=="false")
                group.unknown.add("writeout");
            const baseline=new Set();
            function initial(e) {
                group.writes.add(call(e));
                if(call(e.arguments.at(-1))==="PlayerGroupAll" &&
                   !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll")) baseline.add(call(e));
            }
            const list=assign.parent.parent.statements;
            if(!list || !list.includes(assign.parent)) {group.unknown.add("scope");continue;}
            const at=list.indexOf(assign.parent);
            for(let i=at-1;i>=0 && origin.parent!==assign && list[i].expression!==origin;i--) {
                const e=list[i].expression;
                if(scratch && e===scratch) continue;
                if(sdkUI(e) && call(e.arguments[0])==="DialogControlLastCreated") initial(e);
                else group.unknown.add("before:"+call(e));
            }
            for(let i=at+1;i<list.length;i++) {
                const e=list[i].expression;
                // claimTail proves these are local counters and stops
                // before a setter if the selected cell has changed.
                if(i<end && tag(e)==="BinaryExpression") continue;
                if(!sdkUI(e) || (call(e.arguments[0])!=="DialogControlLastCreated" &&
                   spell(e.arguments[0])!==spell(assign.left))) break;
                initial(e);
            }
            // An unconditional write on one branch is insufficient when
            // another constructor of the same family skips that property.
            group.baseline=group.baseline===undefined ? baseline :
                new Set([...group.baseline].filter(op=>baseline.has(op)));
        }
        const output=[];
        for(const [id,g] of result) {
            for(const ref of uses.get(id)||[]) {
                const p=ref.parent, name=call(p);
                if(tag(p)==="BinaryExpression") {
                    if(p.left===ref && tag(p.operatorToken)==="EqualsToken") continue; // checked by raw_kinds
                    if(call(p.right===ref?p.left:p.right)==="EventDialogControl" && (spell(p.operatorToken)==="==" || (spell(p.operatorToken)==="!=" && p.right===ref)) && !defs.has("EventDialogControl") && !hiddenCalls.has("EventDialogControl")) {
                        g.events.add(containingFunction(p));continue;
                    }
                    if(["==","!=",">","<"].includes(spell(p.operatorToken)) &&
                        ["0","c_invalidDialogControlId"].includes(spell(p.left===ref?p.right:p.left))) continue;
                }
                if(borrowedReads.has(name) && p.arguments[0]===ref && p.arguments.length===2) continue;
                if(visibilityOnly.has(name) && p.arguments[0]===ref && p.arguments.length===1) {
                    g.writes.add("DialogControlSetVisible");
                    continue;
                }
                if(sdkUI(p) && p.arguments[0]===ref) {g.writes.add(name);continue;}
                if(name==="DialogControlSetPositionRelative" && sdkUI(p) && p.arguments[3]===ref) continue;
                g.unknown.add(name||tag(p));
            }
            output.push([id,...[g.makers,g.writes,g.events,g.unknown,g.baseline||new Set()].map(s=>[...s].sort())]);
        }
        return output;
    }
    return {observe,factory,collect};
}
