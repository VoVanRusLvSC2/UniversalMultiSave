// Use a trusted local SC2 Galaxy Trigger Recovery checkout. No map code is executed.
import {readFileSync, writeFileSync} from "node:fs";
import {resolve} from "node:path";
import {pathToFileURL} from "node:url";

const [root, original, generated, report] = process.argv.slice(2);
if (!report) throw Error("Usage: node recovery-audit.mjs RECOVERY_ROOT input.galaxy output.galaxy audit.json");
const sdk = name => import(pathToFileURL(resolve(root, "src/sdk/core/modules/galaxy/language-core", name)));
const {Parser} = await sdk("parser.js");
const {forEachChild, getKindName} = await sdk("utils.js");

function analyze(path) {
  const text = readFileSync(path, "utf8").replace(/^\uFEFF/, "");
  const file = new Parser().parseFile(path, text);
  const diagnostics = [...file.parseDiagnostics, ...file.additionalSyntacticDiagnostics]
    .map(d => ({offset:d.start, message:String(d.messageText ?? d.message)}));
  const functions = new Map();
  const spelling = n => text.slice(n.pos,n.end).trim();
  let count = 0;
  function walk(n, owner) {
    ++count;
    const kind = getKindName(n.kind);
    if (kind === "FunctionDeclaration" && n.body && n.name) {
      owner = spelling(n.name);
      functions.set(owner, []);
    }
    if (kind === "CallExpression" && owner) {
      functions.get(owner).push({name:spelling(n.expression), offset:n.pos, arity:n.arguments.length});
    }
    forEachChild(n, child => { walk(child,owner); });
  }
  walk(file,null);
  return {functions, count, diagnostics};
}
const before = analyze(original), after = analyze(generated);
const missing = [], review = [];
for (const [owner, calls] of before.functions) {
  const result = after.functions.get(owner);
  if (!result) {missing.push(owner); continue;}
  const inventory = new Map();
  const key = (name,arity) => name + "/" + arity;
  // The compiler delegates suspended trigger bodies to their generated runners.
  const expanded = [...result];
  const visited = new Set();
  for (const {name,arity} of expanded) {
    if (/^UMSW_Run\d+$/.test(name) && !visited.has(name) && !before.functions.has(name)) {
      visited.add(name);
      expanded.push(...(after.functions.get(name) ?? []));
    }
    const k = key(name.replace(/^UMSX_/,""),arity);
    inventory.set(k,(inventory.get(k) ?? 0)+1);
  }
  for (const site of calls) {
    const k = key(site.name,site.arity);
    if (inventory.get(k)) inventory.set(k,inventory.get(k)-1);
    else review.push({owner,...site});
  }
}
const summary = tree => ({nodes:tree.count, functions:tree.functions.size, diagnostics:tree.diagnostics.length});
const totals = {before:summary(before),after:summary(after),missing:missing.length,review:review.length};
console.log(JSON.stringify(totals));
writeFileSync(report,JSON.stringify({totals,missing,review,inputErrors:before.diagnostics,
  outputErrors:after.diagnostics,sourceCalls:Object.fromEntries(before.functions)},null,2));
// Intentional lowering can move calls into continuations. Require review, never infer equivalence.
if (before.diagnostics.length || after.diagnostics.length || missing.length || review.length) process.exitCode = 1;
