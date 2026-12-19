# Universal Multi Save 16

Multiplayer checkpoints for StarCraft II custom maps. A single GUI action starts the shared checkpoint browser. The optional scenario adapter adds access to map-owned state.

[Download the mod](./UniversalMultiSave.SC2Mod) · [Test map](./UniversalMultiSave_Test.SC2Map) · [GUI library](./UniversalMultiSave.SC2Lib) · [Author guide](./src/README.md)

## Play the demo

1. Download the packed mod and put it in your StarCraft II Mods folder under the name UniversalMultiSave.SC2Mod.
2. Open UniversalMultiSave_Test.SC2Map in the editor and use Test Document.
3. Enter **-scenario** in game chat. Open **F10 → Custom Save Settings → Save checkpoint** during the 30-second delay.
4. Wait for the reward, reload the checkpoint and compare the remaining delay and random roll. Inspect **Restore Report → Scenario**.

## Add checkpoints to your own map

Add the mod dependency. At map initialization choose the **load_UMS** action in Trigger Editor. Use a unique map ID, a display title and a compatibility version.

~~~galaxy
load_UMS("Example01", "Landing", 1);
~~~

The example shows the GUI action. If you write Galaxy directly, call UMS_OPEN and ensure literal bank preloads for all eligible slots in the map. The GUI wrapper handles the preloads. Inspect BankList.xml after saving.

~~~galaxy
UMS_SaveStageWithDescription(1, "Landing", "Choose a hero before the first wave.");
UMS_ShowLoadMenu(true, false);
~~~

Call the menu before ending a game. Players vote on a common checkpoint. The leader can also save from F10. The shared UniversalMultiSave bank separates maps by ID and compatibility version. SC2 bank storage also depends on the publisher.

## Restore a choice dialog

[Choice.galaxy](examples/Choice.galaxy) is a complete map-level example. Paste it into a Custom Script definition, then call RouteInit() once after load_UMS. Save while choosing a route, choose North and wait for arrival. Load that checkpoint and choose South. A second save during the march tests the remaining ten-second delay.


Register a persistent dialog with UMS_RegisterDialog and its buttons with UMS_RegisterControl. Prefer hiding widgets while their callbacks still reference them. Before destroying a registered widget, unregister it by passing zero with its key.

If a window can be destroyed, register **UMS_RegisterDialogBuilder** with the same dialog key. Its short trigger must rebuild missing widgets, bind click handlers and register the replacement handles. Restore the selected option, voter flags and remaining time in WorldRestored. Resume one countdown after Loaded. Stop only the old countdown that belongs to this window.

## Optional map script adapter

Run the following command using Python 3.10+ on an exported copy of your map script, before adding any generated bindings.

~~~sh
python src/scenario_bind.py MapScript.galaxy Scenario.galaxy --dialog gv_Menu --control gv_Confirm
~~~

If possible, export the same clean map twice and add **--verify-export Second.galaxy**. This skips declarations with a changed name or type signature and marks them Unstable in the report. It checks symbol names and types, not field ownership. Always compile the map after adding the adapter.

Replace the names with your own persistent GUI variables or omit the two flags. Inspect Scenario.tsv and Scenario.galaxy. The tool reads exported declarations and writes separate files. It does not edit your map. Add the reviewed code as map-level Custom Script, then call UMS_BindScenario() once after load_UMS and after trigger initialization. Call UMS_RebindWindows() when the specified controls change.

The adapter is optional and experimental. Review numeric IDs, array sizes and timer code. The underlying autostate generator assumes one-shot game timers. For periodic timers remove those generated timer operations and use UMS_RegisterTimerEx. Use the GUI-only approach for maps with no exported Galaxy. Never import both the mod and its SC2Lib into the same map.

## Scope and limits

UMS restores accessible units, player state, registered UI, managed values and sequences. It cannot rewind the Galaxy interpreter, arbitrary native Wait threads, private AI internals or callbacks for destroyed controls. Use UMS_AddWait between short sequence actions. Existing custom threads may continue while a checkpoint loads. Scenario and Log report observed state and conflicts. The optional generator cannot reconstruct an arbitrary call stack.

Format 5 keeps earlier bank formats separate. Bank size and network limits still apply. Back up your maps and banks before testing. The included test map uses the mod dependency. Campaign maps are not included.

## Source and verification

The src directory includes editable SC2 components, commented Galaxy modules, layout XML, generator and tests. The packed files at the root are ready for testing. The editor compiler generated all 341 GUI function bodies. The source comparison reported zero differences. The JavaScript tests simulate Galaxy native calls. Interactive multiplayer, Battle.net persistence and actual load time need gameplay testing.

Run from src with Node.js and Python.

~~~sh
node test-menu.mjs
node test-scenario.mjs
node test-transition.mjs
node test-rewind.mjs
node test-auto.mjs
node test-extended.mjs
python test-bind.py
~~~

For GUI regeneration use pycparser, set NATIVE to NativeLib.TriggerLib and NAT to natives.galaxy from your SC2 installation or development data. Run layout.py and build.py from src. Compile the resulting components in the SC2 Editor, set UMS_GENERATED to the editor-generated library script, and run build.py again to compare bodies. Save as a packed mod or use SC2EditorMCP map.export. Always regenerate and verify the Galaxy script after changing the GUI.
