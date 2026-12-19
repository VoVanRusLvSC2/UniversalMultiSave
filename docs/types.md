# Variable coverage and migration in 0.24

The table covers the 43 DataTableGet types in the inspected SC2 natives. Counts in the adapter report describe field paths. One array path can contain many elements. They are not measurements of successful in-game restoration.

| Types | Behavior |
| --- | --- |
| Bool, Byte, Fixed, Int, String, Text | Store typed values. Localized text uses native bank text and is excluded from the string checksum. |
| Color, Point | RGBA and XY with height and facing. |
| AbilCmd, SoundLink | Ability and command index, or sound ID and asset index. This does not play audio. |
| CameraInfo, UnitFilter | Camera target and 15 fields. Filter states 0–61. |
| Unit, UnitGroup, PlayerGroup | Rebind available unit indices and remap player slots. A missing unit cannot be reconstructed from a handle alone. |
| UnitRef, Order | Current target instead of a variable link. Commands with no target, point, unit or item. Unsupported flags and target modes are not replayed. |
| Marker, Region, Ping | Existing marker caster and flags, region offset and live ping properties. Marker link, region geometry and ping lifetime remain map-owned. |
| Timer, Trigger, Objective | Live timer pause, trigger enablement and existing objectives. Use RegisterTimerEx for a known period and clock. The adapter restores objective state. |
| Dialog, Control, Doodad | Live UI properties. Doodad state requires matching registered decor. |
| Actor, ActorScope, Revealer | Leave the live reference unchanged. No general reversible actor or visibility snapshot. |
| AIFilter, Wave, WaveInfo, WaveTarget | Private AI state stays with the mission. |
| Bank, GenericHandle | Never serialize a bank or opaque handle as a reusable ID. |
| Cinematic, Conversation, Planet, Portrait, Reply, Sound, Transmission, TransmissionSource | No generic playback or conversation stack. The optional cinematic adapter handles specific calls separately. |

TimerWindow is a typed integer in map scripts. The adapter restores per-player visibility for known live windows. In Expanded mode a recognized window builder can reconstruct a destroyed window. Unsupported lifetimes for pings, objectives and other handles appear in the TSV. Aliases, expiration and indirect destruction can defeat static analysis. Keep the clean map and review the TSV. See [the coverage matrix](restore-023.md) for tracked timer, interface and visual changes.

## Expanded in 0.24

For generated wait frames, a recognized click is stored as the bound control field key, including array coordinates. The adapter resolves the live control on the current map. Missing keys cancel that frame. A supported timer-array equality test uses a saved match mask with up to 30 entries. Neither method serializes the underlying handle. Direct calls use distinct typed locals. A helper can return a value through a final return and simple preceding conditional returns. The generator bounds emitted code per trigger and rejects recursion. A cutscene field stores a tracked slot, which resolves to the new player once opened. Unknown handles are never serialized as persistent IDs. AttackClock records a game-time wave timer. Campaign AI recovery checks complete groups and goals, without serializing native wave handles. See [coverage and limitations](../README.md#how-expanded-resumes-a-trigger).

## Migration from 0.18

| Removed API | Replacement |
| --- | --- |
| UMS_RegisterAIWave | Use a mission-owned trigger and UMS_OnAIRestoreRequested |
| UMS_SetAIWaveGroup | UMS_SaveGroup and UMS_LoadGroup |
| UMS_SetAIWaveTarget | UMS_SaveUnit and UMS_LoadUnit |
| UMS_AddAIWaypoint | UMS_SavePoint and UMS_LoadPoint with indexed keys |
| UMS_SetAIWaveDelay | UMS_AddWait inside a managed sequence |
| UMS_StartAIWave | Run the mission trigger and issue native orders once |
| autostate.py | Use scenario_bind.py on the original clean components folder |

Rebuild from the original map. Remove obsolete actions before updating the dependency. Existing 0.18 snapshots remain on disk. Do not mix the 0.18 adapter with the 0.24 mod.

Restore Report lists observed results separately from static coverage. The most recent phase durations are available in the global Data Table under UMS.Phase. followed by the English phase label. They use SC2 real-time timer ticks, not CPU measurements. Repeated labels retain the latest interval.
