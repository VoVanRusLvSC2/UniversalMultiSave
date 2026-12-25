# How to review a checkpoint change

A field can keep the same name and type while its target changes. For
example, a click handler hides one button and places a new button in a
different array cell. Two buttons may still be visible even though only
one is reachable by that cell. Saving just the array value loses the other
button. A correct restore must also preserve which click the scenario accepts.

## Trace through the implementation

| Stage | Responsibility | Start here |
|---|---|---|
| Source | Identify constructors, ownership, indexing, escapes and replacement sites | [Recovery UI analysis](../src/ums_scenario/frontend/recovery/ui_ownership.js) |
| Selection | Choose one strategy per field. Exclude specialized routes before selecting a generic owner | [Live owners](../src/ums_scenario/compiler/live_owners.py) |
| Placement | Match every writer after expansion. Preserve evaluation order and original indices | [Executable handoffs](../src/ums_scenario/compiler/displaced.py) |
| Persistence | Save presence separately from value. Validate owner and kind before mutation. Recreate with fresh handles | [Button history](../src/ums_scenario/galaxy/DisplacedControls48.galaxy) |
| Integration | Include the same mechanism in preflight, capture, preparation and final checks | [Field emission](../src/ums_scenario/field_emit.py) |
| Evidence | Compare actual assignments and phase arguments against reported routes | [Packed audit](../src/ums_scenario/verification/displaced.py) |
| Regression | Test a second seat, a future replacement, fresh IDs and a damaged record | [Executable example](../src/tests/test-displaced48.py) |

The observer may already wrap the producer when expansion moves it into a
worker. Match that call on the executable tree. Keep the original tree as
the authority for ownership. Never use a report string or fixture name to
select this strategy. A missing executable writer invalidates the entire
family. Updating the matcher requires a negative test with the same button
name but a different index or parent.

## Following one button through a checkpoint

Consider a menu whose author creates buttons in cells 1 and 3. Empty
cell 2 can contain a stale numeric handle after another build of the
menu. Checking that a button exists does not establish that it belongs
to cell 2.

1. [Recovery](../src/ums_scenario/frontend/recovery/ui_ownership.js) collects typed targets,
   assignment coordinates and possible competing writers. An expression
   such as `NextIndex()` must never be evaluated twice.
2. [Assignment analysis](../src/ums_scenario/analysis/widget_claims.py)
   places a stamp where the creator actually ran. For conditional
   factories this is inside the branch. A trailing `LastCreated()`
   can still refer to a previous control if every condition was false.
3. [Slot selection](../src/ums_scenario/compiler/widget_slots.py)
   resolves the field once. Save, preparation and animation use its
   ownership predicate. A worker borrowing a control uses the same
   coordinates when resuming. A guarded parent also has to match the
   current native owner and generation.
4. [Fixed families](../src/ums_scenario/compiler/dialogs.py) visit
   literal cells separately. The remaining loop writes explicit absence
   and clears only the reference during preparation. It never reads,
   destroys or animates a widget through cell 2. A competing writer
   disqualifies this optimization.
5. [Package checks](../src/ums_scenario/verification) independently
   examine the emitted tokens. Changing a destination, host, coordinate,
   branch stamp or vacancy flag must invalidate the corresponding check.
   An audit of an old archive only covers mechanisms recorded by that
   compiler version.

A stamp protects a surviving instance. Reconstructing a destroyed
instance also requires a verified factory, parent, properties and event
bindings. These are separate capabilities in the report. A field can
gain a stamp and remain Partial.

## Recycled controls and visible predecessors

An author can replace an array cell without deleting the old button.
While the older button is visible, the history writer gives it its own
anchor key. When an observed constructor reuses the number, the
[reset routine](../src/ums_scenario/galaxy/ForgetControl.galaxy) retires
the old aliases. It clears visibility, enabled state and fade curves for
every recipient of group writes, including non-user slots.

The [history reader](../src/ums_scenario/galaxy/DisplacedControls48.galaxy)
checks the forward key before touching a native handle. The following
rules apply to these predecessor slots only.

| Current binding | Saved record | Action |
|---|---|---|
| Retired | Vacant | Leave the slot vacant |
| Retired | Present | Recreate under the verified owner |
| Matches handle, parent and kind | Vacant | Release the owned predecessor |
| Matches handle, parent and kind | Present | Restore its properties |
| Conflicting handle, parent or kind | Either | Report the conflict before replay |

Vacant positions keep their ordinal so later relative anchors resolve to
the same sibling. The history count includes holes. An unobserved external
factory that recycles an ID without retiring aliases remains a risk.
The regression covers an observed reset in the same parent with the same
control kind, a sparse history and a foreign binding.

## Deferred placement

The child can be restored before its anchor. Queue its placement until
the refresh pass has published the parent keys. A per-ID pending count
covers both the first 4096 entries and the overflow table. Reset negates
an outstanding count. A subsequent enqueue preserves the sign, so reusing
a number cannot authorize the retired placement. A failed or superseded
pass still consumes every row and removes the per-ID counter at zero.

[Preparation](../src/ums_scenario/galaxy/PrepareUI.galaxy) skips refresh
after an error. Draining skips writes on failure and precedes readback.
The [package check](../src/ums_scenario/verification/layout.py) compares
the executable prefix to the template, ignoring comments and generated
local declarations. The independent [behavioral test](../src/tests/test-stock-position47.py)
injects errors at preparation, refresh and drain.

## Next subsystem reviews after UI

Apply the same separation of ownership, storage, reconstruction and evidence.
These are acceptance tests still needed, including on fresh sessions.

| Subsystem | First comparison after load | Next action to verify |
|---|---|---|
| Dialogs and timer windows | Parent generation, per-seat flags, children, binding and background | Reopen, select the next option and receive exactly one click |
| Regions and revealers | Placed identity or construction recipe, offsets, owner and explored area | Move a unit across the boundary and verify one event and correct vision |
| Triggers and clocks | Listener target, parent frame, deadline and cancellation generation | Advance past the deadline and check for a single reward |
| Objectives and markers | Progress, target, audience and remaining lifetime | Complete the objective again and remove the marker |
| Actors, sounds and scenes | Host, playback state, cursor accuracy and pending completion callback | Finish or skip and verify the next story action |
| External references and data | Separate session-owned state from persistent external data and fresh handles | Reopen with a changed external value and check the documented ownership rule |

For every case compare uninterrupted play with save, mutate, load and
repeat. Exercise both directions including a previously empty slot.
Preserve separate evidence for static analysis, packed script checks,
simulation, editor compilation and actual play. Report comparisons must
use one compiler revision for the candidate set. A changed assignment
count needs review even when the field inventory is unchanged.

## Relative control identity

A relative setter records the current parent generation for each affected
player. Retirement invalidates that generation. Sampling the same numeric
ID again cannot prove that the relationship survived. An explicit writer
can establish a new relationship. For a stale binding on a standard child,
capture can also observe detachment or a different registered parent. It
defers ambiguous reuse and template reads without a safe getter. This
requires observed retirement. The generation stays local to the session.

The snapshot stores a logical parent key. A fifth word R on a position
with relative anchor zero requires that key, so losing it cannot turn a
top-left relative position into absolute placement. Earlier four-word
positions remain readable. An old zero-anchor record already missing its
key is ambiguous. Earlier readers may reject the new tagged position.

## Multiple sites and optional children

Two handlers may create the same panel. Keep two independent decisions.

1. Can the compiler use one recipe to rebuild the current panel? The
   [Recovery query](../src/ums_scenario/frontend/recovery/repeated_windows.js)
   requires every writer to agree on a complete, ordered construction
   sequence. The [binding pass](../src/ums_scenario/analysis/scalar_widgets.py)
   checks typed globals, source registrations and escapes. It re-parses the
   selected body and instruments **each** original claim. An equivalent
   constructor does not prove that two live instances are interchangeable.
2. Was a particular child present at this checkpoint? A later image may
   appear only after a worker resumes. Keep its factory separate. Replaying
   it in the parent would reveal future state. For repeated sites the
   explicit owner and recipe must agree at every child assignment.
   For a conditional record image the
   [branch projection](../src/ums_scenario/frontend/recovery/conditional_windows.js)
   keeps the static constructor and full-dialog setting. It never evaluates
   the decision, delay, transition or reward. The
   [presence check](../src/ums_scenario/galaxy/ChildPrepare.galaxy) rejects a
   foreign parent before applying the saved payload or removing a control.

Run [repeated windows](../src/tests/test-repeated-windows48.py) and
[late images](../src/tests/test-late-images48.py) for the corresponding
simulations. Both use mock engine calls. In a game session, compare the
first visible frame after loading with the original, then cross the wait
and check that the image appears once at the expected time.

## Windows with different lifetimes in one array

Consider `int[SIZE + 1] windows` with `const int SIZE = 3`. The first
window belongs to a settings menu. Two different handlers write the
last window. Treating every cell like the first would risk rebuilding a
different menu after loading.

| Cell | Evidence | Restore behavior |
|---|---|---|
| `windows[1]` | One complete constructor, all child writers accounted for | Rebuild the parent and repair missing children using the original parent key. |
| `windows[3]` | Two assignments, both stamped, no unique constructor | Apply properties only to a matching live instance. Report a missing instance if it was required. |
| `windows[0]`, `windows[2]` | No assignments in the complete set of literal writes | Expect empty cells. Reject a live reference during capture. |

[Array analysis](../src/ums_scenario/analysis/scalar_widgets.py) uses the
same integer extent rules as global field discovery. A dynamic index,
out-of-bounds write or escaped owner invalidates the static proof. Child
arrays require complete coverage even if some parent windows are only
observed. One raw engine ID can be reused by an unrelated control.

For each observed cell, [verify the writer count and both transfer
directions](../src/ums_scenario/verification/widget_claims.py). The
[gap check](../src/ums_scenario/verification/vacant_slots.py) excludes
both rebuilt and observed cells. An omitted writer or a wrong destination
must fail inspection. The [mixed window test](../src/tests/test-mixed-windows48.py)
exercises those failures and simulates repeated repairs with a live sibling.
A passing test does not prove that a destroyed sibling can be recreated.

## One window reached through multiple fields

The visible state of a registered HUD belongs to the player. A private menu
or the loading curtain can temporarily hide the native window. A checkpoint
taken then must read the visibility that will apply when the last layer
closes. Saving the native value would persist the menu's temporary hide.

[Registered panels](../src/mod/Presentation.galaxy) and
[live library references](../src/ums_scenario/galaxy/IsolatedUI.galaxy)
both resolve the current window through
[UMSX_OverlayIndex and UMSX_WindowVisibility](../src/mod/tracked/DialogControls.galaxy).
Resolve the slot once per transfer. Removal can move the last window to a
different slot, so a saved index would be stale. On load, map the player
before checking which layer owns the destination. Update only that seat's
deferred bit while covered. Uncovered seats use native visibility and
readback. This preserves existing bank keys and keeps the HUD hidden until
[the final layer closes](../src/mod/Interface.galaxy).

[Alias regression](../src/tests/test-isolated-ui47.mjs) exercises both
writer orders, a moved slot, swapped players and a private browser.
[Layer regression](../src/tests/test-dialog-layers48.mjs) exercises actual
mask transitions in the simulator. Neither test establishes that an
unregistered or destroyed window can be recreated.

## Resolve the parent before repairing a child

A dialog array slot can be assigned more than once for the same allocation.
[Live owner resolution](../src/ums_scenario/compiler/live_owners.py) first
matches the literal assignments against every registered write. For each
array it then checks both directions of the relation between the source
location of DialogCreate and the destination cell. Two reads into the same
cell are consistent. Two distinct allocation sites with identical arguments
are ambiguous. The slot is resolved again in the current session.

An author helper can publish the parent before returning. [Recovery
analysis](../src/ums_scenario/frontend/recovery/ui_ownership.js) follows a
direct void call with matching arity and a straight-line body beginning
with a dialog constructor. A global handoff inside the helper uses the
inner allocation site. A handoff in the caller uses its own call site.
The compiler walks nested arguments and checks the
[SDK effect catalog](../src/ums_scenario/catalog/dialog_effects.py).
Adding a list item or changing the selection can preserve the last window
while changing the UI. Neither operation grants permission to repeat it.

The [alias test](../src/tests/test-dialog-aliases48.py) checks for a
surviving parent under a new ID, a missing child, and two consecutive
prepare passes. A verified parent alone does not grant permission to create
a control. The type, placement and consumers must also have a recovery path.

## Local controls used as layout anchors

The author can create an image in a map initialization callback, store its
handle in a local variable, and attach a persistent caption to it. The
variable expires on return. The image remains in the world. Recording only
the caption loses the identity of its reference frame.

1. [Find private startup anchors](../src/ums_scenario/frontend/recovery/startup_anchors.js).
   Check registration, map initialization, caller uniqueness, direct
   construction, assignment and every local use. An escaping handle or
   a callback that can run twice invalidates the single-slot proof.
2. [Give the control a persistent slot](../src/ums_scenario/analysis/overwritten_controls.py)
   in the game copy. The key uses callback and local names. Original
   constructor calls, argument evaluation and the editor source stay intact.
3. [Collect placement edges](../src/ums_scenario/frontend/recovery/ui_ownership.js)
   on either side of the assignment. GUI output can position the last
   created control before storing its ID.
4. [Resolve dependencies](../src/ums_scenario/compiler/selections.py) from
   recoverable leaves toward their anchors. A scalar anchor requires a
   relative child. It cannot stand in for an indexed selection.
5. Register all fresh IDs before draining queued layout changes. The
   [startup chain simulation](../src/tests/test-startup-anchors48.py)
   changes window and control IDs, swaps player seats, runs prepare twice
   and checks the deferred placement results.

A known slot can participate in restore while its control still exists.
Creating a new control also requires a verified type and recoverable
consumers. A writeout label or an opaque reference can prevent allocation
for the whole upstream chain.

### Choosing a placement reference

Resolve the reference independently of the child constructor. The same
control can be reachable through a temporary, a persistent field and a
layout path. Retain one durable identity for placement.

| Evidence in the source | Reference used on load | Limit |
| --- | --- | --- |
| Adjacent assignments of LastCreated to a local and a persistent cell | Cell with matching index expressions | Same straight-line block |
| Private startup loop with a temporary host reused on each iteration | Mirror array indexed by the original GUI loop cursor | Literal inclusive bounds in 0..255, validated calls and matched begin/step/end |
| Standard frame with a proven scalar layout path | Current layout binding | No indexed or dynamic path |

The mirror is inserted after the temporary receives the handle. Size it
by the highest index plus one, including an unused prefix for loops that
start above zero. Each assignment site has a separate array. The map can
reuse the local later. The array stores handles, not permission to create
those objects. Retain the parent check and resolve the new IDs before
applying layout. See [placement tests](../src/tests/test-placement-host48.py).

### Anonymous captions and control grids

A caption placed against a button may have no field of its own. The
initializer proof can introduce a private slot when the constructor is
followed by an optional literal style, a relative placement and a fresh
constructor. Inspect the latter's arguments before accepting it as a
boundary. A second assignment or a wait invalidates this handoff. The
new slot still passes through normal owner and consumer checks.

A subsequent grid may contain reads of LastCreated. Each accepted read
must directly populate an array cell after its own constructor in the
same block. An allocation inside a loop cannot justify a read outside
it. This remains true when the source has nested loops or zero iterations.

The visual observer splits actions at Recovery statement boundaries.
An inserted assignment can share a line with a constructor. Neither a
newline nor a closing parenthesis inside a caption separates statements.
Preserve line endings for GUI comparisons and keep any new observation
inside the original block.

Label allocation is independent of the writeout flag. The property codec
saves the mode and optional duration. Recreated text may start at its
first character. Verify the logical click and visual playback separately.

## Applying the same checks outside the UI

A saved handle is a reference into a particular world. For each family,
establish the identity, the state that changes and an observable result
after the next scenario action. Keep family-specific engine operations
separate. Share the phase ordering and the regression checks.

| Family | Identity to resolve | Failure to test after loading |
| --- | --- | --- |
| Region and revealer | Region geometry, owner and attachment | Future visibility survives or a destroyed source reveals twice |
| Trigger and timer | Registration, instance generation and deadline | Old callback fires again or the next interval is lost |
| Timer window | Timer identity and parent window | Correct digits on a window bound to the wrong timer |
| Actor and sound | Host, playback instance and timeline | Future instance survives or a past cue fires a story action twice |
| Objective and ping | Mission object, progress and recipients | Text rewinds but the next completion event is lost |
| Bank and script data | Map namespace, field type and presence | An absent entry returns as zero or a future key survives |

For each case, save before a change, change the world, load, then repeat
the change. Compare against an uninterrupted trace. Include the reverse
direction and a fresh session. Test both a missing child and a foreign
child reusing the numeric handle. Treat stored configuration, successful
allocation and verified behavior as distinct results. This table describes
test obligations, not a coverage claim.
