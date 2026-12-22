# Universal Multi Save 0.44 development build

The stable release remains 0.43 until the full verification matrix passes.
Use a fresh editable source. UMS12 banks are independent of UMS11. Keep
the old map and its banks together for use with 0.43. A new match on the
same compatible map can load earlier checkpoints from that map's UMS12 banks.

For source analysis run
`python scenario_bind.py MyMap.SC2Map --analyze --audit-all`.
Inspect `stateDependencies` for direct effects, possible indirect callees,
transitive consequences and source locations. A null evidence flag means
there is no proof for that property. Estimated visual replay and unsupported
external calls require in-game checking.

Source builds require `python -m pip install quickjs-ng==0.18.0.2` for the bundled Recovery AST. Windows packages include this runtime.

Rebuild from the editable project for 0.44. Each player preloads A and B
and 31 optional parts per side. Keep all files with the same prefix
together. The primary file stores the manifest and commit marker.
A large snapshot can use up to 32 files per side. Physical storage
and multiplayer preload limits still apply. Avoid opening a multipart
save with an older runtime.

## 01. Standalone checkpoints
One GUI action opens the prepared banks for the active human players.
The map's original triggers keep running. UMS never rewrites their source.
Players never need Python or MCP. Multiplayer needs literal bank preloads.

## 02. Installation
Add Mods/UniversalMultiSave.SC2Mod to the dependencies of your map.
Use either the mod or a library import with its UI assets, never both.
KSP test maps embed the library and UI. Offline omits KSP_MOD_VoVan.
The BNet variant requires the original campaign dependency.

## 03. Start here
At Map Initialization run load_UMS("MyMap", "My Map", 1) once.
Pick a stable unique map ID. Increase version for incompatible changes.
For multiplayer, prepare the map once with scenario_bind.py --banks-only.
Expanded reads human slots in MapInfo and installs their two bank preloads.
Для сетевой игры подготовьте копию карты с флагом --banks-only или --expanded.
Не меняйте ID после подготовки. При смене ID соберите копию заново.
Мастер UMS Setup создаёт копию карты с библиотекой и одним load_UMS.
Если используете мастер, второй вызов добавлять не нужно.
В F10 оставьте готовое имя или введите своё и нажмите Save game.
Clear bank удаляет ваши сохранения этой карты после подтверждения.
В одиночной игре пауза начинается при открытии меню.
В сети сохранение или загрузку из F10 может предложить любой активный игрок. Остальным нужно подтвердить запрос за 30 секунд.
Only active humans participate in bank copying and voting.

## 04. Save
Open F10 and select Custom Save Settings. Any active player can request a checkpoint.
Enter a save name of 1 to 32 Russian or English letters, spaces or digits.
Save game returns to the mission. Reopen F10 to see the new row.
A repeated name creates a separate checkpoint. Scripted saves keep their title.
Solo browsing holds the mission. Network browsing leaves the team playing.
The shared pause covers the write and the confirmed restore.
Expanded tracks movie players, music commands and supported waits.
A loaded soundtrack can restart at the beginning. Timing is approximate.
The list verifies in-memory records. Disk persistence requires a fresh session.
For a scripted save use UMS_SaveStageWithDescription(2, "Base", "Hold the gate").
The simpler UMS_SaveStage(2, "Base") also works.
Save at a quiet point between waves for the closest match.

## 05. Load
Select a checkpoint in F10 and press Load to propose a team restore.
Use UMS_ShowLoadMenu(true, false) before defeat for a mandatory choice.
The game session must still be running. A completed defeat cannot be undone.
A temporary recovery snapshot protects against object creation failures.
Recovery is best effort. It cannot undo arbitrary trigger side effects.

## 06. Mission time and references
UMS_GetMissionTime returns the restored mission clock.
The engine clock and running Wait threads continue on their original timeline.
UMS reuses compatible live units and matches unique initial sites across runs.
References to dead or recreated units in private map variables can be stale.

## 07. Multiplayer
F10 saves and loads require unanimous approval. The requester accepts automatically. A decline or 30 seconds without agreement cancels the request. Scripted saves and automatic loads keep their existing rules.
The default roster policy asks for confirmation when a player changes.
A missing player keeps the original slot, resources and army.
Only mutual allies in the checkpoint receive control of that army.
The empty slot must stay free. Strict mode rejects roster changes.
A corrupt or incompatible copy is skipped before world restoration.
Details in Restore Report show shared slots and skipped copies.
При игре втроём оставьте четвёртый слот свободным.
Армия и ресурсы останутся у владельца. Управление получат союзники.
При строгой проверке требуется прежний состав.
Publisher and region boundaries still apply. Keep bank sizes small.
Format 10 stores two generations in a separate pair of files per map ID.
MyMap uses UMS12MyMapA and UMS12MyMapB. Zero becomes 00 and underscore becomes 0X.
For manual setup preload both names for every human slot in the map.
Each key holds up to four unit records with their first behavior.
Old shared files remain untouched.
Use load_UMS once. Review skipped or partial fields in the optional adapter TSV.

## 08. World
UMS captures supported player resources, alliances, objects and orders.
UMS restores computer difficulty and the two wave exclusions on each unit.
Expanded also captures active campaign AI options and supported attack timers.
Safe leaves controller startup, wave membership and wave orders alone.
Balanced can reattach restored units to a compatible live attack group.
A missing group keeps its unit orders. UMS never resends an attack wave.
See Restore Report, World, Details for wave and cinematic diagnostics.
Private AI plans and exact movie frames are unavailable.
The snapshot also includes selection, camera target, fog alpha and daylight.
SetDecoration records visibility. Set scale, tint and animation after binding.
RegisterDialog and RegisterControl accept live IDs. Pass zero before destruction.
RegisterDialogBuilder takes the same key and a short trigger without waits.
That trigger must recreate the dialog and register its new handles.
Use WorldRestored to reconnect click events and any private map variables.
A restored window cannot resume a native Wait in an unrelated map trigger.
A Data Table dialog or control must remain valid. UMS never guesses IDs.
Fog tracking samples a four-unit grid. Short glimpses can be missed.
An incomplete scan leaves exploration alone. Disable for custom vision rules.
Safe skips replay. Balanced retries simple point launches and known orders.
Extended adds approved launch and production commands. Replay can change timing.
Register custom cooldown links and test shared costs in the target mod.

## 09. Accessible scenario data
UMS scans the global Data Table and skips reserved UMS names.
Restore requires an existing entry with the same name and type.
Supported values include numbers, flags, strings, points, units and groups.
For exposed triggers and objectives UMS restores enabled or objective state.
Data Table timers restore pause only. RegisterTimerEx restores a known period.
RegisterTimerWindow uses the timer key. Use DestroyObjective for owned goals.
Session IDs from GetObjectId survive recreation in the same game.
Use BeforeSave and WorldRestored for private variables and cross-session links.
The optional Python adapter runs once on a map copy, never on a client.
Expanded resumes eligible waits inside nested direct void helper calls.
Conversion checks generated size and rejects recursive calls.
A campaign movie reopens in a full-screen window with its saved position.
Always test the complete sequence, including skip and the following action.
Check the generated report for unsupported triggers and event contexts.
Ordinary GUI globals are separate. Optional hooks can handle private data.

Use stable keys for optional GUI actions at map initialization.
UMS_RegisterTrigger records enabled flags and logical execution counts.
Load immediately restores known flags. Live threads can still complete.
UMS_SetInt and related actions track values, array elements and instance locals.
Use UMS_GetCurrentInstance inside short sequence actions.
CreateSequence, AddWait, AddAction and StartSequence define a resumable flow.
Use UMS waits between actions. Never sleep inside the action itself.
UMS_SetMissionPhase and UMS_SetChoice record progress and branch decisions.
UMS_RunOnce claims a reward before dispatch. Interrupted claims stay blocked.
UMS_RegisterScene accepts a short start trigger. CompleteScene closes it.
Mode 0 restarts unfinished scenes. Mode 1 relies on a managed sequence.
Mode 2 skips to the registered finish trigger.
Use the AI restore event to reconnect your map AI to surviving units.
UMS restores accessible orders. Private AI plans stay with the map.
Use typed values for camera information, filters, colors, sound links, orders and commands.
Keep live windows, markers and pings valid. The adapter skips known destruction sites.
UMS_SetRandomSeed and UMS_RandomStreamInt isolate repeatable random draws.
Limits are 1024 triggers, 256 sequences, 4096 steps and 512 active instances.
There are 4096 managed values and 64 scenes.
The report shows observed conflicts. Unknown scripts may still run.

## 10. Limits
A checkpoint restores world state. It cannot rewind the script interpreter.
An already completed scene may stay completed. A wave may run out of order.
Trigger events from recreated units can still reach the map.
The object limit is 8192. Large snapshots may exceed SC2 bank limits.
If all F10 slots are occupied, call UMS_ShowLoadMenu directly.

## 11. Custom libraries in 0.34

Rebuild from the original map. Use the matching 0.34 mod with Expanded.
For map-owned Galaxy files, keep the include chain reachable from MapScript.
For an external library, supply its extracted Galaxy source directory.

    python scenario_bind.py MyMap.SC2Map --analyze --dependency MyMod.SC2Mod
    python scenario_bind.py MyMap.SC2Map --expanded --retain-ui --dependency MyMod.SC2Mod

Repeat --dependency for additional sources. Expanded reads them without editing them.
Check LibraryEffect for possible blocking calls and ActionSite for source counts.
A guarded handler can prevent saving until it finishes. It cannot safely restart.
The 512 frame limit applies to live continuations, independently of source counts.
The prepared map writes its own checkpoint data. It leaves external bank files alone.

## 12. Test
UMS 0.34 restores playable bounds, individual pauses and the mission clock.
UMS 0.44 reads format 12 only. Keep the earlier files as backups.
Expanded selects Extended. Use UMS_SetRestoreMode(0) after binding for Safe.
Use Verify to compare buildings, abilities, behaviors, orders and timers.
Details counts saved string characters, excluding XML and localized text.
Control fades ignore missing slots. A timer start records its period and clock.
Check the TSV for available window builders and observed visual calls.
Movie time is estimated. A named bookmark can repeat part of the animation.

Проверка версии 0.34.
Банки начинаются с UMS12. В тестовых КСП 3 используется новый ID KSP3_71_W32. Сохранения 0.29 остаются отдельно.
Expanded сохраняет до 512 одновременных ожиданий на карту.
Если активное ожидание нельзя продолжить, сохранение блокируется.
Завершите действие и повторите попытку. Старый снимок останется доступен.
Для точек этапов используйте UMS_SaveStage. Они необязательны.
В отчёте сравните контрольные суммы и первое расхождение.
Плавные переходы и позиция ролика между закладками приблизительны.
Проверьте границы участка и таймер при возврате к предыдущей атаке.
Сделайте копию карты и добавьте load_UMS при инициализации.
Для продолжения сценария подготовьте копию с --expanded --retain-ui.
Сохранитесь в окне выбора и загрузите этап после выбора героя.
Проверьте повторное нажатие, отсчёт и запуск следующей сцены.
В F10 откройте Restore Report и выберите Verify.
Команды с пометкой Applied требуют проверки в игре.

In the demo enter -scenario and save within 30 seconds from F10.
Reopen the menu to see the new checkpoint at the top of the list.
Wait for Defense, load the checkpoint and compare the reward and random roll.
Check Restore Report under Scenario and Log.
The KSP copies include UMS. Install the mod for the demo only. Open F10 and save twice.
Move a unit and change resources. Load the first checkpoint and compare.
Open Restore report for object reuse and skipped data. Repeat on four clients.
The test copy adds only load_UMS and has no custom chat commands.
