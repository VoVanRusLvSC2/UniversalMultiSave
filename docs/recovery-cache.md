# Faster local regression builds

From the repository root in PowerShell, point the build at a private local
cache outside your maps, source checkout and distribution folder.

```powershell
$env:UMS_AST_CACHE = Join-Path $env:LOCALAPPDATA 'UniversalMultiSave\qa-cache'
python src/setup_ums.py --prepare 'D:\Maps\Example.SC2Map'
```

The cache can contain private map data. Use a directory that only you can
write to. Checksums detect damaged entries, but do not authenticate an
untrusted cache. Clear the directory between campaigns if disk use grows.
The build does not depend on these files. Without the variable only bounded
in-process reuse is enabled. Set it to `off` in a fresh process for a
reference build without the optional caches.

## What gets reused

- Recovery queries use the exact JS bundle, QuickJS extension for disk
  entries, export name and typed positional arguments. Project queries
  include the ordered sources and SDK. Changing a Python emitter keeps
  reusable pure query results. Changing JS invalidates queries that
  execute that bundle. Worker syntax and declaration-order checks run an
  isolated bundle with the same SDK and validator code. Unrelated UI changes
  can reuse those checks when the generated Galaxy text is byte-identical.
- Standalone worker queries share a smaller VM without project-wide ownership
  analysis. Changes confined to cursor proofs leave cached trigger factories,
  shape queries and call sites usable. They still invalidate the full project.
  A change to a shared helper invalidates both bundles.
- The separate project index includes dependency files, settings, engine
  identity and analysis rules. Bundled rules use checkout-relative names
  and exact bytes so an unchanged snapshot can reuse the same index.
  External dependency locations remain part of the key. Missing dependencies disable that index on disk.
- Only completed token streams are shared. Tokens are immutable and each
  consumer gets an independent iterator. Partial scans and lexical errors
  never publish an entry. Each process can retain up to 900,000 weighted
  units across recent scripts. A token costs one unit and each 48 source
  characters add another. This accommodates both the original and a rewritten
  copy of a 340,000-token map. Account for this memory per parallel process.
- Only the distributed library XML is shared across maps. Its bytes, library
  ID and Python version select the entry. Map triggers are read fresh.
- Gameplay code generation, report generation, recovery archives and MPQ
  packing still run for each build. A corrupt cache entry is a miss.
  Cache files are internal envelopes. A digest covers the payload including
  its type. Raw UTF-8 string records avoid re-escaping serialized JSON or XML.
  Existing JSON payloads remain readable.

## Reproduce the comparison

```powershell
python tools/benchmark_recovery.py 'D:\Maps\Example.SC2Map'
```

Use a clean source map. The benchmark prepares disposable copies with the
same map ID in three fresh processes. It measures the command including
packaging and excludes staging the input and comparing the outputs. The
first run disables the optional caches. The second populates an empty
directory and the third uses it again. The comparison requires identical
SHA-256 digests of the published MapScript.galaxy, Triggers and report.tsv.
Archive container bytes may vary. These checks do not imply native Galaxy
compilation or gameplay equivalence.

## Build a local comparison set

Use a fresh output directory for each run. Keep the same input filenames
and cache location across runs. Supply only authorized local maps.

~~~powershell
python tools/batch_recovery.py D:\QA\Input\One.SC2Map D:\QA\Input\Two.SC2Map --out D:\QA\Run01 --cache D:\QA\Cache --jobs 2
~~~

The runner isolates each author copy and report directory, keeps a stable
QA bank ID per filename and checks each packed map as soon as it is built.
Use one to three workers depending on memory. A failed job retains its logs
and prevents publication of manifest.csv. A complete manifest is input to
compare_scenario_reports.py. The QA bank names differ from product names.
A completed build can still contain Partial fields.

## Repeat packed checks without rebuilding

A new batch manifest records archive and report paths, both SHA-256 digests
and build and verification times. After changing only the verifier, use an
unused output filename on a volume supporting hard links.

~~~powershell
python tools/recheck_archives.py D:\QA\Run01\manifest.csv --out D:\QA\Run01\inspection-02.json --jobs 3
~~~

This command checks the exact files listed in one revision. Each worker
checks its pair of digests before and after the packed-source inspection.
The command collects failures across maps and publishes a new JSON receipt
only when every listed map passes. The original manifest stays unchanged.
Old report-only manifests still work for field comparison. They lack the
archive identity required for this command.

For changes to generator code, scripts, inputs or runtime, rebuild first.
Compare with the complete baseline to detect omitted maps. A successful
inspection reports coverage counts and does not imply zero Partial fields,
native Galaxy compilation or gameplay verification.

## Compare transitions across large batches

Both runners accept an optional previous manifest. Use the same input filenames.

~~~powershell
python tools/batch_recovery.py D:\QA\Input\One.SC2Map D:\QA\Input\Two.SC2Map --out D:\QA\Run02 --cache D:\QA\Cache --jobs 3 --baseline D:\QA\Run01\manifest.csv
python tools/recheck_archives.py D:\QA\Run02\manifest.csv --out D:\QA\Run02\inspection-03.json --baseline D:\QA\Run01\manifest.csv
~~~

With a baseline, missing or additional maps fail before any job starts.
Jobs with longer recorded build or verification times run first. The verifier
uses the previous report for the same map to check migrated UI writers inside
the packed code. Field and UI regressions prevent publication of the final
manifest or receipt. Previous reports are hash-checked. Baseline archives are
not needed. Run the separate release gate to require complete coverage.

~~~powershell
python tools/compare_scenario_reports.py D:\QA\Run01\manifest.csv D:\QA\Run02\manifest.csv D:\QA\Run02\diff.json --require-full
~~~

## Verify editable map recovery

~~~powershell
python tools/check_roundtrip.py D:\QA\Run02\manifest.csv D:\QA\Input --jobs 3
~~~

Keep each build's private `recovery.zip` beside its report. The second
argument is the directory of original maps with the same names used to
build the batch. Both packed maps and component folders are accepted.

Each process removes UMS from a temporary copy, repacks it and compares
the extracted contents to the original. The comparison uses case-insensitive
entry names and byte-level digests for every extracted component, including
`Triggers` where present. It rejects missing, additional, changed and
colliding names. This tests map preparation and removal independently of
the in-game checkpoint system. Do not distribute the recovery archives.

## Select UI cases for a focused change

~~~powershell
python tools/ui_batches.py D:\QA\Run02\manifest.csv D:\QA\Run02\ui.json
~~~

`groups` retains the runtime routes, including separate evidence for
literal cells in arrays. Each item also carries its own AST `stage`.
A report that lacks this information uses `unreported`. A stage is a
diagnostic observation, independent of the field's coverage verdict.

`first_batch` chooses up to three maps. At each step it prefers the
largest total weight of previously unrepresented route and stage pairs.
A tie favors the map with more actual fields in these groups. Use the
`stages` list for a change that targets a specific stage. Its `routes`
are zero-based indices into `groups`. A representative field says
nothing about the correctness of its siblings. Only `fields_on_maps`
counts concrete fields on selected maps. Run the full manifest comparison
after changes to the compiler or runtime.

Use `investigations` to group overlapping evidence across routes. It
keeps alternative creators and mixed predecessor sets together. The
`sample` selection uses these groups. A field contributes once even
when a loop reads the same cursor repeatedly. Check the original entry
under `groups[].items[].evidence.unclaimed_reads` for the preceding call
and any call recorded across a wait. Offsets and line numbers refer to
the normalized input of that analysis pass. A predecessor alone cannot
prove which constructor owns the handle.

## Run the offline regression suites in batches

Run the following from the repository root. Choose a fresh directory for
each run. Both Python and Node.js must be available.

~~~powershell
python src/run-tests.py --jobs 3 --out D:\QA\Suites01
python src/run-tests.py --jobs 3 --out D:\QA\Suites02 --previous D:\QA\Suites01\summary.json
~~~

Each suite runs in a separate process with its own temporary directory.
A failed suite keeps its log and makes the batch fail after the remaining
suites finish. Check the exit code and the per-suite codes in `summary.json`.
An interrupted batch can have individual logs without a final summary.

The first parallel run schedules larger scripts first. Subsequent runs can
use the recorded durations. Suite discovery runs from scratch every time,
so a newly added script runs even when absent from the previous summary.
No pass or failure is cached. The default `python src/run-tests.py` remains
serial and stops on the first failure. Use fewer workers if map preparation
is already using most of the available memory.

## Wizard startup cost

The wizard keeps a single private, comment-preserving XML tree until the
final serialization. Standalone installation still writes its intermediate
project. Neither path shares editable XML across builds.

The pre-instrumentation entry query uses the Recovery parser and the exact
source text to locate InitMap. Its cache key includes the dedicated JS rules,
vendored parser and engine. Ambiguous or invalid input falls back to the
normal declaration pass. The rest of the compiler still analyzes the
instrumented source, including the complete project and its dependencies.

On twelve local source scripts, all three offsets agreed with the previous
declaration pass. The sum of observed query times was 95.30 seconds on the
existing path, 26.15 seconds for the first dedicated requests and 0.11 seconds
for in-process repeats. The existing path had some warm entries. These are
stage timings, not end-to-end map preparation or in-game load times.

## Large call-site queries

Above the shared parser retention limit, the compiler splits source at
complete top-level statements. Each chunk records its local definitions
and direct calls. Name filtering happens after joining definitions across
the entire file. A syntax error invalidates the query. The cache for this
pass depends only on the parser, its index rules, the engine and chunk text.

A deep expression can exhaust QuickJS's default stack even inside one
declaration. Pure queries retry once on a separate thread with an 8 MiB
native stack and a 4 MiB JS limit. Modified contexts never retry or share
cache entries. A second failure propagates to the caller.
