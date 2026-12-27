// The same AST that expands GUI integer loops supplies the set of paths.
// Do not match frame names or assume that a logical index equals a suffix.
function umsStockSlots(file, hooked, publications, startup, {tag,spell,defs,localNames,hiddenCalls,sdkUI,call,refs,strings,shadowedConstants}) {
    const groups=new Map();
    const variable=id=>id.split(".")[0];
    const helpers=["DialogControlLastCreated","DialogControlHookupStandard","IntLoopBegin",
        "IntLoopEnd","IntLoopDone","IntLoopCurrentDeprecated","IntLoopCurrent","IntLoopStep",
        "IntToString","DialogControlSetPosition","DialogControlSetSize","c_invalidDialogControlId"];
    if(!startup.size || helpers.some(n=>defs.has(n)||hiddenCalls.has(n)||shadowedConstants.has(n))) return [];
    for(const [field,rows] of hooked) {
        const writers=publications.get(field);
        if(!writers?.length || rows.length<2 || localNames.has(variable(field)) || field.split(".").length>2 ||
           rows.some(([axes,kind])=>axes.length!==1 || !/^\d+$/.test(axes[0]) || kind!==rows[0][1])) continue;
        const kind=rows[0][1];
        if(!["c_triggerControlTypePanel","c_triggerControlTypeButton"].includes(kind) || hiddenCalls.has(kind) || shadowedConstants.has(kind)) continue;
        const paths=new Set(rows.map(r=>r[2].toLowerCase()));
        if(paths.size!==rows.length || new Set(rows.map(r=>r[0][0])).size!==rows.length) continue;
        const own=new Set(), claims=new Set(), loops=new Set();
        const literalHook=node=>call(node)==="DialogControlHookupStandard" && sdkUI(node) &&
            tag(node.arguments[1])==="StringLiteral" && /^c_triggerControlType\w+$/.test(spell(node.arguments[0]));
        // A proven nonempty loop may replace the cursor of the preceding loop,
        // provided its first action on both branches is also a checked hookup.
        let chain=null;
        for(const [hook,bind,expanded] of writers) {
            const list=bind.parent.parent?.statements, at=list?.indexOf(bind.parent);
            if(!at || at<1 || list[at-1].expression!==hook || !sdkUI(hook) || !sdkUI(bind.right) ||
               call(bind.right)!=="DialogControlLastCreated") {chain=null;break;}
            // The very next hookup takes over the implicit control cursor.
            // loopStock already requires a two-statement body on BOTH arms.
            let body=bind.parent.parent;
            if(expanded) {
                const loop=body.parent?.parent?.parent;
                if(tag(loop)!=="ForStatement") {chain=null;break;}
                loops.add(loop);
                body=loop.parent;
            } else if(!literalHook(list[at+1]?.expression)) {chain=null;break;}
            const entry=startup.get(body);
            if(!entry || (chain && entry!==chain)) {chain=null;break;}
            chain=entry;
            own.add(hook);
            claims.add(bind);
        }
        for(const loop of loops) {
            const stmts=loop.parent.statements, next=stmts.indexOf(loop)+2;
            if(!literalHook(stmts[next]?.expression) && !loops.has(stmts[next+1])) {chain=null;break;}
        }
        if(chain) groups.set(field,{field,chain,paths,own,claims,sized:false,edits:0,cleared:false});
    }
    if(!groups.size) return [];
    const roots=new Set([...groups.keys()].map(variable));
    const declarations=new Map();
    const layouts=new Map();
    const records=new Map();
    for(const d of file.statements) {
        if(tag(d)==="StructDeclaration") records.set(spell(d.name),d.members);
        if(tag(d)==="VariableDeclaration" && !d.initializer) declarations.set(spell(d.name),d);
    }
    function initialize(n,chain) {
        const statement=n.parent, loop=statement.parent?.parent;
        if(tag(statement)!=="ExpressionStatement" || tag(loop)!=="ForStatement" ||
           loop.statement.statements.length!==1 || tag(loop.parent.parent)!=="FunctionDeclaration") return false;
        const fn=loop.parent.parent, id=spell(fn.name), sites=refs.get(id);
        if(!sites || sites.length!==1 || defs.get(id)!==fn || chain.includes(id) || strings.has(id)) return false;
        const invoke=sites[0].parent, parent=invoke.parent?.parent?.parent;
        const pos=chain.findIndex((key,i)=>i>=3 && defs.get(key)===parent);
        return pos>=3 && call(invoke)===id && invoke.expression===sites[0] &&
            tag(invoke.parent)==="ExpressionStatement" && invoke.parent.parent===parent.body &&
            invoke.end<refs.get(chain[pos-1])?.[0]?.pos;
    }
    const clean=umsEveryNode(file,n=>{
        if(tag(n)==="CallExpression") {
            if(["DialogControlDestroyAll","DialogDestroyAll"].includes(call(n))) return false;
            if(call(n)==="DialogControlHookupStandard") {
                if(!sdkUI(n)) return false;
                layouts.set(n,n.arguments[1]);
            }
        }
        if(tag(n)!=="Identifier" || !roots.has(spell(n)) || declarations.get(spell(n))?.name===n) return true;
        const base=tag(n.parent)==="PropertyAccessExpression" && n.parent.expression===n ? n.parent : n;
        const group=groups.get(spell(base));
        if(!group) {
            if(base===n) for(const key of groups.keys()) if(variable(key)===spell(n)) groups.delete(key);
            return true;
        }
        const item=base.parent, op=item.parent;
        if(tag(item)!=="ElementAccessExpression" || item.expression!==base) groups.delete(group.field);
        else if(group.claims.has(op) && op.left===item) return true;
        else if(tag(op)==="BinaryExpression" && op.left===item && spell(op.operatorToken)==="=" &&
                spell(op.right)==="c_invalidDialogControlId" && !group.cleared && initialize(op,group.chain))
            group.cleared=true;
        else if(sdkUI(op) && op.arguments[0]===item && call(op)==="DialogControlSetPosition") group.edits++;
        else if(sdkUI(op) && op.arguments[0]===item && call(op)==="DialogControlSetSize") group.sized=true;
        // The fourth operand borrows a stable anchor. Only operand zero
        // changes its placement. Its own placement proof stays independent.
        else if(sdkUI(op) && call(op)==="DialogControlSetPositionRelative" && op.arguments[3]===item)
            return true;
        else groups.delete(group.field);
        return true;
    });
    if(!clean) return [];
    const result=[];
    for(const group of groups.values()) {
        const {field,chain,paths,own,edits,sized}=group;
        if(!edits || !group.cleared) continue;
        let member=declarations.get(variable(field));
        if(!member) continue;
        if(field.includes(".")) member=records.get(spell(member.type))?.find(m=>spell(m.name)===field.split(".")[1]);
        if(!member) continue;
        const size=/^int\[(\d+)\]$/.exec(spell(member.type).replace(/\s/g,""));
        if(!size || hooked.get(field).some(([axis])=>Number(axis[0])>=Number(size[1]))) continue;
        let valid=true;
        for(const [hook,arg] of layouts) {
            if(own.has(hook)) continue;
            if(tag(arg)!=="StringLiteral" || paths.has(spell(arg).toLowerCase())) {valid=false;break;}
        }
        if(valid) result.push([field,Number(size[1]),sized,edits,...chain]);
    }
    return result;
}
