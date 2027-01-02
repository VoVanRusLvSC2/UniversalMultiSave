// Placed handles may be retired only when no subsequent use needs their identity.
// Whole-map handles can be toggled but must remain live.
function umsVisionIds(source, spec, motionCovered=false, trace=false, lowered=false, fixed=false) {
    const file=new sdk_parser.Parser().parseFile("vision.galaxy",source);
    if(file.parseDiagnostics.length || file.additionalSyntacticDiagnostics.length) return "[]";
    const tag=n=>n && sdk_utils.getKindName(n.kind);
    const text=n=>source.slice(n.pos,n.end).trim();
    const call=n=>tag(n)==="CallExpression" && tag(n.expression)==="Identifier" ? text(n.expression) : "";
    const names=new Set(["RegionEntireMap","VisRevealerEnable","RegionFromId","VisRevealerCreate","VisRevealerLastCreated",
                         "VisRevealerDestroy","UnitGetOwner","EventUnit"]);
    const mapReaders=new Set(["CameraSetBounds","VisRevealerCreate","TerrainShowRegion","UnitGroup",
        "TriggerAddEventUnitRegion","RegionGetBoundsMin","RegionGetBoundsMax","RegionGetCenter",
        "libNtve_gf_WidthOfRegion","libNtve_gf_HeightOfRegion"]);
    let mutable=false, entireSafe=true;
    const stack=[file], refs=new Map(), globals=new Set(), shadows=new Set();
    const members=new Map(), initializers=new Set();
    while(stack.length) {
        const n=stack.pop();
        sdk_utils.forEachChild(n,c=>{stack.push(c);});
        if(tag(n)==="PropertyDeclaration") {
            const member=text(n.name);
            if(n.initializer) initializers.add(member);
            if(/^revealer(?:\s*\[|$)/.test(text(n.type))) members.set(member,(members.get(member)||0)+1);
        }
        if(n.name && ["VariableDeclaration","Parameter","ParameterDeclaration","FunctionDeclaration"].includes(tag(n))){
            const key=text(n.name);
            if(names.has(key)) return "[]";
            if(mapReaders.has(key)) entireSafe=false;
            if(n.parent===file && tag(n)==="VariableDeclaration" && !n.initializer && !globals.has(key))
                globals.add(key);
            else shadows.add(key);
        }
        if(tag(n)!=="Identifier") continue;
        const key=text(n);
        if(fixed && key==="VisRevealerEnable") return "[]";
        if(names.has(key) && n.parent.expression!==n) return "[]";
        if(/^Region(?:Set|Add|Remove|Attach|Detach|Offset|Move|FromName|Replace|Clear|Destroy)/.test(key)) {
            // A direct camera/minimap bounds lookup does not mutate or expose
            // a placed region. An alias passed to arbitrary script still can.
            if(key==="RegionFromName" && call(n.parent)===key &&
                ["CameraSetBounds","UISetMiniMapBounds"].includes(call(n.parent.parent)) &&
                n.parent.parent.arguments[1]===n.parent &&
                !file.statements.some(f=>f.name && text(f.name)===call(n.parent.parent))) continue;
            // Moving a placed region does not invalidate its stable ID when
            // every placed offset is independently restored by the map codec.
            if(!motionCovered || !["RegionSetCenter","RegionSetOffset","RegionFromName"].includes(key) ||
               call(n.parent)!==key) mutable=true;
        }
        // A placed region can move without changing RegionEntireMap. Reject
        // writes or aliases of the whole map itself, including helper escapes.
        if(key==="RegionEntireMap" && (!mapReaders.has(call(n.parent.parent)) ||
           n.parent.arguments?.length)) entireSafe=false;
        // A second cursor read can leak a handle through another field.
        // Require immediate publication after an independent constructor.
        if(key==="VisRevealerLastCreated") {
            const assign=n.parent.parent, stmt=assign?.parent, list=stmt?.parent?.statements;
            if(!list || tag(assign)!=="BinaryExpression" || text(assign.operatorToken)!=="=" ||
               assign.right!==n.parent || stmt.expression!==assign ||
               call(list[list.indexOf(stmt)-1]?.expression)!=="VisRevealerCreate") entireSafe=false;
        }
        if(n.parent.name===n) continue;
        if(!refs.has(key)) refs.set(key,[]);
        refs.get(key).push(n);
    }
    function indexValue(n) {
        while(tag(n)==="ParenthesizedExpression") n=n.expression;
        if(tag(n)==="BinaryExpression" && text(n.operatorToken)==="*" &&
           tag(n.left)==="Identifier" && tag(n.right)==="NumericLiteral" &&
           /^[1-9][0-9]{0,3}$/.test(text(n.right))) return true;
        return pure(n);
    }
    function destroyGuard(item) {
        // The guard can observe a dead handle, but its sole consequence
        // must be another release of that exact cell and an optional reset.
        const check=item.parent;
        if(tag(check)!=="BinaryExpression" || text(check.operatorToken)!=="!=" ||
           check.left!==item || tag(check.right)!=="NullKeyword") return false;
        let test=check;
        while(tag(test.parent)==="ParenthesizedExpression") test=test.parent;
        const branch=test.parent;
        if(tag(branch)!=="IfStatement" || branch.expression!==test || branch.elseStatement ||
           tag(branch.thenStatement)!=="Block") return false;
        const list=branch.thenStatement.statements, drop=list[0]?.expression;
        if(list.length<1 || list.length>2 || call(drop)!=="VisRevealerDestroy" ||
           drop.arguments.length!==1 || text(drop.arguments[0])!==text(item)) return false;
        if(list.length===1) return true;
        const clear=list[1].expression;
        return tag(clear)==="BinaryExpression" && text(clear.operatorToken)==="=" &&
               text(clear.left)===text(item) && tag(clear.right)==="NullKeyword";
    }
    // Lowered workers capture EventUnit before the first suspension. Only
    // canonicalize the captured local in the worker that initializes it.
    function ownerOf(n) {
        while(n && tag(n)!=="FunctionDeclaration") n=n.parent;
        return n;
    }
    function eventOwner(n) {
        if(call(n)!=="UnitGetOwner" || n.arguments.length!==1) return false;
        const arg=n.arguments[0];
        if(call(arg)==="EventUnit" && !arg.arguments.length) return true;
        if(!lowered || tag(arg)!=="Identifier" || text(arg)!=="uwEventUnit") return false;
        const fn=ownerOf(n);
        if(!fn) return false;
        let captured=false;
        for(const ref of refs.get("uwEventUnit")||[]) {
            if(ref.pos>=n.pos || ownerOf(ref)!==fn || ref.parent.left!==ref) continue;
            const assign=ref.parent;
            if(text(assign.operatorToken)==="=" && call(assign.right)==="EventUnit" &&
               !assign.right.arguments.length) captured=true;
            else return false;
        }
        return captured;
    }
    function cell(n) {
        if(tag(n)==="ElementAccessExpression") {
            const index=n.argumentExpression;
            return cell(n.expression)+"["+(eventOwner(index)?"@owner":text(index))+"]";
        }
        if(tag(n)==="PropertyAccessExpression") return cell(n.expression)+"."+text(n.name);
        return text(n);
    }
    function pure(n) {
        return ["NumericLiteral","Identifier"].includes(tag(n)) ||
            eventOwner(n);
    }
    const result=[];
    fields: for(const path of JSON.parse(spec)) {
        const root=path.split(/[.\[]/)[0];
        if(!globals.has(root)||shadows.has(root)) continue;
        const sites=[], operations=new Map(), factories=[];
        // Extraction can reorder functions, never operations inside one body.
        function record(item,kind,value) {
            if(!trace) return;
            const fn=ownerOf(item);
            if(!operations.has(fn)) operations.set(fn,[]);
            operations.get(fn).push([kind,cell(item),value]);
        }
        let observed=false, destroyed=false, enabled=false;
        for(const ref of refs.get(root)||[]) {
            let item=ref, key=root, safe=true;
            while(item.parent.expression===item) {
                const p=item.parent;
                if(tag(p)==="ElementAccessExpression") {
                    key+="[]";
                    safe=safe&&indexValue(p.argumentExpression);
                } else if(tag(p)==="PropertyAccessExpression") key+="."+text(p.name);
                else break;
                item=p;
            }
            if(key!==path) {
                if(path.startsWith(key+".")||path.startsWith(key+"[")||
                   key.startsWith(path+".")||key.startsWith(path+"[")) continue fields;
                continue;
            }
            observed=true;
            const e=item.parent, stmt=e.parent, list=stmt.parent?.statements;
            if(safe && destroyGuard(item)) continue;
            if(!safe||!list||tag(stmt)!=="ExpressionStatement"||stmt.expression!==e) continue fields;
            if(call(e)==="VisRevealerDestroy"&&e.arguments.length===1&&e.arguments[0]===item) {
                destroyed=true;
                continue;
            }
            if(call(e)==="VisRevealerEnable" && e.arguments.length===2 && e.arguments[0]===item &&
               ["TrueKeyword","FalseKeyword"].includes(tag(e.arguments[1]))) {
                record(item,"enable",text(e.arguments[1]));
                enabled=true;
                continue;
            }
            if(tag(e)!=="BinaryExpression"||text(e.operatorToken)!=="="||e.left!==item) continue fields;
            if(fixed && text(e.right)==="null") continue fields;
            if(text(e.right)==="null") {
                record(item,"clear","");
                continue;
            }
            const prev=list[list.indexOf(stmt)-1], make=prev?.expression;
            if(tag(prev)!=="ExpressionStatement"||call(make)!=="VisRevealerCreate"||
               make.arguments.length!==2||!pure(make.arguments[0])||
               call(e.right)!=="VisRevealerLastCreated"||e.right.arguments.length) continue fields;
            const region=make.arguments[1];
            if(fixed) {
                // Capture expressions only from the verified adjacent statements.
                // The compact bank identifies a cell by its owning player.
                const index=tag(item)==="ElementAccessExpression"?text(item.argumentExpression):"";
                if(!["NumericLiteral","Identifier"].includes(tag(make.arguments[0]))) continue fields;
                factories.push([path,text(make.arguments[0]),index,call(region),region.arguments?.length===1?text(region.arguments[0]):""]);
            }
            if(call(region)==="RegionEntireMap" && !region.arguments.length && entireSafe) {
                record(item,"create",text(make.arguments[0]));
                sites.push("entire");
                continue;
            }
            if(mutable || call(region)!=="RegionFromId"||region.arguments.length!==1||
               !/^[1-9][0-9]*$/.test(text(region.arguments[0]))) continue fields;
            sites.push(Number(text(region.arguments[0])));
        }
        if(fixed) {
            if(factories.length===1 && sites.length===1) result.push(factories[0]);
            continue;
        }
        // For a direct struct member the root is uninitialized and every
        // access was to a sibling. A whole-record escape rejected it above.
        const parts=path.replaceAll("[]","").split(".");
        if(!observed && parts.length===2 && members.get(parts[1])===1 && !initializers.has(parts[1]))
            result.push([path,[]]);
        if(sites.includes("entire")) {
            if(!destroyed && sites.every(id=>id==="entire")) result.push(trace?[path,sites,Array.from(operations.values())]:[path,sites]);
        } else if(sites.length && !enabled) result.push([path,sites]);
    }
    return JSON.stringify(result);
}
