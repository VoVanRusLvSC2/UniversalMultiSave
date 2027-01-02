// Normalize only boolean expressions with one field and literal operands.
// The native inventory still has to prove its bool type and lifetime.
function umsRegionGuard(test,tag,text,field) {
    const unwrap=n=>tag(n)==="ParenthesizedExpression" ? unwrap(n.expression) : n;
    let inverted=false;
    for(let depth=0;depth<32;depth++) {
        test=unwrap(test);
        if(field(test)) return {node:test,inverted};
        if(tag(test)==="PrefixUnaryExpression" && text(test.operator)==="!") {
            inverted=!inverted;
            test=test.operand;
            continue;
        }
        if(tag(test)!=="BinaryExpression") return;
        const op=text(test.operatorToken);
        if(!["==","!="].includes(op)) return;
        let value=unwrap(test.right), expr=test.left;
        const boolean=n=>["TrueKeyword","FalseKeyword"].includes(tag(n));
        if(!boolean(value)) {
            value=unwrap(test.left);
            expr=test.right;
        }
        if(!boolean(value)) return;
        if((tag(value)==="FalseKeyword") !== (op==="!=")) inverted=!inverted;
        test=expr;
    }
}

// A region may be shared by multiple subscribers. Keep constructor,
// union and subscription order together, including enter/leave polarity.
// This is an inventory of a block, not a proof of lifetime or isolation.
function umsRegionBatches(source, sealed=false) {
    const file=umsAnalysisFile("MapScript.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>n ? source.slice(n.pos,n.end).trim() : "";
    const call=n=>tag(n)==="CallExpression" ? text(n.expression) : "";
    const cell=n=>tag(n)==="ElementAccessExpression" &&
        (tag(n.expression)==="Identifier" || (tag(n.expression)==="PropertyAccessExpression" &&
         tag(n.expression.expression)==="Identifier")) &&
        /^(0|[1-9][0-9]*)$/.test(text(n.argumentExpression)) &&
        text(n)===text(n.expression)+"["+text(n.argumentExpression)+"]";
    const field=n=>tag(n)==="Identifier" || cell(n) ||
        (tag(n)==="PropertyAccessExpression" && field(n.expression));
    const literal=n=>tag(n)==="NumericLiteral" ||
        (tag(n)==="PrefixUnaryExpression" && text(n.operator)==="-" && tag(n.operand)==="NumericLiteral");
    function shape(n) {
        const a=n?.arguments;
        if(call(n)==="RegionRect" && a.length===4 && a.every(literal)) return ["rect",...a.map(text)];
        if(call(n)==="RegionCircle" && a.length===2 && call(a[0])==="Point" &&
           a[0].arguments.length===2 && a[0].arguments.every(literal) && literal(a[1]))
            return ["circle",...a[0].arguments.map(text),text(a[1])];
    }
    function batch(n) {
        if(n.elseStatement || tag(n.thenStatement)!=="Block") return;
        const test=umsRegionGuard(n.expression,tag,text,field);
        if(!test) return;
        const guard=text(test.node), inverted=test.inverted, ops=[], made=new Set(), listeners=new Set();
        for(const stmt of n.thenStatement.statements) {
            if(tag(stmt)!=="ExpressionStatement") return;
            const x=stmt.expression, a=x.arguments;
            if(tag(x)==="BinaryExpression" && text(x.operatorToken)==="=" && field(x.left)) {
                const key=text(x.left);
                if((!ops.length || stmt===n.thenStatement.statements.at(-1)) && key===guard && tag(x.right)===(inverted?"TrueKeyword":"FalseKeyword")) {
                    ops.push(inverted?["clear",key,"inverted"]:["clear",key]);
                    continue;
                }
                const recipe=shape(x.right);
                if(!recipe || made.has(key) || key===guard) return;
                made.add(key);
                ops.push(["create",key,...recipe]);
            } else if(call(x)==="RegionAddRegion" && a.length===2 && made.has(text(a[0])) && shape(a[1])) {
                ops.push(["union",text(a[0]),...shape(a[1])]);
            } else if(call(x)==="TriggerAddEventUnitRegion" && a.length===4 &&
                    tag(a[0])==="Identifier" && tag(a[1])==="NullKeyword" && made.has(text(a[2])) &&
                    ["FalseKeyword","TrueKeyword"].includes(tag(a[3]))) {
                listeners.add(text(a[2]));
                ops.push(["bind",text(a[2]),text(a[0]),text(a[3])]);
            } else return;
        }
        if(!listeners.size || ops.filter(op=>op[0]==="clear").length!==1) return;
        // An independent shape in the same guard stays with its own codec.
        // Python requires a private geometry proof for each such assignment.
        for(const op of ops) {
            if(op[0]==="clear" || listeners.has(op[1])) continue;
            if(op[0]!=="create" || op[1].includes("[")) return;
            op[0]="private";
        }
        const groups=new Set([...listeners].filter(k=>k.includes("[")).map(k=>k.split("[")[0]));
        for(const base of groups) {
            const [root,member]=base.split(".");
            const decl=file.statements.filter(s=>tag(s)==="VariableDeclaration" && text(s.name)===root);
            if(decl.length!==1) return;
            let type=text(decl[0].type);
            if(member) {
                const records=file.statements.filter(s=>tag(s)==="StructDeclaration" && text(s.name)===type);
                if(records.length!==1) return;
                const entries=records[0].members.filter(m=>text(m.name)===member);
                if(entries.length!==1) return;
                type=text(entries[0].type);
            }
            const size=/^region\[([1-9][0-9]?)\]$/.exec(type);
            if(!size || Number(size[1])>64) return;
            for(let i=0;i<Number(size[1]);i++) {
                const key=base+"["+i+"]";
                if(!made.has(key)) ops.push(["vacant",key]);
            }
        }
        return ops;
    }
    // A literal array is one lifetime. Every reference outside the guarded
    // constructor must be a read of a cell the block actually initializes.
    function isolatedArray(branch,fields,guard) {
        const first=[...fields].find(key=>key!==guard);
        const base=first.split("[")[0];
        if(base===guard || [...fields].some(k=>k!==guard && !k.startsWith(base+"["))) return false;
        const stack=[file];
        let init=0, arrays=0, flags=0;
        while(stack.length) {
            const node=stack.pop();
            if(node===branch) continue;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if(tag(node)!=="Identifier" || ![base,guard].includes(text(node))) continue;
            const parent=node.parent, use=parent.parent;
            if(tag(parent)==="VariableDeclaration" && parent.name===node && use===file && !parent.initializer) {
                if(text(node)===guard) flags++; else arrays++;
                continue;
            }
            if(text(node)===guard) {
                if(tag(parent)!=="BinaryExpression" || parent.left!==node || text(parent.operatorToken)!=="=" ||
                   tag(parent.right)!=="TrueKeyword" || tag(use)!=="ExpressionStatement" ||
                   tag(use.parent?.parent)!=="FunctionDeclaration" ||
                   !["InitGlobals","umsSourceInitGlobals"].includes(text(use.parent.parent.name))) return false;
                init++;
                continue;
            }
            if(!cell(parent) || !fields.has(text(parent))) return false;
            if(call(use)==="RegionContainsPoint" && use.arguments[0]===parent) continue;
            if(call(use)==="libNtve_gf_UnitInRegion" && use.arguments.length===2 && use.arguments[1]===parent) continue;
            return false;
        }
        return init===1 && arrays===1 && flags===1;
    }
    let startupOrder;
    function isolated(branch,ops) {
        const fields=new Set(ops.map(o=>o[1])), guard=ops.find(o=>o[0]==="clear")[1];
        if(!guard.includes(".") && !guard.includes("[")) return !ops.some(o=>o[2]==="inverted") && isolatedArray(branch,fields,guard);
        const inverted=ops.some(op=>op[0]==="clear" && op[2]==="inverted");
        const arrays=new Set(ops.filter(op=>op[0]==="create" && op[1].includes("[")).map(op=>op[1].split("[")[0]));
        const occupied=new Set(ops.filter(op=>op[0]==="create").map(op=>op[1]));
        const base=guard.split(".")[0];
        if([...fields].some(k=>!k.startsWith(base+".") || k.split(".").length!==2)) return false;
        const stack=[file];
        const initial=new Map();
        let init=0, declarations=0, initializer;
        while(stack.length) {
            const node=stack.pop();
            if(node===branch) continue;
            sdk_utils.forEachChild(node,c=>{stack.push(c);});
            if(tag(node)!=="Identifier" || text(node)!==base) continue;
            const member=node.parent, use=member.parent;
            if(tag(member)==="VariableDeclaration" && member.name===node && use===file && !member.initializer) {
                declarations++;
                continue;
            }
            if(tag(member)!=="PropertyAccessExpression" || member.expression!==node) return false;
            const key=text(member);
            if(arrays.has(key)) {
                if(!cell(use) || !occupied.has(text(use))) return false;
                const consumer=use.parent;
                if(["RegionContainsPoint","RegionGetCenter"].includes(call(consumer)) && consumer.arguments[0]===use) continue;
                if(call(consumer)==="libNtve_gf_UnitInRegion" && consumer.arguments.length===2 && consumer.arguments[1]===use) continue;
                return false;
            }
            if(!fields.has(key)) continue;
            if(key===guard || (tag(use)==="BinaryExpression" && use.left===member && text(use.operatorToken)==="=")) {
                if(tag(use)!=="BinaryExpression" || use.left!==member || text(use.operatorToken)!=="=" ||
                   tag(use.parent)!=="ExpressionStatement" ||
                   tag(use.parent.parent?.parent)!=="FunctionDeclaration" ||
                   !["InitGlobals","umsSourceInitGlobals"].includes(text(use.parent.parent.parent.name))) return false;
                const fn=use.parent.parent.parent;
                if(initializer && initializer!==fn) return false;
                initializer=fn;
                if(key===guard) {
                    if(tag(use.right)!==(inverted?"FalseKeyword":"TrueKeyword")) return false;
                    init++;
                } else {
                    const recipe=shape(use.right);
                    if(!occupied.has(key) || !recipe || initial.has(key)) return false;
                    initial.set(key,[use.parent,recipe]);
                }
                continue;
            }
            if(call(use)==="libNtve_gf_UnitInRegion" && use.arguments.length===2 && use.arguments[1]===member) continue;
            if(call(use)==="RegionContainsPoint" && use.arguments[0]===member) continue;
            if(tag(use)==="BinaryExpression" && ["==","!="].includes(text(use.operatorToken)) &&
               call(use.left===member?use.right:use.left)==="EventUnitRegion") continue;
            return false;
        }
        if(declarations!==1 || !(init===1 || (inverted && init===0))) return false;
        if(initial.size) {
            // A pre-registration value must have a single unconditional
            // startup writer. Preserve the guarded statement indices.
            if(!startupOrder) {
                startupOrder=new Map();
                umsStartupChain(source,"InitMap",file,startupOrder);
            }
            if([...initial.values()].some(([stmt])=>!startupOrder.has(stmt))) return false;
            for(const [key,[,recipe]] of [...initial].reverse()) ops.push(["initial",key,...recipe]);
        }
        return true;
    }
    const result=[];
    for(const fn of file.statements) {
        if(tag(fn)!=="FunctionDeclaration" || !fn.body) continue;
        for(const n of fn.body.statements) {
            if(tag(n)!=="IfStatement") continue;
            const ops=batch(n);
            if(!ops) continue;
            const row=[text(fn.name),source.slice(0,n.expression.pos).split("\n").length,ops];
            if(sealed==="spans") {
                // Keep unproven rows for diagnostics. A missing span prevents
                // promotion. The source remains in the host exactly once.
                if(isolated(n,ops)) row.push(n.thenStatement.pos,n.thenStatement.end);
                result.push(row);
            } else if(!sealed) {
                isolated(n,ops);
                result.push(row);
            } else if(isolated(n,ops)) {
                row.push(source.slice(0,n.thenStatement.pos)+"{}"+source.slice(n.thenStatement.end));
                result.push(row);
            }
        }
    }
    return JSON.stringify(result);
}
