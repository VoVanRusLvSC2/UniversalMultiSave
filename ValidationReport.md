# Universal Multi Save 0.23 beta

## Package verification

SC2EditorMCP packed and reopened the mod (20 entries), demo (33) and two private KSP 3 7.1 archives (153 each). All 359 entry digests matched their component files. All three BankList.xml files preload both UMS bank names exactly once per slot 1 through 15. The source campaign and earlier releases were preserved.

| Check | Result |
| --- | --- |
| Native editor 5.0.17, mod | Saved and reopened. Native XML to Galaxy compilation passed. The comparison covered 380 GUI function bodies with zero differences. The GUI has 258 variables, 212 exported definitions and 11 demo triggers. |
| Native editor, demo | Passed native map compilation with installed 0.23 components. |
| Layout | Verified 30 hook paths, core template references, textures and the packaged Russian editor notes. |
| KSP 3 Offline | Packed map opened and compiled successfully. The regenerated script includes VoidCampaignMissionLib and its initializer, one load_UMS, 68 wait workers and 203 park sites. The missing-label and difficulty vote simulations also passed on the native regenerated script. |
| Talv Galaxy, Offline | 0 errors, 0 warnings, 546 hints. |
| KSP 3 Battle.net | Packed and reopened. MapScript.galaxy, BankList.xml and the adapter report match Offline byte for byte. The map retains its KSP_MOD_VoVan dependency. Online dependency resolution and clients were unavailable. |

The Offline test omits the Battle.net dependency. Gameplay can differ. The two private maps use the same test ID KSP3_71_E23. Public artifacts exclude the campaign, local keys, bank files and game content.

## What the KSP 3 generator found

- Coverage includes 88 supported field paths, 193 partial, 8 unsupported and 7 unstable. The eight skipped paths include five revealers, one ping and two objectives with unsafe lifetimes. One path can represent many array elements.
- The generator provided continuation points for 196 of 196 source game-time waits. The 62 map handlers account for 192 waits, two embedded startup actions account for two more, and an uncalled helper accounts for two. Five handlers have seven additional movie boundaries. The exported script has 203 park sites in 68 workers. Re-running the release script on clean Offline components produced byte-identical MapScript.galaxy, Triggers, BankList.xml and TSV files. This measures source coverage, including dormant code.
- Expanded observed 98 control fades, five timer starts, three timer window destruction sites, 23 regional visibility calls, 15 lighting changes, three actor templates and five campaign playback calls. Four recognized dialog builders and three timer-window builders were emitted. The bookmark guard covers 49 registrations on the map handler.
- Six registered attack intervals use 180, 300, 220, 180, 300 and 180 game seconds. Hidden AI decisions, private execution stacks, camera paths and audio offsets remain unavailable.
- The difficulty chooser has a progress indicator at index 4 without a matching label. The old loop passed handle zero into the fade native and could abort before enabling the click handler. The new adapter skips an absent fade target. A private simulation ran the actual generated handler UMSW_Run19 from both maps, from entry and from the saved continuation. Each run enabled selection exactly once. A second single-voter simulation ran the real generated click handler from entry and from each of its four waits. Across both maps and all four difficulties, all 40 cases recorded the selected vote, rejected a repeat click and dispatched the next trigger once. Separate checks exercised delayed UI callbacks, a helper at both waits and the final movie continuation. These simulations do not cover the full live hero-selection flow.

An initial offline attempt timed out while opening campaign data. A later editor compile found a missing mission include that standalone script checks missed. Expanded had moved the last GUI reference into a script block. The corrected generator preserves straight-line GUI actions and appends the observed values when no control flow or action replacement is needed. A regression checks that the original campaign function still appears in the GUI tree.

## Automated checks

Run `python run-tests.py` from src with Python 3.10+ and Node.js. The Python fixtures and 16 Node suites produced 53 passing checks. These execute selected Galaxy bodies and generated workers with substitutes for SC2 natives.

| Scenario | Evidence |
| --- | --- |
| Combat | Multiple catalog rows and per-owner caches. Cooldowns, spent charges, remaining regeneration and zero values round-trip 20 times. A reused object drops its late buff and regains its missing stack. |
| Production and orders | Two changed slots rebuilt once, progress and pause restored, then preserved across 19 reloads. Ten valid orders issued in sequence per run. Missing item references and rejected commands skipped. |
| Presentation | Last-write ordering for overlapping region changes. A per-viewer list and fade survived new control IDs and a player swap across 20 restores. Missing fade targets never called the native. |
| Timer | A periodic timer with 17 seconds remaining out of 60 survives another checkpoint before expiry. One registered handler, one partial interval and one rearm each time across 20 restores. |
| Four to three | Real resolver and player loop exercised with a vacant slot, reordered accounts, preserved wallet, mutual allies, an enemy, CPU conflicts, replacement, strict mode and offline handles. Temporary grants are excluded from a subsequent save. |
| Eligible fallback | Newest copy has the wrong roster, second has a damaged payload, third is usable. Selection skips two copies. Bank rotation and failed writes are tested separately. The mock substitutes the payload validation predicate. |
| Nested waits | Two nested helpers, one argument evaluation, two isolated locals, 6 seconds left out of 10, original caller resumes. Recursive and early-return helpers rejected. An 81-level chain generated a worker. A 17-level worker restored 4 of 9 seconds remaining and returned the expected result without repeating its argument. Oversized expansions were rejected. |
| Stale invocations | Twenty reloads of two simultaneous waiters, branches, loop counters and remaining time. No duplicate test rewards. A separate guard test checks cancellation code for a real-clock GUI wait. |
| Dialog events | Rebind a click to a different handle and reject an absent binding. Twenty proxy rebuilds preserve one active timer and button subscription. Disabled endpoints do not fire. |
| Cinematics | Five restores of two concurrent movies and an overlay, remapped audiences, pause, visibility, filters, bookmark, stale end callbacks, skip and single execution of post-scene actions across two blocking boundaries. |
| AI | Save 36 public flags, change them, restore them on one simulated active campaign player. Twenty restores of a live wave verified one startup and one retarget, rate, town, flags, Safe mode and ambiguous wave rejection. |
| Attack clocks | Five partial restores per KSP interval, full-period handoff, paused boundary and a map overriding the next interval. |

## Storage and performance

The new V8 sections ignore old saves. A checkpoint still needs space in one bank and recovery needs temporary space. A failed stage write can leave a previous generation available. The editor cannot establish disk persistence. The per-group counters in Verify are string lengths from the latest capture. They exclude XML, keys, native localized text and other overhead.

Node microbenchmark with the same dictionary fixture on 0.22 (508ea5a) and 0.23. Each process warmed up on 500 records. Each measured sample wrote a synthetic dataset once and decoded all its rows 20 times. The numbers are medians of five alternating runs in milliseconds. Other editor tasks were running during the measurement.

| Records | 0.22 | 0.23 |
| ---: | ---: | ---: |
| 500 | 153.27 | 155.48 |
| 1,000 | 298.75 | 303.40 |
| 2,000 | 552.67 | 549.70 |
| 4,000 | 1,090.34 | 1,080.78 |

The differences are within observed run-to-run variation. This test cannot predict total restore time, bank capacity or real client performance. Measure those separately through Restore Report and a client restart.

## Still required before 1.0

Check full client restart and both files on disk, 20 consecutive client loads during combat, live charge and production state, destroyed choice controls, real dialog choices, cinematic skipping, interrupted waits, map-specific UI, three unrelated maps, 500–4000 live units, player replacement and four-client Battle.net synchronization. Test a damaged newest copy on a backup bank pair. Record real save and load durations in Restore Report. BankSave has no success return. Read-back checks cannot prove durable writes, atomic cross-client persistence or an increase in network capacity. The checksum excludes localized text values. Keep both backups and the original map.

Also prepare a four-person checkpoint, reopen with the original fourth seat vacant, confirm shared unit control and save again. Verify the inactive slot retains its units and resources in the game client. Rejoin using the original account and check the temporary control grant is gone. Map-specific defeat triggers can still remove a vacant army. Verify the reduced-roster case and fallback on multiple clients before relying on them.
