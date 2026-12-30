// Execute the shipped Galaxy functions. The mock engine refuses speed
// changes while locked and enforces the minimum, including on fresh loads.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import vm from 'node:vm';
import { trackedSource } from './tracked-source.mjs';

const script = readFileSync(process.argv[2] ??
    new URL('../ums_scenario/galaxy/SpeedPolicy54.galaxy', import.meta.url), 'utf8');
let state, bank, error, ignore, writes;
const api = vm.createContext({
    uxN: 0, uxKey: [], uxValue: [], uxSkipped: 0, uxReplayed: 0,
    c_gameSpeedSlower: 0, c_gameSpeedFaster: 4, IntToString: String,
    libA55E0401_gv_ums_src: 1, libA55E0401_gv_ums_sec: 'test',
    UMS_SaveInt: (k,v) => { bank['I'+k] = v; },
    UMS_LoadInt: k => bank['I'+k] ?? 0,
    UMSX_BankKeyExists: (_, section, k) => section === 'test' && Object.hasOwn(bank,k),
    DataTableSetString: (_,key,value) => { assert.equal(key,'UMS.VerifyError'); error = value; },
    GameIsSpeedLocked: () => state.lock,
    GameGetSpeedValue: () => state.value,
    GameGetSpeedValueMinimum: () => state.min,
    GameSetSpeedLocked: v => { writes++; if (ignore !== 'lock') state.lock = v; },
    GameSetSpeedValueMinimum: v => {
        writes++;
        if (!state.lock && ignore !== 'min') {
            state.min = v;
            state.value = Math.max(v,state.value);
        }
    },
    GameSetSpeedValue: v => {
        writes++;
        if (!state.lock && ignore !== 'value' && v >= state.min) state.value = v;
    },
});
function install(src, names) {
    for (const name of names) {
        const found = src.match(new RegExp('^\\w+ '+name+'\\(\\)\\s*\\{[^]*?^\\}', 'gm'));
        assert.equal(found?.length, 1, name);
        const code = found[0].replace(/^\w+ /,'function ')
            .replace(/^(\s*)(int|string|bool) /gm,'$1let ');
        vm.runInContext(code,api);
    }
}
install(trackedSource,['UMSX_SavePresentation','UMSX_LoadPresentation']);
install(script,['UMS54_SpeedLock','UMS54_SaveSpeed','UMS54_ValidSpeed','UMS54_RestoreSpeed']);
function save(original) {
    bank = {};
    state = {...original};
    api.UMS54_SaveSpeed();
    api.UMSX_SavePresentation();
    assert.equal(api.UMS54_ValidSpeed(),true);
    return {...bank};
}
function load(other) {
    state = {...other};
    error = '';
    writes = 0;
    assert.equal(api.UMSX_LoadPresentation(),0);
    assert.equal(writes,0,'legacy pass raced policy restore');
    api.UMS54_RestoreSpeed();
}
const low = {min:0, value:0, lock:false};
const high = {min:3, value:4, lock:true};
for (const snapshot of [low,high,{...low,lock:true},{...high,lock:false}]) {
    const saved = save(snapshot);
    for (let n=0; n<100; n++) {
        const changed = n%2 ? low : high;
        load(changed);
        assert.equal(error,'');
        assert.deepEqual(state,snapshot);
        if (snapshot === changed) assert.equal(writes,0);
        // Re-run the difficulty change, rewind again, then re-save.
        api.GameSetSpeedLocked(false);
        api.GameSetSpeedValueMinimum(changed.min);
        api.GameSetSpeedValue(changed.value);
        api.GameSetSpeedLocked(changed.lock);
        assert.deepEqual(state,changed);
        load(changed);
        assert.deepEqual(save(state),saved);
    }
}
for (const key of ['IXSpeedLock54','IXSpeedMin54','IXSpeed']) {
    save(low);
    delete bank[key];
    assert.equal(api.UMS54_ValidSpeed(),false);
    writes = 0;
    api.UMS54_RestoreSpeed();
    assert.match(error,/Invalid game speed/);
    assert.equal(writes,0);
}
for (const bad of [{IXSpeedLock54:0},{IXSpeedLock54:3},{IXSpeedMin54:1},{IXSpeedMin54:-1},{IXSpeed:5}]) {
    save(low);
    Object.assign(bank,bad);
    assert.equal(api.UMS54_ValidSpeed(),false);
}
for (ignore of ['lock','value','min']) {
    save(high);
    load(low);
    assert.match(error,/expected .* observed/);
}
ignore = undefined;
state = {...low};
bank = {IXSpeed:4};
api.UMSX_LoadPresentation();
assert.equal(state.value,4,'speed-only map retains the existing fallback');
console.log('Speed policy: 4 x 100 rewind/action cycles, missing and corrupt records, write refusals, legacy fallback');
