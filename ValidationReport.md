# Universal Multi Save 0.20 beta

## Package verification

SC2EditorMCP at dbd8a1f packed and reopened the mod (20 entries), demo (33) and two private KSP 3 7.1 archives (153 each). All content hashes matched their source files. Each of the three maps preloads both bank names exactly once per slot 1 through 15. The source campaign and earlier releases were preserved.

| Check | Result |
| --- | --- |
| Native editor, mod | Saved, reopened, compiled. All 363 generated GUI bodies matched the source expressions. |
| Layout | Core frame references, textures and 29 hookups passed. |
| Native editor, demo | Passed native compilation with the installed 0.20 components mod. |
| Native editor, KSP 3 Offline | Passed map-root compilation from the packed archive. The regenerated script includes 65 workers, 25 control tracking statements and one load_UMS. |
| Talv Galaxy, KSP 3 Offline | 0 errors, 0 warnings, 509 hints. |
| KSP 3 Battle.net | Packed and reopened. Script bytes and coverage report match Offline. Requires the original KSP_MOD_VoVan dependency. Online dependency resolution and clients were unavailable. |

The Offline copy omits the Battle.net dependency. Gameplay can differ. The two private test maps use KSP3_71_E20. The public release contains no campaign maps or bank data.

## What the KSP 3 generator found

- 88 supported, 190 partial, 11 unsupported and 7 unstable field paths. Partial includes 148 trigger bindings, 5 dialog fields, 25 control fields, 7 cutscene fields, 4 timers and 1 region. These are declaration counts. In-game totals depend on live instances.
- Of 196 game-time Wait sites, 192 are in 62 converted map triggers. Two waits belong to embedded library UI messages and two occur in gf_DropKSP, which has no direct callers in this export. The latter four remain native. Five workers have seven additional film boundaries. Two of these workers also have ordinary waits.
- A supported timer-array equality test captures the matching timer index as a mask. The generated button index resolves saved control field keys against current handles. An unresolved control drops the affected frame.
- This campaign has no eligible runtime registrations for the optional event proxy and no reachable nested helper with a Wait. Those paths were exercised on dedicated fixtures. The 36 AI options are exposed flags on active campaign computers. AI planning, target evaluation, internal clocks and unexposed state are outside coverage.

## Automated checks

Run python run-tests.py under src with Python 3.10+ and Node.js. The Python fixtures and 13 Node suites produced 32 passing checks. These execute selected Galaxy bodies and generated workers with substitutes for SC2 natives.

| Scenario | Evidence |
| --- | --- |
| Four to three | Real resolver and player loop exercised with a vacant slot, reordered accounts, preserved wallet, mutual allies, an enemy, CPU conflicts, replacement, strict mode and offline handles. Temporary grants are excluded from a subsequent save. |
| Eligible fallback | Newest copy has the wrong roster, second has a damaged payload, third is usable. Selection skips two copies. Bank rotation and failed writes are tested separately. The mock substitutes the payload validation predicate. |
| Nested waits | Two nested helpers, one argument evaluation, two isolated locals, 6 seconds left out of 10, original caller resumes. Recursive and early-return helpers rejected. |
| Stale invocations | Twenty reloads of two simultaneous waiters, branches, loop counters and remaining time. No duplicate test rewards. A separate guard test checks cancellation code for a real-clock GUI wait. |
| Dialog events | Rebind a click to a different handle and reject an absent binding. Twenty proxy rebuilds preserve one active timer and button subscription. Disabled endpoints do not fire. |
| Cinematics | Simulated pause, seek, remapped audience, re-creation, two blocking film boundaries and single execution of post-scene actions. |
| AI | Save 36 public flags, change them, restore them on one simulated active campaign player. |

## Still required before 1.0

Check full client restart and both files on disk, repeated loading during combat, real dialog choices, cinematic skipping, interrupted waits, map-specific UI, three unrelated maps, 500–4000 live units, player replacement and four-client Battle.net synchronization. Test a damaged newest copy on a backup bank pair. Record real save and load durations in Restore Report. BankSave has no success return. Read-back checks cannot prove durable writes, atomic cross-client persistence or an increase in network capacity. The checksum excludes localized text values. Keep both backups and the original map.


Also prepare a four-person checkpoint, reopen with the original fourth seat vacant, confirm shared unit control and save again. Verify the inactive slot retains its units and resources in the game client. Rejoin using the original account and check the temporary control grant is gone. Map-specific defeat triggers can still remove a vacant army. Verify the reduced-roster case and fallback on multiple clients before relying on them.
