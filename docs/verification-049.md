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
