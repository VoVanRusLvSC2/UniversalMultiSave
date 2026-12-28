// A list can be populated through LastCreated before its first event.
// Only consecutive all-seat additions with observed localized text count.
// Follow the enclosing branch too: falling out of a block keeps the cursor.
function umsListExit({tag,spell,call,sdkUI,defs,hiddenCalls,safeArguments,
                      shadowedConstants,cursorExit,dispatchTail}) {
    function plain(node,name,size) {
        return call(node)===name && !defs.has(name) && !hiddenCalls.has(name) &&
            node.arguments.length===size;
    }
    function layout(e) {
        return ["DialogControlSetPosition","DialogControlSetSize","DialogControlSetVisible"].includes(call(e)) &&
            sdkUI(e) && plain(e.arguments[0],"DialogControlLastCreated",0) &&
            plain(e.arguments[1],"PlayerGroupAll",0) && safeArguments(e.arguments.slice(2));
    }
    // A following conditional may skip its allocation. Prove the prefix
    // independently and still inspect the entire fallthrough suffix.
    function guardedSibling(stmt) {
        if(tag(stmt)!=="IfStatement" || stmt.elseStatement ||
           !safeArguments([stmt.expression]) || tag(stmt.thenStatement)!=="Block") return false;
        for(const step of stmt.thenStatement.statements) {
            if(tag(step)!=="ExpressionStatement") return false;
            const e=step.expression;
            if(call(e)==="DialogControlCreate" && sdkUI(e)) return safeArguments(e.arguments);
            if(tag(e)==="BinaryExpression" && spell(e.operatorToken)==="=" &&
               plain(e.right,"DialogLastCreated",0) && safeArguments([e.left])) continue;
            if(!["DialogCreate","DialogSetVisible","DialogSetImageVisible"].includes(call(e)) ||
               !sdkUI(e) || !safeArguments(e.arguments)) return false;
        }
        return false;
    }
    return function proof(n,creator,list,i) {
        const at=list.indexOf(n.parent);
        if(at<=i || shadowedConstants.has(spell(creator.arguments[1])) ||
           !safeArguments(creator.arguments)) return null;
        // Publication does not change the implicit cursor. Inspect both
        // sides, but keep the exact order for independent packed checks.
        let end=i+1, selected=0, publication=-1;
        const labels=[], placement=[];
        for(;end<list.length;end++) {
            if(end===at) {
                publication=labels.length+(selected?1:0);
                continue;
            }
            const stmt=list[end], e=stmt.expression;
            if(!labels.length && tag(stmt)==="ExpressionStatement" && layout(e)) {
                if(end>at) {
                    // Early publication leaves the same implicit control live.
                    // Preserve exact post-claim setters for the archive proof.
                    const values=e.arguments.slice(2).map(spell);
                    const scalar=v=>/^-?(0|[1-9][0-9]*)$/.test(v);
                    const valid=call(e)==="DialogControlSetVisible"
                        ? values.length===1 && ["true","false"].includes(values[0])
                        : call(e)==="DialogControlSetSize"
                        ? values.length===2 && values.every(scalar)
                        : values.length===3 && /^c_anchor\w+$/.test(values[0]) &&
                            !shadowedConstants.has(values[0]) && values.slice(1).every(scalar);
                    if(!valid) return null;
                    placement.push([call(e),...values]);
                }
                continue;
            }
            if(tag(stmt)!=="ExpressionStatement" || !sdkUI(e) ||
               !plain(e.arguments[0],"DialogControlLastCreated",0) ||
               !plain(e.arguments[1],"PlayerGroupAll",0)) break;
            if(selected) return null;
            if(call(e)==="DialogControlAddItem" && plain(e.arguments[2],"StringExternal",1) &&
               tag(e.arguments[2].arguments[0])==="StringLiteral") labels.push(spell(e.arguments[2].arguments[0]));
            else if(call(e)==="DialogControlSelectItem" && tag(e.arguments[2])==="NumericLiteral" &&
                    /^[1-9][0-9]*$/.test(spell(e.arguments[2])) && Number(spell(e.arguments[2]))<=labels.length) {
                selected=Number(spell(e.arguments[2]));
            } else return null;
        }
        if(publication<0 || (!labels.length && !placement.length)) return null;
        const owner=n.parent.parent.parent;
        // The next stock control consumes the cursor unconditionally.
        // Its arguments still run while the list is the current handle.
        const nextControl=list[end]?.expression, type=nextControl?.arguments?.[1];
        const replaces=call(nextControl)==="DialogControlCreate" && sdkUI(nextControl) &&
            tag(type)==="Identifier" && !shadowedConstants.has(spell(type)) &&
            !hiddenCalls.has(spell(type)) && umsUIConstants.has(spell(type)) &&
            /^c_triggerControlType(Slider|EditBox|Pulldown|ListBox|ProgressBar)$/.test(spell(type)) &&
            safeArguments(nextControl.arguments);
        if(tag(owner)==="FunctionDeclaration" && (replaces || cursorExit(list,end,n.left,true)))
            return {end,symbols:replaces?["DialogControlCreate",spell(type)]:[],labels,selected,publication,placement};
        if(end!==list.length || tag(owner)!=="IfStatement" || owner.thenStatement!==n.parent.parent ||
           tag(owner.parent.parent)!=="FunctionDeclaration") return null;
        const outer=owner.parent.statements;
        let next=outer.indexOf(owner)+1;
        if(!next) return null;
        while(next<outer.length && guardedSibling(outer[next])) next++;
        if(cursorExit(outer,next,n.left,true)) return {end,symbols:[],labels,selected,publication,placement};
        const symbols=dispatchTail(outer,next,false,false);
        return symbols ? {end,symbols,labels,selected,publication,placement}:null;
    };
}

// Empty constructors can be populated in later triggers. Require every
// named row operation to be journaled, including clears on an empty seat.
function umsListWriters(refs, {call, spell, tag, sdkUI, defs, hiddenCalls}) {
    const rows=[];
    function native(e,name,count) {
        return call(e)===name && e.arguments.length===count && !defs.has(name) && !hiddenCalls.has(name);
    }
    // A map-local text lookup can choose a localized label at run time.
    // Only the result is journaled. Never invoke the lookup during restore.
    function lookup(value) {
        const name=call(value), fn=defs.get(name);
        if(!fn?.body || hiddenCalls.has(name) || spell(fn.type)!=="text" ||
           fn.parameters.length!==1 || spell(fn.parameters[0].type)!=="string" ||
           value.arguments.length!==1) return null;
        const arg=value.arguments[0];
        if(tag(arg)!=="ElementAccessExpression" || tag(arg.expression)!=="Identifier" ||
           !native(arg.argumentExpression,"EventPlayer",0)) return null;
        const locals=new Set([spell(fn.parameters[0].name)]);
        for(const s of fn.body.statements)
            if(tag(s)==="VariableDeclaration" && ["string","text"].includes(spell(s.type)))
                locals.add(spell(s.name));
        const stack=[fn.body];
        while(stack.length) {
            const n=stack.pop();
            if(tag(n)==="CallExpression" && !(native(n,"StringExternal",1) &&
               tag(n.arguments[0])==="StringLiteral")) return null;
            if(tag(n)==="BinaryExpression" && !["==","!="].includes(spell(n.operatorToken)) &&
               !(spell(n.operatorToken)==="=" && tag(n.left)==="Identifier" && locals.has(spell(n.left)))) return null;
            if(["WhileStatement","ForStatement","DoStatement","PrefixUnaryExpression","PostfixUnaryExpression"].includes(tag(n)))
                return null;
            sdk_utils.forEachChild(n,c=>{stack.push(c);});
        }
        return {lookup:name,field:spell(arg.expression)};
    }
    for (const ref of refs) {
        const e=ref.parent, fn=call(e);
        if(fn!=="DialogControlAddItem" && fn!=="DialogControlRemoveAllItems") continue;
        const add=fn==="DialogControlAddItem";
        if(!sdkUI(e) || e.arguments[0]!==ref || e.arguments.length!==(add?3:2) ||
           tag(e.parent)!=="ExpressionStatement") return null;
        const pg=e.arguments[1], value=e.arguments[2];
        const all=native(pg,"PlayerGroupAll",0);
        if(!all && !(native(pg,"PlayerGroupSingle",1) && native(pg.arguments[0],"EventPlayer",0))) return null;
        let label=null;
        if(add) {
            label=native(value,"StringExternal",1) && tag(value.arguments[0])==="StringLiteral"
                ? spell(value.arguments[0]) : lookup(value);
            if(!label) return null;
        }
        rows.push([e.pos,all?"all":"event",label]);
    }
    return rows.some(r=>r[2]!==null) ? rows.sort((a,b)=>a[0]-b[0]).map(r=>r.slice(1)) : null;
}
