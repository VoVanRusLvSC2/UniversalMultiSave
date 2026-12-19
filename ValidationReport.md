# Universal Multi Save 0.22 beta

## Package verification

The local SC2EditorMCP workflow packed and reopened the mod (20 entries), demo (33) and two private KSP 3 7.1 archives (153 each). All content hashes matched their source files. Each of the three maps preloads both bank names exactly once per slot 1 through 15. The source campaign and earlier releases were preserved.

| Check | Result |
| --- | --- |
| Native editor, mod | Saved, reopened, compiled. All 367 generated GUI bodies matched the source expressions. |
| Layout | Core frame references, textures and 29 hookups passed. |
| Native editor, demo | Passed native compilation with the installed 0.22 components mod. |
| Native editor, KSP 3 Offline | Passed map-root compilation from the packed archive. The regenerated script includes 68 workers, 25 control tracking statements, one load_UMS and six named attack clocks. Regenerating the Offline copy reproduced its script, Triggers, BankList.xml and TSV byte for byte. |
| Talv Galaxy, KSP 3 Offline | 0 errors, 0 warnings, 509 hints. |
| KSP 3 Battle.net | Packed and reopened. Script bytes and coverage report match Offline. Requires the original KSP_MOD_VoVan dependency. Online dependency resolution and clients were unavailable. |

The Offline copy omits the Battle.net dependency. Gameplay can differ. The two private test maps use KSP3_71_E22. The public release contains no campaign maps or bank data.

## What the KSP 3 generator found

- 88 supported, 190 partial, 11 unsupported and 7 unstable field paths. Partial includes 148 trigger bindings, 5 dialog fields, 25 control fields, 7 cutscene fields, 4 timers and 1 region. These are declaration counts. In-game totals depend on live instances.
- 196 of 196 source game-time waits have continuation points. Of these, 192 come from 62 map handlers, two are five-second embedded library startup waits and two belong to gf_DropKSP. That helper has no direct caller in this export. Five workers have seven additional movie boundaries. The native regenerated script contains 203 park sites, seven film markers and one centralized game-time sleep. This count excludes real-time waits used by UMS itself.
- A supported timer-array equality test captures the matching timer index as a mask. The generated button index resolves saved control field keys against current handles. An unresolved control drops the affected frame.
- This campaign has no eligible runtime registrations for the optional event proxy and no reachable nested helper with a Wait. Those paths were exercised on dedicated fixtures. The 36 AI options are exposed flags on active campaign computers.
- The six game-time attacks use periods of 180, 300, 220, 180, 300 and 180 seconds. Each uses one timer on the existing handler. Three observed campaign startup calls and one APM setting were wrapped inside generated actions. Internal AI planning and hidden timers remain unavailable.
- The generator found five recognized campaign playback calls. Full-screen playback and map-space scene handles have separate slots. Resume time is an estimate. A named bookmark can restart the portion between that marker and the save.

## Automated checks

Run python run-tests.py under src with Python 3.10+ and Node.js. The Python fixtures and 15 Node suites produced 43 passing checks. These execute selected Galaxy bodies and generated workers with substitutes for SC2 natives.

| Scenario | Evidence |
| --- | --- |
| Four to three | Real resolver and player loop exercised with a vacant slot, reordered accounts, preserved wallet, mutual allies, an enemy, CPU conflicts, replacement, strict mode and offline handles. Temporary grants are excluded from a subsequent save. |
| Eligible fallback | Newest copy has the wrong roster, second has a damaged payload, third is usable. Selection skips two copies. Bank rotation and failed writes are tested separately. The mock substitutes the payload validation predicate. |
| Nested waits | Two nested helpers, one argument evaluation, two isolated locals, 6 seconds left out of 10, original caller resumes. Recursive and early-return helpers rejected. An 81-level chain generated a worker. A 17-level worker restored 4 of 9 seconds remaining and returned the expected result without repeating its argument. Oversized expansions were rejected. |
| Stale invocations | Twenty reloads of two simultaneous waiters, branches, loop counters and remaining time. No duplicate test rewards. A separate guard test checks cancellation code for a real-clock GUI wait. |
| Dialog events | Rebind a click to a different handle and reject an absent binding. Twenty proxy rebuilds preserve one active timer and button subscription. Disabled endpoints do not fire. |
| Cinematics | Five restores of two concurrent movies and an overlay, remapped audiences, pause, visibility, filters, bookmark, stale end callbacks, skip and single execution of post-scene actions across two blocking boundaries. |
| AI | Save 36 public flags, change them, restore them on one simulated active campaign player. Twenty restores of a live wave verified one startup and one retarget, rate, town, flags, Safe mode and ambiguous wave rejection. |
| Attack clocks | Five partial restores per KSP interval, full-period handoff, paused boundary and a map overriding the next interval. |

## Bank pressure and private map checks

The old write error covered missing keys and value mismatches alike. The screenshot does not identify which condition occurred. The failing session has no corresponding saved trace. Format 7 now reports the key involved. The previous shared files stay on disk.

- The mod and the generator agree on UMSKSP30X710XE22A and UMSKSP30X710XE22B. Both packed maps and the Offline editor components contain 30 matching preload entries, preserving other campaign banks.
- A local read-only fixture used 806 unit rows from an earlier KSP bank. Repacking six object columns through the new serializer produced 202 pages and 72 dictionary entries. Every field round-tripped. The count excludes other checkpoint sections. This was an in-memory simulation, with no old-save import in the mod.
- Synthetic bank tests exercise an incomplete last page, a missing object, an absent key, an altered string and a failed fourth writer. The UI test exercises nine control types across 20 restores, remapped players and a changed list length.
- A private test ran the selected generated handlers from both campaign exports against simulated natives. It interrupted both helper waits in sequence and verified one pod, one deployed group and one final animation. Both UI callbacks completed once. A resumed campaign movie reached the next trigger. Real UI rendering, audio, bank writes and gameplay still need the client.

## Still required before 1.0

Check full client restart and both files on disk, repeated loading during combat, real dialog choices, cinematic skipping, interrupted waits, map-specific UI, three unrelated maps, 500–4000 live units, player replacement and four-client Battle.net synchronization. Test a damaged newest copy on a backup bank pair. Record real save and load durations in Restore Report. BankSave has no success return. Read-back checks cannot prove durable writes, atomic cross-client persistence or an increase in network capacity. The checksum excludes localized text values. Keep both backups and the original map.


Also prepare a four-person checkpoint, reopen with the original fourth seat vacant, confirm shared unit control and save again. Verify the inactive slot retains its units and resources in the game client. Rejoin using the original account and check the temporary control grant is gone. Map-specific defeat triggers can still remove a vacant army. Verify the reduced-roster case and fallback on multiple clients before relying on them.
