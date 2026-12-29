# Expanded compiler and editor readback

## Scope

R2766 rebuilt the twelve local maps from the R2553 inputs using three workers in 789.86 seconds. The source snapshot contains the handler compiler from `486e1c7`, before its final test-only edit. We recomputed the archive and report hashes on disk for both R2721 and R2766. All 24 pairs matched. The unchanged outputs retain 262 partial fields. No field was dropped, upgraded or downgraded by this migration.

The follow-up R2777 comparison used the two implementations of the editor pass on the same eleven original TriggerData documents and their original scripts. All output script, XML and worker digests matched, including owner numbers, argument defaults and slot counts. Seven extra handlers with 14 sites were emitted across Boss, Roleplaying and KSP 3. The other eight inputs emitted none in this isolated pass. Star Party has no original TriggerData document.

## Reproducing the checks

Use a configured Windows development checkout with the native extension built, the archive adapter available and the compiler dependencies on the Python path. Keep the private inputs outside the checkout. Run from the repository root with the same unique file stems for both batches. Set `$maps` to an array of absolute paths to the original maps, `$baseline` to the earlier manifest CSV, `$out` to a new output directory and `$cache` to the AST cache directory.

```powershell
$env:UMS_REQUIRE_RUST = "1"
python -B tools/batch_recovery.py @maps --out $out --cache $cache --baseline $baseline --jobs 3
if ($LASTEXITCODE) { throw "Batch failed" }
python -B tools/recheck_archives.py "$out/manifest.csv" --baseline $baseline --out "$out/recheck.json" --jobs 3
if ($LASTEXITCODE) { throw "Archive check failed" }
```

For the first run omit both `--baseline $baseline` arguments. The baseline check compares fields. For strict byte identity also compare the recalculated SHA-256 digests of the files referenced by each manifest's `archive` and `report` columns.

## Packed components

The independent checker reopens each packed copy. [Editor readback](../rust/map/src/gui/readback.rs) resolves trigger ownership and standalone action order in the Triggers root, compares the full call with its Galaxy counterpart and checks each generated worker implementation in the runtime Custom Script. It ignores formatting and comments. The checks include deliberate changes to argument captures, owner references and worker bodies.

The editor calls column counts direct calls from root triggers and standalone actions. Other paths include custom callbacks, library starts and recursion. Those workers participate in the implementation comparison even when the map has no direct GUI calls. The sites column counts static waits verified by the existing archive checker.

| Map | Supported | Partial | Editor calls | Worker bodies | Wait sites |
| --- | ---: | ---: | ---: | ---: | ---: |
| Boss | 1366 | 57 | 350 | 384 | 1322 |
| Escape | 554 | 21 | 137 | 161 | 404 |
| Fallen | 732 | 18 | 26 | 26 | 43 |
| Fortress | 182 | 0 | 27 | 27 | 854 |
| KSP | 291 | 20 | 70 | 72 | 299 |
| Mercs | 863 | 26 | 176 | 219 | 698 |
| Party | 1322 | 65 | 0 | 304 | 906 |
| Roleplay | 1640 | 5 | 417 | 422 | 4126 |
| Station | 145 | 0 | 37 | 37 | 108 |
| Unitazo | 649 | 28 | 75 | 75 | 396 |
| World | 303 | 0 | 73 | 73 | 129 |
| Zealot | 944 | 22 | 35 | 36 | 103 |
| **Total** | **8,991** | **262** | **1,423** | **1,836** | **9,388** |

R2783 used the later verifier on the R2766 archives. It completed in 42.31 seconds. The source of the editor comparison approach is [Trigger Recovery](https://github.com/VoVanRusLvSC2/SC2-Galaxy-Trigger-Recovery#how-recovery-works). UMS compares the generated calls and worker tokens directly. This check covers a smaller scope than regenerating the entire map from its GUI.

## Second build and independent verification

R2787 repeated the full three-worker build using the code in `fc447b6`. Elapsed time was 923.35 seconds while other compiler checks ran on the same machine. Recomputing all 48 digests for R2766 and R2787 matched each manifest and every corresponding archive and report. The table above applies to both builds.

R2793 used the verifier from R2791 (`588a370`) on the R2787 archives and compared their reports against R2766. All 12 passed in 43.62 seconds with no lost fields. This was an archive check. R2792 separately ran the old and new window emitters in 17 isolated host test files and matched all 61 resulting Galaxy modules byte for byte.

## UI publication audit

R2796 forced the final dispatcher to reject a valid screen plan. Before the fix a rejected plan left a click callback registered in the host. With the new publication order the original set of callbacks is unchanged on failure and the same callback appears on success. A [regression test](../src/tests/test-screen-slot50.py) covers that boundary.

R2798–R2800 separately replayed the UI selection pass on all 1,836 worker bodies extracted from the R2787 archives. Every owner was offered a candidate for each UI type to detect both missing and unexpected owners. We compared the category and owner number, without using candidate arguments as evidence of actual runtime state. R2798 missed two review hints because instrumentation changed the image constructor name. The [Recovery query](../src/ums_scenario/frontend/recovery/overlay.js) now handles both spellings and checks the direct parent call. R2800 reproduced all four report entries across the twelve maps.

| Map | Owner | Evidence |
| --- | ---: | --- |
| KSP | 143 | ScreenSlot50 |
| Mercs | 137 | OverlayReview48 |
| Party | 160 | OverlayReview48 |
| Party | 163 | Overlay48 |

The two review entries identify an implicit parent after a wait in source order. They do not prove that the path is reachable. Both remain visible for investigation.

## Presentation and image array migration

R2809 rebuilt all 12 inputs in 825.90 seconds with three workers. We recalculated the hashes of both batches' maps and reports. All 12 archives and all 12 reports matched R2787 byte for byte. The per-map counts above still apply. The archive checks found 1,836 worker bodies, 1,423 direct editor dispatches and 9,388 static wait sites. Report totals were 8,991 Supported and 262 Partial.

R2818 moved image array analysis and verification into Rust. Roleplaying, the only map in the batch using that path, was rebuilt again (288.58 seconds). Both the archive and report matched R2809. [Image cell tests](../src/tests/test-image-cells50.py) exercise 100 parent retirements and 100 cell rollbacks with adjacent slots. R2819 split two identifiers in generated Galaxy, one in the saved slot guard and one at handoff. R2809 incorrectly accepted both. R2818 rejected both. R2820 then ran the R2818 verifier on the 12 R2809 archives against R2787 in 45.90 seconds.

## Selected controls and pages

R2826 rebuilt Zombie Fallen in 81.08 seconds. Its two page aliases and three selected controls cover all five selection readbacks in the R2809 corpus. Both the new archive and the report matched R2809 byte for byte. R2827 separately verified the twelve R2809 archives against R2787 in 58.07 seconds. This later pass reused the existing archives.

The generated owner check reads the [containing dialog](https://mapster.talv.space/galaxy/reference/dialog-control-get-dialog) and [control type](https://mapster.talv.space/galaxy/reference/dialog-control-get-type). Static verification now checks the implementation of this helper as well as the call site. R2825 changed its parent comparison, split an identifier in the preflight call and substituted a dialog for a control in the evidence. R2822 accepted all three changes. R2826 rejected each one. The references describe the native signatures. In-game behavior still needs a game run.

R2828 removed the second plan from a pair of aliases. R2818 promoted the first field before failing. R2826 left the status rows, validation helpers and preparation guards untouched. Regression cases are in [selection readback](../src/tests/test-selection-readback50.py) and [grid selection](../src/tests/test-grid-selection50.py).

## Window slots and retained dialogs

R2832 replayed the 47 WindowSlots50 inventory entries in R2809 through the R2826 and R2831 emitters. All per-map byte digests of the preflight code and all report rows matched. Boss supplied 23 entries, Fallen 9, Zealot 6, Mercs 5, Unitazo 3 and KSP 1. R2834 used the new checker on all twelve R2809 archives against R2787 in 57.60 seconds. KSP also exercised a retained startup dialog. These are isolated pass comparisons and checks on existing archives.

R2830 split the name of the bank write or preflight function into two tokens. R2826 accepted both corruptions. R2831 rejected them. The [array test](../rust/galaxy/src/transfer/registry/packed/owners/slots.rs) also checks swapped indices, a shortened loop, a duplicated bank coordinate, repeated checks and repeated inventory rows. The [startup window test](../src/tests/test-fixed-window49.py) covers the generated script.

## Startup windows and control ownership

R2846 rebuilt the 12 R2553 inputs with the startup compiler and verifier in `5546e0e`. Three workers took 881.08 seconds. All 48 archive and report hashes were recalculated across R2809 and R2846. Each of the 12 map pairs and 12 report pairs matched byte for byte. The readback covered 1,836 worker bodies, 1,423 editor dispatches and 9,388 static wait sites. The totals remained 8,991 Supported, 262 Partial, 0 Blocked and 0 Unsupported. Seven LibraryWait and three ExternalSkipped entries are counted separately.

The compiler treats [the last dialog created](https://mapster.talv.space/galaxy/reference/dialog-last-created) as a candidate. The runtime can query [the actual parent of a control](https://mapster.talv.space/galaxy/reference/dialog-control-get-dialog). For an uncertain cursor, the compiler additionally requires an independent typed allocation after the parent replay and a stable parent. A same-named helper plus the real hide wrapper inside a comment fooled the old classifier in R2846. R2848 checks the actual function span and rejects this case. See the [cursor regression](../src/tests/test-cursor-guard49.py).

R2850 rebuilt Zombie Fallen, Unitazophobia and Probes vs Zealot 2 after the child, panel and label migration. All three archives and their reports matched R2846. Together these maps exercise one private window, 41 guarded cursors, one retained label sequence, 98 split children and three projected children. Boss and Star Party were checked separately with the R2846 and R2851 geometry passes on the original map scripts. Hashes of the hook sets, plans and synthetic status rows matched. All 15 position and six size claims matched the full R2846 reports. This geometry comparison is narrower than a rebuild.

R2854 ran the R2851 archive verifier on all 12 R2846 maps in 66.98 seconds. Comparison with R2809 found zero missing or added fields and zero removed UI records. The verifier did not run the game.

R2862 rebuilt KSP and Zealot in 252.48 seconds of wall time. Both archives and reports match R2846 byte for byte. R2865 then independently checked the twelve existing R2846 archives using the Rust startup and imported callback verifier. Comparison with R2809 found no missing or added fields and no lost UI bindings. This was an offline check.

## Provider graph and retained controls

R2867, R2869 and R2871 rebuilt Unitazophobia after moving the dependency graph, checking SDK argument counts and moving the linked widget projection. Each archive and report matched R2846. The map contains the only startup import proof in these twelve reports.

R2873–R2875 exercised nested providers directly in Rust and through the transitional host. A synthetic index with two declarations of a helper but just one visible body previously authorized its caller. The graph now propagates that conflict to callers without changing independent sites. The suite also rejects wrong native argument counts, an invalid trigger callback signature and an extra event registration.

To reproduce the isolated map check, read the input script and its two installed Galaxy providers and run the same retention pass as the Expanded build. The raw script contains a dialog destruction and cannot justify the same lifetime. After retention the two providers supplied 49 distinct functions. The linked imports, 41 control rows, 82 dependencies and four trigger bindings matched R2846.

The final R2875 build of Unitazophobia took 200.70 seconds. Both the MPQ and the report matched the R2846 hashes.

R2876 rechecked all twelve packed R2846 archives in 54.60 seconds. There were no field additions, losses or missing UI bindings relative to R2809. The 8,991 Supported and 262 Partial counts are unchanged.

## Actor journals and widget evidence

R2882 rebuilt all twelve original maps in three processes in 923.37 seconds. R2889 independently rechecked all twelve packed archives with the new shared-window verifier in 57.15 seconds. The reports retained 8,991 Supported and 262 Partial fields, with zero missing fields, added fields, removed UI fields, Blocked or Unsupported entries. These are counts of report entries. They do not measure in-game correctness.

Hashing both the reports and the archives from both batches gave identical results for eleven maps. KSP 3 changed. Its only changed report row was the script snapshot. Comparing MPQ entries isolated the changes to MapScript.galaxy and Triggers. The script installed a second actor journal on three placements already managed by a generated replay routine. The general observer now defers to the existing owner only when the complete family has matching replay and release evidence.

R2891 rebuilt KSP 3 after the ownership fix. Both its report and its archive matched R2846 byte for byte. R2892 rechecked the twelve R2846 archives against R2882 in 75.43 seconds with the R2891 verifier. Eleven R2882 outputs plus the corrected KSP 3 now match this single baseline exactly. Only KSP 3 was rebuilt after the last fix.

For each of the twelve original map scripts, R2888 ran both diagnostic implementations over the same file-local Recovery facts. The comparison covered all 1,401 entries in those projections, including getters without proven constructors. Separately, each of the 178 partial UI fields in the packed reports matched one ObjectEvidence50 record by role and field path, counting repeated rows. Of these, 146 came from map code and 32 carried include provenance.

| Diagnostic stage | Controls | Dialogs |
| --- | ---: | ---: |
| Untyped allocation site | 33 | 0 |
| Known control type | 30 | 0 |
| Missing publication | 18 | 0 |
| Unresolved parent | 11 | 0 |
| Escapes | 5 | 30 |
| Mixed types | 1 | 0 |
| Unknown write | 1 | 0 |
| Single window | 0 | 19 |
| Multiple or missing constructors | 0 | 12 |
| Child sites | 0 | 11 |
| No summary | 0 | 7 |
| Total | 99 | 79 |

The 33 untyped fields contain 69 individual unresolved sites. Four sites have a flow candidate and one has a linked-control candidate. The other 64 have no candidate in the five diagnostic routes. The 30 typed fields include eight with event callbacks. Among the 30 escaping dialogs, 18 list a retained hide operation. Before any change in status, verify the exact handler, ownership of the retained handle, any additional escape and per-seat readback. A matching operation name alone is insufficient.

## Remaining limits

The following breakdown uses the byte-identical R2809 and R2846 reports. The entries count fields with limited restoration evidence, so a field with several limitations still appears once. Zero entries do not establish full game coverage.

| Map | Controls | Dialogs | Other | Partial |
| --- | ---: | ---: | ---: | ---: |
| Party | 25 | 9 | 31 | 65 |
| Boss | 30 | 18 | 9 | 57 |
| Unitazo | 9 | 7 | 12 | 28 |
| Mercs | 10 | 13 | 3 | 26 |
| Zealot | 5 | 15 | 2 | 22 |
| Escape | 3 | 2 | 16 | 21 |
| KSP | 8 | 4 | 8 | 20 |
| Fallen | 7 | 10 | 1 | 18 |
| Roleplay | 2 | 1 | 2 | 5 |
| Fortress | 0 | 0 | 0 | 0 |
| Station | 0 | 0 | 0 | 0 |
| World | 0 | 0 | 0 | 0 |
| Total | 99 | 79 | 84 | 262 |

Two groups account for 104 of the 178 interface entries. The first 75 require an existing handle (39 windows and 36 controls). Recreating the parent, children and listeners in dependency order is the first behavior to test if a handle disappears. The next 29 involve registered instances (7 windows and 22 controls). Here the first check is whether each restored slot can be matched to the correct instance after recreation and a seat change. These counts group report descriptions. They do not prove that one fix clears every row.

The largest groups are 99 controls and 79 dialogs. The rest are sounds (22), triggers (17), actors (14), banks (8), cutscenes (7), doodads (6), revealers (4), regions (2), pings (2), one string and one timer. Reports still list seven LibraryWait and three ExternalSkipped entries. No Blocked, Unsupported or Unstable rows were found.

These runs cover offline transformation and verification. They do not measure Galaxy compilation in the game engine, in-game rollback, multiplayer continuation or Windows installation. The compiler host still requires Python for Expanded builds.
