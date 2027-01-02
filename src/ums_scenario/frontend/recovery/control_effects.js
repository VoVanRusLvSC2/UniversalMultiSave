// Gather writes to a resolved control, including implicit writes made before
// the handle was copied to the field. Unknown uses remain visible as escapes.
function umsControlEffects({tag,spell,call,defs,sdkUI,hiddenCalls,artworkBorrow,shadowedConstants,containingFunction,visibilityOnly,borrowedReads,decorations}) {
    const uses=new Map(), factories=new Map(), helpers=new Map();
    const placements=new Map(), placementRefs=new Map();
    // A placement in the constructor tail already has identical axes and
    // all-seat scope. Reject a second writer, even in a different callback.
    function gridAnchors(owners,raw,anchors,{path}) {
        const sites=new Map(), types=new Set(raw.map(r=>r[0])), result=[];
        owners.forEach(([key,role],site)=>{
            if(role==="Control") sites.set(key,sites.has(key)?null:site);
        });
        for(const [key,site] of sites) {
            if(!types.has(site) || !key.includes("[]")) continue;
            const writes=(uses.get(key)||[]).filter(ref=>ref.parent.arguments?.[0]===ref &&
                ["DialogControlSetPosition","DialogControlSetPositionRelative"].includes(call(ref.parent)));
            if(writes.length!==1) continue;
            const expr=writes[0].parent, host=expr.arguments[3];
            if(call(expr)!=="DialogControlSetPositionRelative" || !sdkUI(expr) ||
               anchors.get(host)!==site || !host || !types.has(sites.get(path(host)))) continue;
            result.push([key,path(host)]);
        }
        return result;
    }
    // A later layout pass can position controls created by another helper.
    // Bind only complete families with a single writer per endpoint. Require
    // equal literal selectors or an immediate same-index named host handoff.
    function literalAnchors(owners,raw,relative,anchors,{path,claimIndices,namedHostReads,namedAnchors,siblingReads,fixedLinks}) {
        // The group argument is evaluated between the two selectors. A
        // helper there could advance the loop even if both getters match.
        function sameCursor(a,b,group) {
            if(tag(a)!=="ElementAccessExpression" || tag(b)!=="ElementAccessExpression" ||
               tag(a.expression)!=="Identifier" || tag(b.expression)!=="Identifier") return false;
            while(tag(group)==="PropertyAccessExpression") group=group.expression;
            if(tag(group)!=="Identifier") return false;
            const x=a.argumentExpression,y=b.argumentExpression,name=call(x);
            return umsPlacementCursors.has(name) &&
                name===call(y) && !x.arguments.length && !y.arguments.length &&
                !defs.has(name) && !hiddenCalls.has(name);
        }
        const unique=new Map(), types=new Set(raw.map(row=>row[0]));
        const meters=new Map();
        for(const [site,kind,axes] of raw) {
            if(kind==="c_triggerControlTypeProgressBar" && axes?.length===1 &&
               /^(0|[1-9]\d{0,5})$/.test(axes[0])) {
                // A reference to another cell can change the journal or
                // introduce a second handle outside this layout.
                const refs=uses.get(owners[site][0]);
                if(refs && [...refs].every(ref=>{
                    const p=ref.parent;
                    // Generated initializers clear every slot to the invalid ID.
                    if(p.left===ref && tag(p.operatorToken)==="EqualsToken" &&
                       spell(p.right)==="c_invalidDialogControlId" &&
                       !shadowedConstants.has("c_invalidDialogControlId")) return true;
                    const indices=claimIndices(ref);
                    return indices?.length===1 && indices[0]===axes[0];
                })) meters.set(site,axes[0]);
            }
        }
        owners.forEach(([key,role],site)=>{
            if(role==="Control") unique.set(key,unique.has(key)?null:site);
        });
        for(const [key,site] of unique) {
            if(!types.has(site) || (!key.includes("[]") && !siblingReads.size && !meters.size)) continue;
            const links=[];
            let closed=true;
            for(const ref of uses.get(key)||[]) {
                const expr=ref.parent;
                if(call(expr)!=="DialogControlSetPositionRelative" || expr.arguments[0]!==ref) continue;
                const host=expr.arguments[3], to=host && path(host);
                const left=claimIndices(ref), right=host && claimIndices(host);
                // Scalar -> one fixed meter cell, or that meter -> scalar.
                // Match the exact literal on every write, including later moves.
                const axis=meters.get(site)??meters.get(unique.get(to));
                const fixed=axis!==undefined && ((left?.length===1 && left[0]===axis &&
                    meters.has(site) && !to?.includes("[")) ||
                    (!key.includes("[") && right?.length===1 && right[0]===axis && meters.has(unique.get(to))));
                if(!key.includes("[") && !siblingReads.size && !fixed) { closed=false; break; }
                if(!sdkUI(expr) || !types.has(unique.get(to)) || key===to ||
                   (!fixed && !siblingReads.has(expr) && !sameCursor(ref,host,expr.arguments[1]) &&
                    (!left || !right || left.join()!==right.join() ||
                     (!namedHostReads.has(expr) && !left.every(n=>/^(0|[1-9][0-9]{0,8})$/.test(n)))))) {
                    closed=false;
                    break;
                }
                links.push([ref,host,to,fixed?axis:null]);
            }
            if(!closed || !links.length || new Set(links.map(row=>row[2])).size!==1) continue;
            if(links.every(link=>link[3]!==null)) fixedLinks.push([site,links[0][2],links[0][3]]);
            for(const [ref,host,to] of links) {
                placementRefs.set(ref,to);
                anchors.set(host,site);
            }
            const immediate=links.some(([ref])=>namedHostReads.has(ref.parent));
            (immediate ? namedAnchors : relative).push([site,links[0][2]]);
        }
    }
    function anchorRun(statements,at,host) {
        const name=spell(host);
        if(!/^[a-zA-Z_]\w*(?:\.[a-zA-Z_]\w*)*$/.test(name)) return at;
        while(at<statements.length) {
            const e=statements[at].expression;
            if(call(e)!=="DialogControlSetPositionRelative" || !sdkUI(e)) break;
            const [item,players,anchor,ref,relative,x,y]=e.arguments;
            if(call(ref)!=="DialogControlLastCreated" || !sdkUI(ref) ||
               call(players)!=="PlayerGroupAll" || players.arguments.length ||
               hiddenCalls.has(call(players)) || defs.has(call(players)) ||
               ![anchor,relative,x,y].every(a=>["Identifier","NumericLiteral"].includes(tag(a))) ||
               !/^[a-zA-Z_]\w*(?:\.[a-zA-Z_]\w*)*$/.test(spell(item)) || spell(item)===name) break;
            placementRefs.set(item,name);
            at++;
        }
        return at;
    }
    const localRoutes=[], localTests=new Set();
    // GUI switch expansions sample the event once. Only accept the immediate
    // if/else chain: no call or suspension can intervene on a fallthrough.
    function localClick(ref) {
        const test=ref.parent, branch=test.parent;
        if(test.right!==ref || spell(test.operatorToken)!=="==" ||
           tag(test.left)!=="Identifier" || tag(branch)!=="IfStatement" ||
           branch.expression!==test || defs.has("EventDialogControl") ||
           hiddenCalls.has("EventDialogControl") || hiddenCalls.has("EventPlayer") ||
           defs.has("EventPlayer")) return false;
        const alias=spell(test.left), owner=containingFunction(test), fn=defs.get(owner);
        if(!fn?.body || !fn.body.statements.some(s=>tag(s)==="VariableDeclaration" &&
            spell(s.type)==="int" && spell(s.name)===alias)) return false;
        let head=branch;
        while(head.parent?.elseStatement===head) head=head.parent;
        const list=head.parent?.statements, pos=list?.indexOf(head);
        if(!(pos>0)) return false;
        const set=list[pos-1].expression;
        if(tag(set)!=="BinaryExpression" || spell(set.operatorToken)!=="=" ||
           spell(set.left)!==alias || call(set.right)!=="EventDialogControl" ||
           set.right.arguments.length) return false;
        const tests=[];
        for(let arm=head;tag(arm)==="IfStatement";arm=arm.elseStatement) {
            const t=arm.expression;
            if(tag(t)!=="BinaryExpression" || spell(t.operatorToken)!=="==" ||
               spell(t.left)!==alias) break;
            if(/^[a-zA-Z_]\w*(?:\.[a-zA-Z_]\w*)*$/.test(spell(t.right)) &&
               ["Identifier","PropertyAccessExpression"].includes(tag(t.right))) {
                tests.push(t.right);
                continue;
            }
            // A literal slot of a record is as stable as the record itself.
            // Reject computed selectors and calls in the base expression.
            if(tag(t.right)==="ElementAccessExpression" && tag(t.right.argumentExpression)==="NumericLiteral" &&
               /^(0|[1-9]\d*)$/.test(spell(t.right.argumentExpression))) {
                let base=t.right.expression;
                while(tag(base)==="PropertyAccessExpression") base=base.expression;
                if(tag(base)!=="Identifier" || !/^[a-zA-Z_]\w*(?:\.\w+)*\[\d+\]$/.test(spell(t.right))) break;
                tests.push(t.right);
                continue;
            }
            if(tag(t.right)!=="ElementAccessExpression" ||
               tag(t.right.expression)!=="Identifier" ||
               call(t.right.argumentExpression)!=="EventPlayer" ||
               t.right.argumentExpression.arguments.length) break;
            tests.push(t.right);
        }
        for(const target of tests) {
            if(!localTests.has(target)) localRoutes.push([owner,spell(target),alias]);
            localTests.add(target);
        }
        return localTests.has(ref);
    }
    // Broadcast handles are published in a separate loop, so they have
    // no per-seat raw allocation to drive the normal effect collection.
    function broadcastClicks(sites) {
        for(const name of new Set(sites.map(s=>s.name))) {
            for(const ref of uses.get(name+"[]") || []) {
                if(tag(ref.parent)==="BinaryExpression" && !localTests.has(ref)) localClick(ref);
            }
        }
    }
    function observe(id,node) {
        if(!uses.has(id)) uses.set(id,[]);
        uses.get(id).push(node);
    }
    const conditionalWrites=new Map();
    // An AST proof for one invocation is not a summary for all calls to
    // this helper. Keep the caller as the boundary for subsequent writes.
    const pairedConstructors=new WeakMap();
    function factory(site,creator,assign,end=0,scratch=null,join=null) {
        factories.set(site,[creator,assign,end,scratch,join]);
    }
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
    const delayedTests=new Map();
    function delayedClicks(shadows) {
        const chains=[];
        if(defs.has("EventDialogControl") || hiddenCalls.has("EventDialogControl")) return chains;
        for(const [id,refs] of uses) {
            if(id.includes("[") || shadows.has(id.split(".")[0]) || !refs.some(ref=>
                ref.parent.left===ref && call(ref.parent.right)==="EventDialogControl")) continue;
            const stores=[],reads=[];
            let safe=true;
            for(const ref of refs) {
                const expr=ref.parent;
                if(tag(expr)!=="BinaryExpression" || spell(expr.operatorToken)!=="=" ||
                   tag(expr.parent)!=="ExpressionStatement") {safe=false;break;}
                if(expr.left===ref) {
                    if(spell(expr.right)==="c_invalidDialogControlId" &&
                       ["InitGlobals","umsSourceInitGlobals"].includes(containingFunction(expr))) continue;
                    if(call(expr.right)!=="EventDialogControl" || expr.right.arguments.length) {safe=false;break;}
                    stores.push(containingFunction(expr));
                } else if(expr.right===ref && tag(expr.left)==="Identifier") reads.push(expr);
                else {safe=false;break;}
            }
            if(!safe || stores.length!==1 || reads.length!==1) continue;
            const load=reads[0], local=spell(load.left), reader=containingFunction(load), fn=defs.get(reader);
            if(!fn?.body || fn.parameters.some(p=>spell(p.name)===local)) continue;
            const decl=fn.body.statements.find(s=>tag(s)==="VariableDeclaration" && spell(s.type)==="int" &&
                spell(s.name)===local && !s.initializer && s.end<load.pos);
            if(!decl) continue;
            // Only a contiguous if/else-if dispatch: no yield between taking
            // the local copy and comparing the last reachable branch.
            const seq=load.parent.parent?.statements;
            if(!seq || tag(load.parent.parent)!=="Block") continue;
            const tests=new Set();
            let branch=seq[seq.indexOf(load.parent)+1];
            while(tag(branch)==="IfStatement") {
                let cond=branch.expression;
                while(tag(cond)==="ParenthesizedExpression") cond=cond.expression;
                tests.add(cond);
                branch=branch.elseStatement;
            }
            const targets=[];
            safe=umsEveryNode(fn.body,n=>{
                if(tag(n)!=="Identifier" || spell(n)!==local || n===decl.name || n===load.left) return true;
                const test=n.parent;
                if(tag(test)!=="BinaryExpression" || test.left!==n || spell(test.operatorToken)!=="==" ||
                   !tests.has(test) || test.pos<load.end) return false;
                const rhs=test.right;
                if(!/^(?:lib\w+_)?gv_\w+(?:\.\w+)*(?:\[(?:0|[1-9][0-9]{0,6})\])?$/.test(spell(rhs)) ||
                   shadows.has(spell(rhs).split(/[.\[]/)[0])) return false;
                targets.push(rhs);
                return true;
            });
            if(!safe || !targets.length || tests.size!==targets.length || targets.length>30) continue;
            chains.push([id,stores[0],reader,local,targets.map(spell)]);
            for(const target of targets) delayedTests.set(target,id);
        }
        return chains;
    }
    // A yielded LastCreated is never itself proof. Keep these records out of
    // rawControls until the frame compiler confirms the exact destination.
    // A selector stores references, never a second copy of the widget.
    // Keep every write and read in the proof. Only direct wildcard clicks
    // are eligible, and only the staged pass can opt into this evidence.
    const selectorUses=new Map(), selectors=[];
    function selectorArrays(shadows) {
        if(defs.has("EventDialogControl") || hiddenCalls.has("EventDialogControl") ||
           defs.has("EventPlayer") || hiddenCalls.has("EventPlayer")) return;
        const variants=new Map();
        for(const key of uses.keys()) {
            const base=key.split("[")[0];
            variants.set(base,1+(variants.get(base)||0));
        }
        for(const [id,refs] of uses) {
            if(!/^[a-zA-Z_]\w*(?:\[\])+$/.test(id)) continue;
            const root=id.split("[")[0];
            if(shadows.has(root) || variants.get(root)!==1) continue;
            const assignments=[], tests=[];
            const valid=refs.every(ref=>{
                const expr=ref.parent;
                if(tag(expr)!=="BinaryExpression") return false;
                if(expr.left===ref && spell(expr.operatorToken)==="=" && tag(expr.parent)==="ExpressionStatement") {
                    if(spell(expr.right)==="c_invalidDialogControlId") return true;
                    if(tag(expr.right)!=="Identifier" || shadows.has(spell(expr.right))) return false;
                    assignments.push(expr.right);
                    return true;
                }
                if(expr.right!==ref || spell(expr.operatorToken)!=="==" ||
                   call(expr.left)!=="EventDialogControl" || expr.left.arguments.length) return false;
                for(let n=ref;tag(n)==="ElementAccessExpression";n=n.expression) {
                    const a=n.argumentExpression;
                    if(!["NumericLiteral","Identifier"].includes(tag(a)) &&
                       !(call(a)==="EventPlayer" && !a.arguments.length)) return false;
                }
                tests.push([containingFunction(ref),spell(ref)]);
                return true;
            });
            if(!valid || !assignments.length || !tests.length) continue;
            for(const rhs of assignments) selectorUses.set(rhs,id);
            selectors.push([id,[...new Set(assignments.map(spell))].sort(),tests]);
        }
    }
    const stagedPositions=[],priorPositions=[];
    function staged(shadows) {
        selectorArrays(shadows);
        const result=[];
        for(const [id,refs] of uses) {
            if(!/^[a-zA-Z_]\w*$/.test(id) || shadows.has(id)) continue;
            const writes=refs.filter(n=>n.parent.left===n &&
                tag(n.parent.operatorToken)==="EqualsToken" &&
                spell(n.parent.right)!=="c_invalidDialogControlId");
            if(writes.length!==1) continue;
            const set=writes[0].parent;
            if(call(set.right)!=="DialogControlLastCreated" || !sdkUI(set.right)) continue;
            const list=set.parent.parent?.statements, at=list?.indexOf(set.parent);
            if(!(at>=2) || set.parent.expression!==set) continue;
            // Some editor images are positioned on the resumed cursor before
            // the field receives the ID. Accept only an all-seat placement
            // without calls in its operands. The worker must mirror both arms.
            const pos=list[at-1].expression;
            const placed=call(pos)==="DialogControlSetPosition";
            const prior=placed && pos.arguments.length===5 && tag(pos.arguments[0])==="Identifier" && spell(pos.arguments[0])===id;
            if(placed && (at<3 || !sdkUI(pos) || pos.arguments.length!==5 ||
               (!prior && (call(pos.arguments[0])!=="DialogControlLastCreated" || !sdkUI(pos.arguments[0]))) ||
               call(pos.arguments[1])!=="PlayerGroupAll" || pos.arguments[1].arguments.length ||
               hiddenCalls.has("PlayerGroupAll") || defs.has("PlayerGroupAll") ||
               !pos.arguments.slice(2).every(a=>["Identifier","NumericLiteral"].includes(tag(a))))) continue;
            const wait=list[at-(placed?2:1)].expression, origin=list[at-(placed?3:2)].expression;
            if(call(wait)!=="Wait" || defs.has("Wait") || hiddenCalls.has("Wait") || !sdkUI(origin)) continue;
            if(placed || call(origin)==="DialogControlCreate") {
                if(call(origin)!=="DialogControlCreate" || origin.arguments.length!==2 ||
                   spell(origin.arguments[1])!=="c_triggerControlTypeImage" ||
                   shadowedConstants.has("c_triggerControlTypeImage")) continue;
            } else if(!["libNtve_gf_CreateDialogItemLabel","libNtve_gf_CreateDialogItemButton"].includes(call(origin))) continue;
            const parent=origin.arguments[0];
            if(tag(parent)!=="Identifier" || shadows.has(spell(parent))) continue;
            // Do not infer a constructor baseline across another yield.
            const site="staged:"+id;
            factory(site,origin,set,at+1,wait);
            const [entry]=collect([[site]],{[site]:[id]},true);
            factories.delete(site);
            if(placed) (prior ? priorPositions : stagedPositions).push([id,...pos.arguments.slice(2).map(spell)]);
            result.push([containingFunction(set),spell(parent),entry]);
        }
        return result;
    }
    // Some builders allocate a run of sibling images, then establish
    // their stacking order together. Cross only straight-line stock calls.
    // A branch, yield, helper, indexed write or alias ends the proof.
    function groupedPriority(list,at,assign,origin) {
        const image="libNtve_gf_CreateDialogItemImage";
        const priority="libNtve_gf_SetDialogItemRenderPriority";
        if(call(origin)!==image || !sdkUI(origin) || tag(assign.left)!=="Identifier") return false;
        const target=spell(assign.left), siblings=new Set([target]);
        const pure=new Map([["StringToText",1],["StringExternal",1],["Color",3],["ColorWithAlpha",4]]);
        function constant(n) {
            if(["Identifier","NumericLiteral","StringLiteral","TrueKeyword","FalseKeyword"].includes(tag(n))) return true;
            if(tag(n)==="PrefixUnaryExpression") return tag(n.operand)==="NumericLiteral" && spell(n).startsWith("-");
            const f=call(n);
            return pure.has(f) && !defs.has(f) && !hiddenCalls.has(f) &&
                pure.get(f)===n.arguments.length && n.arguments.every(constant);
        }
        for(let i=at+1;i<list.length;i++){
            if(tag(list[i])!=="ExpressionStatement") return false;
            const e=list[i].expression;
            if(!sdkUI(e)) return false;
            if(call(e)===image && e.arguments.every(constant)){
                const next=list[++i];
                if(tag(next)!=="ExpressionStatement") return false;
                const claim=next.expression;
                if(tag(claim)!=="BinaryExpression" || spell(claim.operatorToken)!=="=" ||
                    tag(claim.left)!=="Identifier" || siblings.has(spell(claim.left)) ||
                    call(claim.right)!=="DialogControlLastCreated" || !sdkUI(claim.right)) return false;
                siblings.add(spell(claim.left));
                continue;
            }
            if(call(e)!==priority) return false;
            const [item,value,group]=e.arguments;
            if(!siblings.has(spell(item)) || tag(value)!=="NumericLiteral" ||
               call(group)!=="PlayerGroupAll" || group.arguments.length ||
               defs.has(call(group)) || hiddenCalls.has(call(group))) return false;
            if(spell(item)===target) return true;
        }
        return false;
    }
    const slotEffects=[];
    // A selected item is a reference into an owning array. Fold writes
    // through that reference into the owner's effects only when every use
    // is a direct copy, a checked comparison or an explicit SDK setter.
    // An event token can be copied into a local and compared inside a grid
    // loop. Account for all aliases before attributing the setter to the grid.
    function gridClick(ref,sources) {
        const test=ref.parent, fn=defs.get(containingFunction(test));
        if(!fn?.body || test.right!==ref || spell(test.operatorToken)!=="==" ||
           tag(test.left)!=="Identifier" || hiddenCalls.has("EventDialogControl") ||
           defs.has("EventDialogControl")) return null;
        const id=spell(test.left);
        const locals=fn.body.statements.filter(s=>tag(s)==="VariableDeclaration" && spell(s.name)===id);
        if(locals.length!==1 || locals[0].initializer || spell(locals[0].type)!=="int") return null;
        const samples=fn.body.statements.filter(s=>{
            const e=s.expression;
            return tag(s)==="ExpressionStatement" && tag(e)==="BinaryExpression" &&
                spell(e.operatorToken)==="=" && spell(e.left)===id &&
                call(e.right)==="EventDialogControl" && !e.right.arguments.length;
        });
        if(samples.length!==1 || samples[0].end>test.pos) return null;
        const sample=samples[0], writes=new Set();
        const next=fn.body.statements[fn.body.statements.indexOf(sample)+1];
        // The tint must be applied before any intervening action could
        // yield or retire the clicked handle. Later comparisons only read it.
        let direct=false;
        for(const site of sources) {
            const p=site.parent;
            if(tag(p)==="BinaryExpression" && p.right===site && spell(p.operatorToken)==="==" &&
               call(p.left)==="EventDialogControl" && !p.left.arguments.length &&
               containingFunction(p)===containingFunction(test)) direct=true;
        }
        if(!direct) return null;
        const closed=umsEveryNode(fn.body,n=>{
            if(tag(n)!=="Identifier" || spell(n)!==id || n===locals[0].name || n===sample.expression.left) return true;
            const p=n.parent;
            if(n.pos<sample.pos) return tag(p)==="BinaryExpression" && p.left===n &&
                spell(p.operatorToken)==="=" && ["0","c_invalidDialogControlId"].includes(spell(p.right));
            if(tag(p)==="BinaryExpression" && p.left===n && spell(p.operatorToken)==="==" &&
               sources.has(p.right)) return true;
            if(next?.expression===p && call(p)==="libNtve_gf_SetDialogItemColor" && p.arguments[0]===n && sdkUI(p)) {
                writes.add(call(p));
                return true;
            }
            return false;
        });
        return closed?writes:null;
    }

    function selected(rows,owners) {
        const copies=new Map(), bySite=[];
        for(const row of rows) {
            const aliases=row[3][1], name=owners[row[0]][0];
            if(!aliases.length || !name.endsWith("[]")) continue;
            copies.set(name,aliases);
            bySite.push(row);
        }
        return collect(bySite,owners,false,copies).map(row=>[copies.get(row[0]),row]);
    }
    function collect(rows,owners,staging=false,copies=null,workerWrites=null,activeImages=null) {
        const result=new Map();
        for(const [site] of rows) {
            const id=owners[site][0];
            if(!result.has(id)) result.set(id,{writes:new Set(),events:new Set(),makers:new Set(),unknown:new Set()});
            const group=result.get(id);
            if(!factories.has(site)) {group.unknown.add("origin");continue;}
            const [origin,assign,end,scratch,join]=factories.get(site);
            const constructor=pairedConstructors.get(origin) || origin;
            const name=call(constructor);
            group.makers.add(call(origin));
            if(!sdkUI(constructor)) for(const op of helper(name)) group.writes.add(op);
            if(name==="libNtve_gf_CreateDialogItemLabel" && spell(constructor.arguments[8])!=="false")
                group.unknown.add("writeout");
            const baseline=new Set(), initialWrites=new Set();
            let activeColor=false;
            function initial(e) {
                initialWrites.add(call(e));
                group.writes.add(call(e));
                const seats=e.arguments.at(-1);
                if(call(e)==="libNtve_gf_SetDialogItemDesaturationColor" &&
                   call(seats)==="PlayerGroupActive" && !seats.arguments.length &&
                   !defs.has("PlayerGroupActive") && !hiddenCalls.has("PlayerGroupActive")) activeColor=true;
                if(call(e.arguments.at(-1))==="PlayerGroupAll" &&
                   !defs.has("PlayerGroupAll") && !hiddenCalls.has("PlayerGroupAll")) baseline.add(call(e));
            }
            const list=assign.parent.parent.statements;
            if(!list || !list.includes(assign.parent)) {group.unknown.add("scope");continue;}
            const at=list.indexOf(assign.parent);
            // A closed branch group is a single origin. Its alternatives
            // have already been checked for identical constructor defaults.
            for(let i=at-1;i>=0 && origin.parent!==assign && list[i]!==join && list[i].expression!==origin;i--) {
                const e=list[i].expression;
                if(scratch && e===scratch) continue;
                // The union of branch writes is required for restoration.
                // No single arm establishes an unconditional initial value.
                if(decorations.has(list[i])) {
                    for(const op of decorations.get(list[i])) {
                        group.writes.add(op);
                        initialWrites.add(op);
                    }
                    continue;
                }
                // The ordinary use walk records the write on the named
                // previous handle. It is not a new-image baseline.
                if(staging && i===at-1 && call(e)==="DialogControlSetPosition" &&
                   spell(e.arguments[0])===id) continue;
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
            // Conditional writes belong only to this publication site.
            // Neither arm is evidence of a constructor default.
            for(const op of conditionalWrites.get(site)||[]) {
                group.writes.add(op);
                initialWrites.add(op);
            }
            if(!staging && !copies && !workerWrites && id.endsWith("[]")) {
                slotEffects.push([site,name,[...initialWrites].sort(),[...baseline].sort()]);
            }
            if(groupedPriority(list,at,assign,origin)) baseline.add("libNtve_gf_SetDialogItemRenderPriority");
            // An unconditional write on one branch is insufficient when
            // another constructor of the same family skips that property.
            group.baseline=group.baseline===undefined ? baseline :
                new Set([...group.baseline].filter(op=>baseline.has(op)));
            group.activeColor=(group.activeColor??true) && activeColor;
        }
        const output=[];
        for(const [id,g] of result) {
            const peers=copies?.get(id)||[];
            const sources=copies?new Set(uses.get(id)||[]):uses.get(id)||[], destinations=new Set();
            for(const peer of peers) {
                const refs=uses.get(peer)||[];
                if(!refs.length) g.unknown.add("missing:"+peer);
                for(const ref of refs) {
                    const p=ref.parent, op=tag(p)==="BinaryExpression"?spell(p.operatorToken):"";
                    if(op==="=" && p.left===ref) {
                        if(sources.has(p.right)) destinations.add(ref);
                        else if(!["0","c_invalidDialogControlId"].includes(spell(p.right))) g.unknown.add("mixed:"+peer);
                    } else if(op==="==" || op==="!=") {
                        const other=p.left===ref?p.right:p.left;
                        if(call(other)==="EventDialogControl" && !other.arguments.length &&
                           !defs.has("EventDialogControl") && !hiddenCalls.has("EventDialogControl")) {
                            g.events.add(containingFunction(p));
                        } else if(!sources.has(other) && !["0","c_invalidDialogControlId"].includes(spell(other))) {
                            g.unknown.add("comparison:"+peer);
                        }
                    } else if(sdkUI(p) && p.arguments[0]===ref &&
                              ["libNtve_gf_SetDialogItemImage","DialogControlSetVisible","DialogControlSetEnabled"].includes(call(p))) {
                        g.writes.add(call(p));
                    } else g.unknown.add("escape:"+peer);
                }
            }
            for(const ref of sources) {
                // A proven private mailbox is not an opaque escape. Keep
                // the worker's effects on this exact AST operand only.
                if(workerWrites?.has(ref)) {
                    for(const op of workerWrites.get(ref)) g.writes.add(op);
                    continue;
                }
                const p=ref.parent, name=call(p);
                if(tag(p)==="BinaryExpression") {
                    if(p.left===ref && tag(p.operatorToken)==="EqualsToken") continue; // checked by raw_kinds
                    if(copies && destinations.has(p.left) && p.right===ref && spell(p.operatorToken)==="=") continue;
                    if(copies && ["==","!="].includes(spell(p.operatorToken)) &&
                       peers.some(peer=>uses.get(peer)?.includes(p.left===ref?p.right:p.left))) continue;
                    const grid=copies && gridClick(ref,sources);
                    if(grid) {
                        g.events.add(containingFunction(p));
                        for(const setter of grid) g.writes.add(setter);
                        continue;
                    }
                    if(staging && selectorUses.has(ref)) {
                        g.unknown.add("selector:"+selectorUses.get(ref));
                        continue;
                    }
                    if(localTests.has(ref) || localClick(ref)) {g.events.add(containingFunction(p));continue;}
                    if(delayedTests.has(ref)) {g.unknown.add("dispatch:"+delayedTests.get(ref)); continue;}
                    const borrowed=artworkBorrow(ref);
                    if(borrowed) {
                        for(const setter of borrowed) g.writes.add(setter);
                        continue;
                    }
                    if(umsUnusedLocalCopy(ref,tag,spell)) continue;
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
                if(sdkUI(p) && p.arguments[0]===ref) {
                    if(name==="DialogControlSetPositionRelative") {
                        if(!placements.has(id)) placements.set(id,new Set());
                        placements.get(id).add(placementRefs.get(ref)||"?");
                    }
                    g.writes.add(name);continue;
                }
                if(name==="DialogControlSetPositionRelative" && sdkUI(p) && p.arguments[3]===ref) continue;
                g.unknown.add(name||tag(p));
            }
            if(activeImages && g.activeColor && !id.includes("[") && !g.unknown.size &&
               g.makers.size===1 && g.makers.has("libNtve_gf_CreateDialogItemImage")) activeImages.push(id);
            output.push([id,...[g.makers,g.writes,g.events,g.unknown,g.baseline||new Set()].map(s=>[...s].sort())]);
        }
        return output;
    }
    // A window can be the first argument of both a mutator and a child
    // constructor. Keep child dependencies separate from surface effects.
    // A clear is safe only when the very same handle was destroyed in
    // this straight-line cleanup. A bare assignment can orphan a live UI.
    function clearedWindow(expr,ref) {
        const block=expr.parent.parent, list=block.statements;
        if(shadowedConstants.has("c_invalidDialogId") || shadowedConstants.has("c_invalidDialogControlId") ||
           !list || expr.parent.expression!==expr || spell(expr.right)!=="c_invalidDialogId") return false;
        // An indexed slot can alias a sibling during a cleanup run. Only
        // accept adjacent destruction and reset with identical stable axes.
        if (tag(ref)==="ElementAccessExpression") {
            let item=ref;
            while(tag(item)==="ElementAccessExpression") {
                if(!["Identifier","NumericLiteral"].includes(tag(item.argumentExpression))) return false;
                item=item.expression;
            }
            while(tag(item)==="PropertyAccessExpression") item=item.expression;
            if(tag(item)!=="Identifier") return false;
            const prev=list[list.indexOf(expr.parent)-1];
            if(tag(prev)!=="ExpressionStatement") return false;
            const drop=prev.expression;
            return call(drop)==="DialogDestroy" && sdkUI(drop) && drop.arguments.length===1 &&
                spell(drop.arguments[0])===spell(ref);
        }
        if(!/^[a-zA-Z_]\w*(?:\.\w+)*$/.test(spell(ref))) return false;
        for(let i=list.indexOf(expr.parent)-1;i>=0;i--) {
            const prev=list[i].expression;
            if(!prev) break;
            if(call(prev)==="DialogDestroy" && sdkUI(prev) && prev.arguments.length===1) {
                const target=spell(prev.arguments[0]);
                if(target===spell(ref)) return true;
                if(/^[a-zA-Z_]\w*(?:\.\w+)*$/.test(target)) continue;
            }
            if(tag(prev)==="BinaryExpression" && spell(prev.operatorToken)==="=" &&
               ["c_invalidDialogControlId","c_invalidDialogId"].includes(spell(prev.right)) &&
               /^[a-zA-Z_]\w*(?:\.\w+)*$/.test(spell(prev.left)) && spell(prev.left)!==spell(ref)) continue;
            break;
        }
        return false;
    }
    const fixedBorrows=[], fixedHides=[];
    // Match actual call nodes, not just factory names. A second call to
    // the same SDK helper in another trigger would add an unowned child.
    function closedNamed(preset) {
        const closed=[];
        for(const [owner,calls] of preset.namedRosters) {
            const found=new Set();
            for(const ref of uses.get(owner)||[]) {
                const p=ref.parent, name=call(p);
                if(p.arguments?.[0]===ref && sdkUI(p) &&
                   (name==="DialogControlCreate" || name.startsWith("libNtve_gf_CreateDialogItem")))
                    found.add(p);
            }
            if(found.size===calls.size && [...calls].every(node=>found.has(node))) closed.push(owner);
        }
        return closed;
    }
    function windows(owners,fixed) {
        const candidates=new Set(fixed.map(site=>site[0]));
        const ids=new Set(owners.filter(row=>row[1]==="Dialog").map(row=>row[0]));
        const result=[];
        for(const id of ids) {
            const writes=new Set(), escapes=new Set(), children=new Set();
            let origins=0;
            const borrows=[];
            let invalidBorrow=false, hides=0, invalidHide=false;
            for(const ref of uses.get(id)||[]) {
                const p=ref.parent, name=call(p);
                if(tag(p)==="BinaryExpression") {
                    const op=spell(p.operatorToken);
                    if(op==="=" && p.left===ref) {
                        if(["DialogCreate","DialogLastCreated"].includes(call(p.right)) && sdkUI(p.right)) {
                            origins++;
                            continue;
                        }
                        if(clearedWindow(p,ref)) {
                            writes.add("ClearDestroyedDialog");
                            continue;
                        }
                        if(["0","c_invalidDialogId"].includes(spell(p.right)) &&
                           ["InitGlobals","umsSourceInitGlobals"].includes(containingFunction(p))) continue;
                    }
                    // Comparing the current event's owner consumes the fresh
                    // dialog ID synchronously. A cached control could be stale.
                    const other=p.left===ref?p.right:p.left;
                    if((op==="==" || op==="!=") && call(other)==="DialogControlGetDialog" &&
                       other.arguments.length===1 && !defs.has("DialogControlGetDialog") &&
                       !hiddenCalls.has("DialogControlGetDialog")) {
                        const event=other.arguments[0];
                        if(call(event)==="EventDialogControl" && event.arguments.length===0 &&
                           !defs.has("EventDialogControl") && !hiddenCalls.has("EventDialogControl")) {
                            writes.add("EventDialogOwnerRead");
                            continue;
                        }
                    }
                    if(["==","!=",">","<"].includes(op) &&
                       ["0","c_invalidDialogId"].includes(spell(p.left===ref?p.right:p.left))) continue;
                }
                if(sdkUI(p) && p.arguments[0]===ref) {
                    if(name==="DialogControlCreate" || name.startsWith("libNtve_gf_CreateDialogItem"))
                        children.add(name);
                    else writes.add(name);
                    continue;
                }
                // Keep escapes visible to every other lifetime analysis. Only the
                // fixed-window pass checks the exact generated helper body.
                if(candidates.has(id) && name==="UMSL47_HideDialog") {
                    if(p.arguments.length===1 && p.arguments[0]===ref &&
                       tag(p.parent)==="ExpressionStatement" && p.parent.expression===p &&
                       !hiddenCalls.has(name)) hides++;
                    else invalidHide=true;
                }
                if(candidates.has(id)) {
                    const context={tag,spell,call,defs,sdkUI,hiddenCalls};
                    const helpers=tag(p)==="BinaryExpression" ? umsWindowBorrow(ref,context) :
                        umsDirectWindowParent(ref,context) ? [name] : null;
                    if(helpers) borrows.push([id,ref.pos,helpers]);
                    else invalidBorrow=true;
                }
                escapes.add(name||tag(p));
            }
            if(!invalidBorrow) fixedBorrows.push(...borrows);
            if(hides && !invalidHide) fixedHides.push(id);
            result.push([id,origins,...[writes,children,escapes].map(items=>[...items].sort())]);
        }
        return result;
    }
    // Only separate literal cells of heterogeneous arrays. A single dynamic
    // reader (including a whole-array argument) invalidates the entire proof.
    function literalCells(file,shadows) {
        const output=[];
        for(const decl of file.statements) {
            if(tag(decl)!=="VariableDeclaration" || decl.initializer) continue;
            const name=spell(decl.name), type=spell(decl.type);
            const refs=uses.get(name+"[]");
            if(!refs || uses.has(name) || shadows.has(name) || !/^int\[[1-9][0-9]{0,3}\]$/.test(type)) continue;
            const size=Number(type.slice(4,-1)), cells=new Map(), clears=[];
            let invalid=false;
            for(const ref of refs) {
                if(tag(ref)!=="ElementAccessExpression" || spell(ref.expression)!==name) {invalid=true;break;}
                const idx=ref.argumentExpression, slot=spell(idx), p=ref.parent;
                const store=tag(p)==="BinaryExpression" && p.left===ref && spell(p.operatorToken)==="=";
                if(!/^(0|[1-9][0-9]*)$/.test(slot) || Number(slot)>=size) {
                    if(!store || tag(idx)!=="Identifier" || !["InitGlobals","umsSourceInitGlobals"].includes(containingFunction(p)) ||
                       spell(p.right)!=="c_invalidDialogControlId" || tag(p.parent)!=="ExpressionStatement" ||
                       tag(p.parent.parent)!=="Block") {invalid=true;break;}
                    clears.push([p.parent.end,slot]);
                    continue;
                }
                if(!cells.has(slot)) cells.set(slot,{spans:[],writers:0,relative:false});
                const cell=cells.get(slot);
                cell.spans.push([ref.pos,ref.end]);
                if(!store) continue;
                cell.writers++;
                if(call(p.right)!=="DialogControlLastCreated" || !sdkUI(p.right)) continue;
                const stmt=p.parent, list=stmt.parent?.statements;
                for(let j=(list?.indexOf(stmt)??0)-1;j>=0;j--) {
                    const op=list[j].expression;
                    if(!op || !sdkUI(op) || call(op.arguments[0])!=="DialogControlLastCreated") break;
                    if(call(op)==="DialogControlSetPositionRelative") cell.relative=true;
                }
            }
            if(invalid || cells.size<2 || ![...cells.values()].some(c=>!c.relative)) continue;
            for(const [slot,cell] of cells) {
                if(cell.relative && cell.writers===1) output.push([name,slot,decl.end,cell.spans,clears]);
            }
        }
        return output;
    }
    // Distinguish later writes to a fixed slot from mutations through a
    // computed selector. A dynamic selector must be safe for every kind.
    function slotWrites() {
        const output=[];
        for(const [id,refs] of uses) {
            if(!id.endsWith("[]")) continue;
            for(const ref of refs) {
                const p=ref.parent;
                if(!sdkUI(p) || p.arguments[0]!==ref) continue;
                const arg=ref.argumentExpression;
                const slot=tag(arg)==="NumericLiteral" && /^(0|[1-9]\d*)$/.test(spell(arg))?spell(arg):"*";
                output.push([id,slot,call(p)]);
            }
        }
        return output;
    }
    function listWriters(name) {
        return umsListWriters(uses.get(name)||[], {call,spell,tag,sdkUI,defs,hiddenCalls});
    }
    return {listWriters,pairedConstructors,conditionalWrites,selected,closedNamed,broadcastClicks,slotEffects,slotWrites,gridAnchors,fixedBorrows,fixedHides,staged,stagedPositions,priorPositions,selectors,literalAnchors,anchorRun,placements,localRoutes,observe,factory,collect,windows,literalCells,delayedClicks};
}
