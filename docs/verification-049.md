# 0.49 offline test release

R1006 (Station, KSP, Party) and R1007 (the other nine maps) used identical generator and runtime code. Between b2f2ba8 and 525b0b6 only the verifier and its test changed. The single-revision comparison tool rejected this mixed manifest. Field identities were therefore compared independently using map, kind and path. The final verifier at 92381c8 inspected all twelve packed maps including the separate camera observer and storage declarations on cinematic maps.

All 9,226 R772 fields remain. Of the original 1,019 partial fields, 514 became supported and 505 remain partial. Seven additional fields comprise six supported fields and one partial. The final counts are 8,727 Supported and 506 Partial. Blocked and Unsupported stayed zero. The three external exclusions from R992 remain outside these totals. See [per-map results](status-049-ru.md).

138 automated test scripts exited successfully. The seven source maps with CameraSetBounds had 132 direct calls, matching packed observation counts. The camera API has no matching bounds getter in the catalog. Initial bounds without a prior observed setter are estimates. The packaged wizard built and reversed Station with 69 matching archive components. A separate installer smoke test matched the four payloads and uninstalled. These are offline checks. Full native map compilation, gameplay and Battle.net are unverified.

# Full coverage target for 0.49

The current target is zero Partial on the complete R772 set of 12 maps. The 10–15 hour estimate is a work target. Preserve all original field identities and require support for new fields too. Review lost UI bindings even when the number of supported fields increases.

Run `python tools/compare_scenario_reports.py after772.csv current.csv delta.json --require-full` against one compiler revision. Inspect the packed Galaxy for every map and run the restoration tests independently. Record game and multiplayer results separately. The static check alone cannot certify gameplay.

# Projected controls R772

Comparison from R765 to compiler and runtime commit 5489fd2. All 12 maps built from their original inputs and passed packed Galaxy inspection. All 9,226 field identities remain. Supported rose from 8,105 to 8,207. Partial fell from 1,121 to 1,019. Blocked and Unsupported stayed at zero.

The baseline cohort contains 152 single-kind partial controls without a proven window factory. Of these, 102 gained support (67.1%). The other 50 remain partial. Run tools/audit_typed_controls.py with the new manifest, output TSV and --baseline pointing to the original manifest. It checks the original map set, field identities, ownership and graph evidence.

| Map key | Partial before | Partial after | Original cohort | Closed |
|---|---:|---:|---:|---:|
| Boss | 239 | 175 | 92 | 64 |
| Escape | 26 | 26 | 0 | 0 |
| Fallen | 89 | 82 | 18 | 7 |
| Fortress | 1 | 1 | 0 | 0 |
| KSP | 55 | 55 | 3 | 0 |
| Mercs | 58 | 56 | 4 | 2 |
| Party | 258 | 258 | 0 | 0 |
| Roleplay | 88 | 88 | 0 | 0 |
| Station | 2 | 2 | 0 | 0 |
| Unitazo | 181 | 176 | 7 | 5 |
| World | 3 | 3 | 0 | 0 |
| Zealot | 121 | 97 | 28 | 24 |

The graph records the window declaration separately from the expression selecting its cell. Checkpoint preflight validates the parent record, stock control type, per-seat property records and displaced siblings. The packed audit checks owner allocation, destination and callback comparisons. The runtime compares the restored setter journal and the saved fade inputs. Localized text is checked for payload presence. Engine interpolation remains approximate.

Remaining cases include ten controls with relative placement as the only unproven effect, seven with desaturation color alone and seven created by a separate parent builder. The latter include three KSP controls. Other gaps include unclassified uses, unsupported property combinations and ambiguous event routes.

All 58 selected UI and compiler test scripts passed. Simulations covered repeated restoration, changed player slots, damaged records, absent and empty artwork, click routing and missing parents. This run did not include SC2 native compilation, gameplay or multiplayer verification.

# Stock control follow-up R765

All twelve maps were rebuilt together and passed packed Galaxy inspection. Comparing R755 to R765 by map, type and field retained all 9,226 identities. Supported rose from 8,084 to 8,105. Partial fell from 1,142 to 1,121. No blocked or unsupported fields were reported.

| Map key | Before | After | Lost fields |
|---|---:|---:|---:|
| Boss | 239 | 239 | 0 |
| Escape | 26 | 26 | 0 |
| Fallen | 99 | 89 | 0 |
| Fortress | 1 | 1 | 0 |
| KSP | 55 | 55 | 0 |
| Mercs | 58 | 58 | 0 |
| Party | 258 | 258 | 0 |
| Roleplay | 88 | 88 | 0 |
| Station | 2 | 2 | 0 |
| Unitazo | 181 | 181 | 0 |
| World | 3 | 3 | 0 |
| Zealot | 132 | 121 | 0 |

The new proofs cover 11 decorations and 10 checkboxes. The form factory restores 36 controls in source order, including anonymous labels. The parent stays partial because the external player profile remains live. The ordered form layout contributes to the binding signature. Earlier saves with incompatible signatures cannot load into this build.

The audit tool reports independent window, binding, placement, property, event and history evidence. Of the original 203 single-type controls, 182 remain partial. Of these, 152 lack a separate parent factory proof and 30 have one. Event evidence is unresolved for 169 and a click route is known for 13. These counts overlap. A mixed-type array is tracked separately.

The UI regression batch passed 57 test files with 236 PASS records. Simulation covers repeated allocation and retirement, changed IDs, mapped seats, missing records and dispatch. The tests use mock engine functions. Caption checks confirm journal presence only. Editor compilation, native rendering and multiplayer remain unverified.

# UMS 0.49 local QA batch R755

All 12 builds completed with three concurrent build slots. The packed-script verifier passed on each map in the final R757 run. Native editor compilation, real games and multiplayer remain untested. The optional AST cache was tested separately after the batch snapshot.

The baseline uses R725 with the more recent R739 Roleplay and R749 Party reports. Each manifest pins SHA-256 digests. The 9,226 field identities remained present. Both inventories have 8,084 Supported and 1,142 Partial fields. No Blocked, Unsupported or Unstable fields were reported. Static coverage cannot establish successful gameplay.

| Map key | Build seconds | Partial before | Partial after | Added UI evidence | Lost fields |
|---|---:|---:|---:|---:|---:|
| Boss | 428.0 | 239 | 239 | 40 | 0 |
| Party | 398.3 | 258 | 258 | 13 | 0 |
| Roleplay | 315.0 | 88 | 88 | 0 | 0 |
| Zealot | 252.1 | 132 | 132 | 22 | 0 |
| Unitazo | 200.3 | 181 | 181 | 6 | 0 |
| Mercs | 241.2 | 58 | 58 | 4 | 0 |
| KSP | 94.3 | 55 | 55 | 25 | 0 |
| Fallen | 87.2 | 99 | 99 | 8 | 0 |
| Escape | 206.2 | 26 | 26 | 0 | 0 |
| World | 44.9 | 3 | 3 | 0 | 0 |
| Fortress | 90.4 | 1 | 1 | 0 | 0 |
| Station | 24.4 | 2 | 2 | 22 | 0 |

## Interpretation

The comparison found 140 additional mechanism records covering 113 distinct map and field pairs. These include previous work since the reference builds. No verdict changed. KSP gained a per-index constructor for the difficulty control family. Its property and event coverage is incomplete.

The original verifier missed comparisons split between the trigger body and generated workers. The revised check follows the dispatched action or wait worker and checks the owner and stored event slot for continued comparisons. Boss passed 26 click routes. Negative tests cover swapped owners, slots, dispatch and targets.

Indexed controls now repair sibling order within the affected parent and row. Thirteen Star Party image fields have capture, preflight and readback checks. Nine use fixed creation arguments and four have fade calls. The journal checks texture presence separately from an empty texture. Simulated guards ran 100 iterations with two remapped seats and corrupted records. A separate button fixture exercised 100 conditional recreate cycles with duplicate restore. These tests do not establish full event coverage or exact visual timing.

## Remaining work

Of the 984 partial UI fields, 203 typed controls already have a factory, parent check and placement check. They still require complete evidence for setter effects, constructor defaults and event lifetime. The 183 existing-control and 73 existing-window cases require independent creation or proof of persistent lifetime. Registered instances need alias and generation checks across all relevant paths.

The 158 other fields include 34 regions, 26 sounds, 25 triggers, 14 timer windows, 14 actors and 11 revealers. Dynamic identity across games, playback cursor, subscription reconstruction, window recreation, actor messages and vision ownership remain separate proof obligations. This pass inventories these groups without certifying them.

Run tools/partial_audit.py with a CSV manifest and output stem to generate the TSV inventory and grouped JSON. Use tools/compare_scenario_reports.py with baseline and current manifests and an output JSON path. Keep proprietary input maps and raw reports local. Set UMS_AST_CACHE to a private directory outside the map tree to enable the optional scan cache.

## Twelve-map checkpoint at 95520ff

All twelve builds and packed Galaxy inspections completed. This comparison uses R772 as the fixed starting set. The inspections check generated code and field coverage. They do not measure gameplay after a reload or Battle.net synchronization.

| Map | Fields | Partial before | Partial after | Newly supported |
| --- | ---: | ---: | ---: | ---: |
| Boss | 1412 | 175 | 100 | 75 |
| Escape | 573 | 26 | 26 | 0 |
| Fallen | 746 | 82 | 51 | 31 |
| Fortress | 182 | 1 | 1 | 0 |
| KSP | 311 | 55 | 41 | 14 |
| Mercs | 887 | 56 | 44 | 12 |
| Party | 1382 | 258 | 121 | 137 |
| Roleplay | 1644 | 88 | 27 | 61 |
| Station | 145 | 2 | 2 | 0 |
| Unitazo | 677 | 176 | 66 | 110 |
| World | 303 | 3 | 3 | 0 |
| Zealot | 966 | 97 | 54 | 43 |

The comparison retained all 9,226 original fields and added two. Of the 9,228 resulting fields, 8,692 were classified Supported and 536 Partial. None were classified Blocked or Unsupported. The 483 transitions to Supported comprise 391 controls, 66 dialogs, 19 regions and seven timer windows.

The mechanism comparison still requests review for nine WindowRoot49 and six DirectClaim48 entries. Passing the packed checks alone cannot certify later scenario behavior. This checkpoint does not meet the zero-Partial release gate. Later focused builds must be reported separately until the next complete rebuild.

## R971 and focused follow-up

The complete R971 build at `c895e8b` passed the packed checks for all 12 maps.
Against R772, 493 fields progressed from Partial to Supported, six regressed,
and two new fields were supported. All original field keys remained present.
The 9,228 classified fields comprise 8,696 Supported and 532 Partial.
All 12 reports recorded zero Blocked and zero Unsupported. This excludes
three external fields still skipped on Escape and Unitazo. The comparison
also flagged 21 previous UI mechanism entries for review, comprising nine
window root records, six direct claims and six startup placements.

R974 at `c442042` verified Star Party separately. A projected stock panel
can live entirely in an include. Comparing identifiers across translation
units restored six placement proofs without accepting foreign references.
Checking union geometry against other sources restored four region proofs.
All 1,382 field classifications matched R966, with 119 Partial. These ten
recoveries cancel regressions in R971. They are not ten new capabilities
over R966.

The source of Probes vs Zealot 2 registers both enter and leave callbacks
with a literal region label `24` absent from the map's Regions component.
The generator retains both authored calls. Their registration remains
unproven. Do not remove the calls or substitute another region to pass
the coverage gate.

These results describe offline builds and packed script checks. They do
not establish that live event delivery, map progression or multiplayer
synchronization survived a rollback.

## R978 full build and R982 focused checks

At `7774bc6` all 12 offline builds and packed script checks passed. The
R772 comparison retained 9,226 original field keys, added five supported
fields and reported 503 transitions from Partial to Supported without a
reverse transition. The final count was 8,715 Supported and 516 Partial.
Blocked and Unsupported stayed at zero. Three external fields remain
skipped. The audit still flags ten changed window root counts and six
direct claim entries for review.

| Map | R978 Partial | R982 Partial |
|---|---:|---:|
| Boss | 98 | — |
| Escape | 26 | — |
| Fallen | 45 | 45 |
| Fortress | 1 | — |
| KSP | 40 | — |
| Mercs | 43 | 38 |
| Party | 119 | — |
| Roleplay | 20 | — |
| Station | 2 | — |
| Unitazo | 65 | 64 |
| World | 3 | — |
| Zealot | 54 | — |

The R982 snapshot at `55c00a0` passed 131 Python test scripts and packed
checks on the three maps with results above. All 2,313 fields on these
three maps remained present, with six additional controls supported.
The mixed count of 510 is provisional until the next unified comparison.
Rebinding a delayed click after layout was tested across 100 ID changes.
The tests also reject a missing target, corrupted record, hidden cursor
read and duplicate hover subscription. No in-game pass is implied.

## R983 full batch at 4c14615

All 12 builds and packed-script checks completed. The reports contain 8,721 Supported
and 511 Partial fields, with no Blocked or Unsupported entries. Against R772, 509
original Partial fields reached Supported. Six additional fields were identified,
including one unresolved image overlay in Fallen. No original field disappeared.
The comparison still flags 16 UI evidence changes for review and three skipped
external fields. The full coverage gate remains open.

| Map | Partial |
| --- | ---: |
| Party | 119 |
| Boss | 98 |
| Unitazo | 64 |
| Zealot | 54 |
| Fallen | 46 |
| KSP | 40 |
| Mercs | 38 |
| Escape | 26 |
| Roleplay | 20 |
| World | 3 |
| Station | 2 |
| Fortress | 1 |

A separate R984 build at f48b779 brought Roleplay to 19 Partial and added a
tracked background. R985 compiled the mod in the editor with 437 matching
function bodies. Neither result is included in the R983 totals. These checks
do not establish in-game rollback or multiplayer correctness.

### Review of the 16 R983 binding changes

Matched old and new report entries by map and field path. Ten WindowRoot49
entries have a larger child count in the owner column. The old counts in Boss
were 12, 4, 7 and 5, now 13, 7, 8 and 6 respectively. In Fallen they changed
from 1, 5, 1 and 3 to 3, 8, 3 and 15. In Unitazo both increased by two.

In Party, five board buttons and their options dialog moved from DirectClaim48
to ScalarWidgetFactory. Each has WidgetPreflight and a registered control or
window record. Each button also has RegisteredClick49. These observations
explain the report differences. They do not prove click behavior in SC2.
The comparison tool still reports all 16 differences for independent review.

## R992 full rebuild at 5426703

All 12 builds and packed Galaxy checks passed. Of 1,019 original partial fields,
510 moved to Supported, 509 remain partial. Seven new fields include one partial
image under the Fallen XP window. Total 8,723 Supported and 510 Partial across
9,233 fields. No original field disappeared. Blocked and Unsupported stayed zero.

| Map key | Partial |
|---|---:|
| Party |119|
| Boss |98|
| Unitazo |64|
| Zealot |54|
| Fallen |46|
| KSP |40|
| Mercs |38|
| Escape |26|
| Roleplay |19|
| World |3|
| Station |2|
| Fortress |1|

All 16 UI comparison warnings were reviewed. Ten WindowRoot49 keys changed
because child counts increased on Boss, Fallen and Unitazo. Six Party DirectClaim48
entries moved to scalar widget factories with preflight and registration.
External lifetime checks still skip two Escape UI fields and one Unitazo library
record. The full coverage gate remains open. This comparison excludes subsequent
artwork history changes and does not establish in-game behavior.

## R1001 full rebuild at d23b047

All twelve maps built and passed packed Galaxy inspection. The same 9,233
fields now contain 8,725 Supported and 508 Partial. No Blocked, Unsupported
or missing fields. The 16 UI deltas and three external exclusions from R992
remain. Mercs moved from 38 to 36 Partial with both artwork windows retaining
their publication order. The other eleven totals match R992. All 135 selected
test scripts returned zero, including repeated interleaved artwork restoration.

## R1003 focused build at 04ba275

Ice Baneling Escape 2 moved from 26 to 24 Partial with all 573 fields present.
The current level and the triangle strip record now share a proof covering
60 possible placed region IDs. The compiler checks the complete set of writes,
helper argument types, external references and record escapes. A dynamic
rectangle mixed with placed regions still requires its own geometry codec.
This focused build cannot establish a new twelve-map total. Neither run
includes a live SC2 playthrough.
