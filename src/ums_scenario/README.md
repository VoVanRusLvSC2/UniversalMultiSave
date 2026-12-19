# Expanded map generator

Keep this directory next to `scenario_bind.py`. Run the following in `src` with Python 3.10+ and a clean, editable map copy.

```powershell
python scenario_bind.py MyMap.SC2Map --analyze
python scenario_bind.py MyMap.SC2Map --expanded --retain-ui
```

The CLI handles inputs, validation and output. Use the generated TSV to inspect coverage. Players run the compiled map and mod.

| Module | Responsibility |
|---|---|
| source.py | Read declarations, fields and argument lists while protecting strings and comments. |
| fields.py | Select supported values and generate field bindings. |
| events.py | Connect periodic events, attack clocks and AI hooks. |
| waits.py | Generate continuations, local frames and wait guards. |
| films.py | Connect cinematic actions and bookmarks. |
| presentation.py | Identify reproducible visual actions and restore their order. |
| rewind.py | Plan handler cancellation, persistent markers and placed-unit event bindings. |
| templates.py | Load Galaxy files and validate callback placement. |

## Runtime order

Edit shared Galaxy routines in [galaxy](galaxy/). Python emits the statements that depend on the input map. [Lifecycle.galaxy](galaxy/Lifecycle.galaxy) defines five substitution points.

1. `install` registers callbacks once and records original unit handles.
2. `capture` supplements the map variables on normal and recovery saves.
3. `before_load` runs after the mod validates the save and captures recovery data.
4. `restore` follows variable restoration. It reconciles markers, listeners and the visible stage.
5. `continuations` registers resumable work with the mod.

Run `python run-tests.py` from the parent directory with Node.js available. Regenerate maps from the original source after changes.
