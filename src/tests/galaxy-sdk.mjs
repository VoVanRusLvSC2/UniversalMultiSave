// Read only the pinned frontend, never any user script as executable JS.
import fs from "node:fs";
import path from "node:path";
import {registerHooks,createRequire} from "node:module";
import {fileURLToPath} from "node:url";
const require=createRequire(import.meta.url);
const local=fileURLToPath(new URL("../ums_scenario/frontend/recovery/",import.meta.url));
const root=process.argv[2] ? path.resolve(process.argv[2],"src/ums_scenario/frontend/recovery") : local;
registerHooks({load(url,ctx,next) {
    const r=next(url,ctx);
    if(!url.includes("/frontend/recovery/"))return r;
    return {...r,format:"module",source:String(r.source).replaceAll('"./index.js"','"."')};
}});
const sdk_parser=require(path.join(root,"parser.js")),sdk_utils=require(path.join(root,"utils.js"));
export {local,root,sdk_parser,sdk_utils};
