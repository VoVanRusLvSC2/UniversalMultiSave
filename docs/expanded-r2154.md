# Expanded map builds at 3d9615f

R2154 prepared independent copies of 12 maps using the source compiler with the Rust extension and three workers. The batch completed in 895.08 seconds, including archive verification. The frozen tree matched 1,145 versioned inputs. The comparison uses R2117 at 1a4bbd1 as the reference. The authoring maps and private checkpoints are excluded from this repository.

| Map | Supported | Partial | Archive and report vs R2117 | Release rows | Build (s) | Check (s) |
| --- | ---: | ---: | --- | ---: | ---: | ---: |
| Star Party | 1322 | 65 | Identical | 0 | 437.06 | 29.97 |
| Ultimate Boss Battles | 1366 | 57 | Three orders | 0 | 372.15 | 18.16 |
| Roleplaying | 1640 | 5 | Identical | 0 | 252.79 | 38.24 |
| Mercs Episode 3 | 863 | 26 | Identical | 2 | 283.52 | 13.74 |
| Zombie Fallen | 732 | 18 | Identical | 2 | 84.24 | 3.80 |
| Unitazophobia | 649 | 28 | Identical | 1 | 277.47 | 14.80 |
| KSP 3 | 291 | 20 | Identical | 3 | 120.24 | 5.71 |
| Ice Baneling Escape 2 | 554 | 21 | Identical | 0 | 224.94 | 9.23 |
| Zombie World | 303 | 0 | Identical | 0 | 49.60 | 4.87 |
| Mining Station | 145 | 0 | Identical | 0 | 35.16 | 5.77 |
| StarCraft Fortress | 182 | 0 | Identical | 0 | 63.34 | 4.91 |
| Probes vs Zealot 2 | 944 | 22 | Identical | 7 | 278.78 | 9.82 |

All 8,991 supported fields and 262 partial fields retained their classifications. No report contained Blocked, Unsupported or Unstable rows. Three ExternalSkipped and seven LibraryWait rows remain. The gameplay significance of these entries needs separate validation.

## Why Boss differs

The old expression pattern required the unit name immediately after the opening parenthesis. The generated worker emitted a space. The Rust call parser recognizes the same standalone order regardless of that space. Lines 37439, 37453 and 54628 in the game script now use the existing UMSX_IssueSimple wrapper for AssaultMode, FighterMode and stop. All three pass the original unit, ability, index and queue mode. The wrapper checks null units and training prerequisites before submitting an order.

Applying just these three substitutions to the reference game script and trigger XML reproduces the new files. The only report difference is the game script snapshot. The editor snapshot is unchanged. This establishes the source of the difference. It does not measure order execution in StarCraft II.

## Subsequent checks

R2165 ran the newer retirement pass on each packaged MapScript. All 12 remained unchanged. Five maps exercised 15 qualifying board or timer-window rows. The other seven exercised the no-op path. The full compilation predates the shared callback, timer-window and local dialog changes. Those have separate regression results in [the migration log](pre-1.0-coverage.md).

No new installer, native editor compilation, offline gameplay or multiplayer session is part of this run.
