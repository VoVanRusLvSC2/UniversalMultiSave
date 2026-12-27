// Inspect wait-separated construction and the lifetime of each private child.
function umsStagedControls({parkedCaptions,tag,text,call,binary,expr,functions,shadow,collisions,scalar,
        owners,activations,references,profileTails,constantInteger,closures,bindings,flags,panelWrite,refs}) {
    const stagedImages={};
    const validBlend=umsBlendPredicate(tag,text,call,new Set([...shadow,...collisions,...scalar]));
    for(const fn of functions) {
        const callback=text(fn.name), trigger=owners.get(callback);
        if(!trigger || activations.get(callback)!==1 ||
           !references.get(callback)?.every(n=>tag(n.parent)==="FunctionDeclaration")) continue;
        // A staged family is indivisible. Reject branchy construction, mutable
        // dimensions, helpers with effects and unknown reads of LastCreated.
        const dims=new Set(), ready=new Map(), steps=[];
        const number=n=>tag(n)==="NumericLiteral" || (tag(n)==="Identifier" && ready.has(text(n)));
        const anchor=n=>tag(n)==="Identifier" && /^c_anchor\w+$/.test(text(n));
        const all=n=>call(n)==="PlayerGroupAll" && !n.arguments.length && !shadow.has("PlayerGroupAll");
        const caption=n=>["StringToText","StringExternal"].includes(call(n)) &&
            !shadow.has(call(n)) && n.arguments.length===1 && tag(n.arguments[0])==="StringLiteral";
        const profile=profileTails.get(fn);
        const stmts=fn.body.statements.slice(0,profile?.end);
        let guarded=false, started=false;
        if(!stmts.every((stmt,i)=>{
            if(profile && !guarded && !started && tag(stmt)==="VariableDeclaration" &&
                text(stmt.type)==="playergroup" && !stmt.initializer && !scalar.has(text(stmt.name))) return true;
            if(!guarded && !started && tag(stmt)==="VariableDeclaration" && text(stmt.type)==="int" &&
                !stmt.initializer && !scalar.has(text(stmt.name))) {
                dims.add(text(stmt.name)); return true;
            }
            const x=expr(stmt);
            if(!x) {
                if(i===stmts.length-1 && tag(stmt)==="ReturnStatement")
                    return tag(stmt.expression)==="TrueKeyword";
                const body=stmt.thenStatement?.statements;
                if(guarded || started || tag(stmt)!=="IfStatement" || stmt.elseStatement ||
                    text(stmt.expression)!=="!runActions" || body?.length!==1 ||
                    tag(body[0])!=="ReturnStatement" || tag(body[0].expression)!=="TrueKeyword") return false;
                guarded=true; return true;
            }
            if(!started && !guarded && binary(x)==="=" && dims.has(text(x.left)) &&
                !ready.has(text(x.left)) && constantInteger(x.right,{left:128},ready)!==null) {
                ready.set(text(x.left),x.right); return true;
            }
            started=true;
            if(call(x)==="Wait") return !shadow.has("Wait") && x.arguments.length===2 &&
                tag(x.arguments[0])==="NumericLiteral" && text(x.arguments[1])==="c_timeGame";
            steps.push(x); return true;
        })) continue;
        if(steps.length<4 || call(steps[0])!=="DialogCreate" || steps[0].arguments.length!==6 ||
            !steps[0].arguments.every((n,i)=>["NumericLiteral","TrueKeyword","FalseKeyword"].includes(tag(n)) ||
                anchor(n) || ((i===3 || i===4) && tag(n)==="PrefixUnaryExpression" &&
                    text(n.operator)==="-" && tag(n.operand)==="NumericLiteral" &&
                    constantInteger(n,{left:2},ready)!==null))) continue;
        const parent=text(steps[1].left), members=closures.get(parent);
        if(!members || !bindings.has(steps[1]) || call(steps[1].right)!=="DialogLastCreated") continue;
        const made=new Map(), constructors=new Set(), results=[];
        function setter(x,id,kind) {
            const name=call(x), args=x.arguments;
            if(!name || shadow.has(name) || text(args[0])!==id) return false;
            if(kind==="label" && name==="libNtve_gf_SetDialogItemStyle")
                return args.length===3 && tag(args[1])==="StringLiteral";
            // The typed observer captures the evaluated text per recipient.
            // Inside the builder only a side-effect-free literal may be replayed.
            if(kind==="label" && name==="libNtve_gf_SetDialogItemText")
                return args.length===3 && (x.pos<fn.pos || x.end>fn.end || caption(args[1]));
            if(name==="DialogControlSetSize" && kind==="image")
                return args.length===4 && args.slice(2).every(v=>tag(v)==="NumericLiteral" ||
                    (v.pos>=fn.pos && v.end<=fn.end && number(v)));
            // Later mutations are journaled after argument evaluation. Never
            // replay a dynamic lookup or player expression in the constructor.
            const later=x.pos<fn.pos || x.end>fn.end;
            if(kind==="image" && validBlend(x)) return all(args[2]) && !collisions.has("PlayerGroupAll");
            if(name==="libNtve_gf_SetDialogItemImage" && kind==="image")
                return args.length===3 && (later || tag(args[1])==="StringLiteral");
            if(name==="DialogControlSetPosition")
                return args.length===5 && (later || (all(args[1]) && anchor(args[2]) &&
                    number(args[3]) && number(args[4])));
            if(name==="DialogControlFadeTransparency")
                return args.length===4 && args.slice(2).every(v=>tag(v)==="NumericLiteral");
            return flags.has(name) && args.length===3;
        }
        let ok=true;
        for(let i=2;i<steps.length;i++) {
            const x=steps[i], name=call(x), args=x.arguments;
            if(!name || shadow.has(name)) {ok=false;break;}
            if(panelWrite(x) && text(args[0])===parent &&
                args.slice(1).every((v,k)=>name==="DialogSetVisible" && k===0 ? all(v) :
                    ["TrueKeyword","FalseKeyword","NumericLiteral"].includes(tag(v)))) continue;
            const key=text(args[0]);
            if(made.has(key) && setter(x,key,made.get(key))) continue;
            if(key!==parent) {ok=false;break;}
            let kind;
            if(name==="DialogControlCreate" && args.length===2 && text(args[1])==="c_triggerControlTypeImage") {
                kind="image";
                const pos=steps[i+1];
                if(call(pos)==="DialogControlSetPosition" && !shadow.has(call(pos))) {
                    const a=pos.arguments;
                    if(a.length!==5 || call(a[0])!=="DialogControlLastCreated" || !all(a[1]) ||
                        !anchor(a[2]) || !number(a[3]) || !number(a[4])) {ok=false;break;}
                    i++;
                }
            } else if(name==="libNtve_gf_CreateDialogItemButton" && args.length===9 &&
                number(args[1]) && number(args[2]) && anchor(args[3]) && number(args[4]) && number(args[5]) &&
                caption(args[6]) && caption(args[7]) && tag(args[8])==="StringLiteral") kind="button";
            else if(name==="libNtve_gf_CreateDialogItemLabel" && args.length===10 &&
                number(args[1]) && number(args[2]) && anchor(args[3]) && number(args[4]) && number(args[5]) &&
                (caption(args[6]) || parkedCaptions.has(args[6])) && call(args[7])==="Color" && !shadow.has("Color") &&
                args[7].arguments.length===3 && args[7].arguments.every(v=>tag(v)==="NumericLiteral") &&
                tag(args[8])==="FalseKeyword" && tag(args[9])==="NumericLiteral" &&
                Number(text(args[9]))===0) kind="label";
            else {ok=false;break;}
            const bind=steps[++i], id=text(bind?.left);
            if(!bindings.has(bind) || call(bind.right)!=="DialogControlLastCreated" ||
                members[made.size]!==id || made.has(id)) {ok=false;break;}
            made.set(id,kind); constructors.add(x);
        }
        if(!ok || made.size!==members.length ||
           !refs.get(parent).every(n=>!call(n.parent) || constructors.has(n.parent) || panelWrite(n.parent))) continue;
        for(const [id,kind] of made) {
            const sites=refs.get(id).map(n=>n.parent).filter(n=>call(n));
            if(!sites.every(x=>setter(x,id,kind)) || (kind==="image" && !sites.length)) break;
            const moving=sites.some(n=>call(n)==="DialogControlFadeTransparency" && Number(text(n.arguments[2]))>0);
            const placed=sites.some(n=>call(n)==="DialogControlSetPosition");
            results.push([id,[callback,trigger,kind,sites.length,moving,members,placed]]);
        }
        if(profile && (members[members.length-1]!==profile.id || made.get(profile.id)!=="label")) continue;
        if(results.length===members.length) for(const [id,row] of results) {
            if(profile) row.push(profile.id);
            stagedImages[id]=row;
        }
    }
    return stagedImages;
}
