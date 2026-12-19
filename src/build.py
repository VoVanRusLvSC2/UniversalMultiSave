"""Generate editable UMS trigger components and the demo from the source modules."""
from pathlib import Path
from xml.etree import ElementTree as E
from copy import deepcopy
import re, json, zlib, textwrap
base=Path(__file__).resolve().parent
mod=base/'UniversalMultiSave.SC2Mod'
demo=base/'UniversalMultiSave_Test.SC2Map'
L='A55E0401'
title='Universal Multi Save'
def write(path,s):
    path.parent.mkdir(parents=True,exist_ok=True)
    path.write_text(s,encoding='utf-8')
def xml(path,root):
    # SC2 strips XML indentation from each physical line, including Galaxy.
    root=deepcopy(root)
    def blocks(node,depth):
        if node.tag in ('ScriptCode','Comment') and node.text:
            body=node.text.strip('\n')
            if node.tag=='Comment' and not body.startswith('# UMS generator'):
                body='\n'.join(textwrap.fill(line,80,break_long_words=False,break_on_hyphens=False)
                               for line in re.split(r'(?<=[.!?]) +|\n',body))
            node.text='\n'+''.join('    '*(depth+1)+line+'\n' for line in body.splitlines())+'    '*depth
        for child in node: blocks(child,depth+1)
    blocks(root,0)
    E.indent(root,space='    ')
    write(path,'<?xml version="1.0" encoding="utf-8"?>\n'+E.tostring(root,encoding='unicode')+'\n')
def sub(el,tag,txt=None,**attrs):
    child=E.SubElement(el,tag,attrs)
    child.text=txt
    return child
def uid(s):
    return '%08X'%(zlib.crc32(('UMS:'+s).encode())&0xffffffff)
def begin(islib):
    global tree,doc,root,names,locale,owner
    owner=L if islib else ''
    tree=E.Element('TriggerData')
    doc=sub(tree,'Library',Id=L) if islib else tree
    root=sub(doc,'Root')
    names={}
    locale={'Library/Name/'+L:title} if islib else {}
def ref(el,tag,typ,id,lib=None):
    if lib is None: lib=owner
    return sub(el,tag,Type=typ,Id=id,**({'Library':lib} if lib else {}))
def make(typ,key,name='',parent=None):
    id=uid(typ+key)
    assert (typ,id) not in names,key
    names[typ,id]=name
    e=sub(doc,'Element',Type=typ,Id=id)
    if parent is not None: ref(parent,'Item',typ,id)
    if name: loc(e,'Name',name)
    return e
def loc(e,field,s):
    locale[e.get('Type')+'/'+field+'/'+('lib_'+owner+'_' if owner else '')+e.get('Id')]=s.replace('\n','<n/>')
labels={0:'00000005',1:'00000028',2:'00000002',3:'00000006',4:'00000007',5:'230146A6',6:'1C34099B',7:'00000031',8:'00000004',9:'00000011',10:'00000038',11:'00000017',12:'00000010',13:'00000016',90:'00000008',99:'00000009'}
labels.update({n:labels[r] for n,r in enumerate([4,4,6,6,5,4,10,10],14)})
labels.update({n:labels[r] for n,r in enumerate([11,1,8,7,6,11,4,10,2,10,7,7],22)})
def label(el,role):
    ref(el,'Label','Label',labels[role],'Ntve')
def comment(cat,key,body):
    sub(make('Comment',key,parent=cat),'Comment',body.strip())
def components(d):
    ismap=d==demo
    info=E.Element('DocInfo')
    sub(sub(info,'ModType'),'Value','Interface')
    dep=sub(info,'Dependencies')
    sub(dep,'Value','bnet:Void (Mod)/0.0/999,file:Mods/Void.SC2Mod')
    if ismap: sub(dep,'Value','file:Mods/UniversalMultiSave.SC2Mod')
    xml(d/'DocumentInfo',info)
    parts=E.Element('Components')
    if ismap: sub(parts,'Optimized')
    for t,v in [('gada','GameData'),('text','GameText'),('info','DocumentInfo'),('trig','Triggers')]+([('mapi','MapInfo'),('attr','Attributes'),('terr','t3Terrain.xml')] if ismap else []):
        if t=='text':
            for lang in ('enUS','ruRU'):
                sub(parts,'DataComponent',v,Type=t,Locale=lang)
                folder=d/(lang+'.SC2Data')/'LocalizedData'
                write(folder/'TriggerStrings.txt',''.join(f'{k}={v}\n' for k,v in sorted(locale.items())))
                write(folder/'GameStrings.txt','DocInfo/Name='+title+(' • Test' if ismap else '')+'\nDocInfo/DescShort=Cooperative mission checkpoints\n')
        else: sub(parts,'DataComponent',v,Type=t)
    if not ismap:
        sub(parts,'DataComponent','UI/Layout/DescIndex.SC2Layout',Type='uiui')
        layout=d/'Base.SC2Data/UI/Layout'
        index=E.Element('Desc')
        sub(index,'Include',path='UI/Layout/UMS.SC2Layout')
        xml(layout/'DescIndex.SC2Layout',index)
        write(layout/'UMS.SC2Layout',(base/'UMS.SC2Layout').read_text('utf-8-sig'))
    xml(d/'ComponentList.SC2Components',parts)
    xml(d/'Triggers',tree)
begin(True)
cats={}
for s in ('00. README — Getting started','01. Main','02. Settings','03. Players','04. Units','05. Decorations','06. Environment','07. Variables','08. Timers','09. Multiplayer','10. Interface','11. Events','12. Conditions','13. Functions','14. Abilities & Charges','15. Missiles','16. Production & Research','17. Objectives','18. Fog of War','19. Object References','20. Custom Interface','21. Diagnostics','22. Trigger Registry','23. Sequences','24. Waits','25. Scenario Values','26. Mission Phases','27. Once Events','28. AI Waves (optional)','29. Scenes','30. Random Streams','31. Scenario Log','32. Local Values','33. Array Values','90. Internal','99. Examples'):
    cats[int(s[:2])]=make('Category',s[:2],s,root)
for role,cat in cats.items(): label(cat,role)
for i,section in enumerate((base/'README.md').read_text(encoding='utf-8').split('\n## ')[1:]):
    head,body=section.split('\n',1)
    folder=make('Category','read'+str(i),head,cats[0])
    label(folder,[0,1,1,1,10,11,9,5,7,2,99][i])
    comment(folder,'doc'+str(i),body)
generator=make('Category','python','12. Variable generator • Python 3',cats[0])
label(generator,7)
comment(generator,'usage', '''The mod alone saves the world and registered state.
For globals and supported trigger waits use scenario_bind.py --expanded.
Run it on a clean components folder with one load_UMS action.
Check the TSV report before testing the copy.
The embedded fallback below covers variables only.
Copy the following Python comment including indentation into autostate.py.
Export your current map script from the Trigger Editor.
Run this command in the same folder.
python autostate.py MapScript.galaxy AutoState.galaxy
Inspect AutoState.tsv for skipped fields and temporary integer handles.
Paste AutoState.galaxy into a map-level Custom Script definition.
Call UMS_AutoBind() once at map initialization after load_UMS.
Regenerate after changing map variables. Bump the map version if needed.
This generator handles supported GUI globals and numeric array sizes.
It does not scan arbitrary libraries or infer player remapping for arrays.
The standalone KSP example uses no adapter. This tool is optional.''')
comment(generator,'pythonSource','# UMS generator - autostate.py\n'+(base/'autostate.py').read_text('utf8'))
events=['Ready','BeforeSave','Saved','BeforeLoad','WorldRestored','Loaded','Error','Exit']
notes=['Map bank opened','Capture custom values','BankSave requested','Stop mission logic before the restore','Reconnect variables and object references','Resume mission logic','Read UMS_GetLastError','Finish the game after the exit vote']
events+=['ScenarioRestoreStarted', 'TriggerStatesRestored', 'VariablesRestored', 'MissionPhaseRestored', 'SequencesRestored', 'AIRestoreRequested', 'SceneRestoreRequested', 'ScenarioRestored']
notes+=['Start scenario recovery', 'Registered trigger flags restored', 'Read managed values', 'Read phase and choices', 'Inspect restored sequences', 'Reconnect map AI', 'Prepare scene callbacks', 'Resume after the world is visible']
sources={k:(base/(k+'.galaxy')).read_text(encoding='utf-8') for k in ('Core','Automatic','Combat','Advanced','Registry','Fog','Presentation','Report','Values','Scenario','Scheduler','Director','World','Bank','Interface')}
sources['Events']='\n'.join('void UMS_On%s(trigger t) { ums_hook(t,%d); }'%(s,i) for i,s in enumerate(events))
code='\n'.join(sources.values())
hints={'ShowDiagnostics':(10,'Report automatic capture and live map limitations'),'EndSession':(1,'End the mission for active human players'),'BindBatch':(4,'Register up to 64 space-separated placement IDs on Ready'),
'MissileCount':(4,'Return the number of captured missiles during WorldRestored'),
'MissileType':(4,'Read a missile type using a one-based index during WorldRestored'),
'MissileCaster':(4,'Find the restored caster if it still exists'),
'MissileOwner':(4,'Get the remapped owner of a captured missile'),
'MissileEffect':(4,'Read the original launch effect'),
'MissilePosition':(4,'Read the captured position'),
'MissileGoal':(4,'Read the destination point if available'),
'ReplayMissiles':(4,'Relaunch an approved point effect once in WorldRestored'),

'Placed':(4,'Resolve a placed unit after a restore'),
'BindPlaced':(4,'Register an editor unit ID after opening the map'),
'OPEN':(1,'Open the map bank after preloading the required player slots'),
'Close':(1,'Release the bank and interface'),
'SaveStageWithDescription':(1,'Save or autosave the team with a short note shown in Details'),
'SaveStage':(1,'Capture all players and supported objects at this checkpoint'),
'LoadStage':(1,'Load a checkpoint directly by number'),
'ShowLoadMenu':(1,'Open the checkpoint browser before defeat. Choose whether to allow exit and cancellation'),
'HideLoadMenu':(1,'Dismiss the checkpoint browser and pending vote'),
'SetPlayerPolicy':(9,'Choose strict (0), allow replacements (1) or confirm replacements (2)'),
'SetVotingMode':(9,'Choose leader (0), majority (1) or unanimous (2)'),
'SetSavingAllowed':(2,'Enable or disable checkpoint creation'),
'GetMappedPlayer':(3,'Resolve a saved slot to the active player'),
'RegisterTimer':(8,'Register a one-shot game timer'),
'RegisterObjective':(6,'Register a mission objective'),
'SetDecoration':(5,'Register a doodad and set its visibility'),
'RegisterCooldown':(4,'Register a cooldown link for all units'),
'DeleteStage':(2,'Delete this checkpoint from connected player banks'),
'DeleteMapSaves':(2,'Delete compatible checkpoints for this map'),
'IsOpen':(12,'Check whether the bank is open'), 'HasStage':(12,'Check whether this stage appears in the browser'),
'IsSaving':(12,'Check whether capture is in progress'), 'IsLoading':(12,'Check whether a restore is in progress'),
'GetMissionTime':(8,'Mission seconds since initialization or the last restored checkpoint'),
'SetMissionTime':(8,'Set the UMS clock in seconds without changing the engine clock'),
'ResetMissionTime':(8,'Restart the UMS mission clock from zero'),
'SetLoadingOverlay':(10,'Register a persistent dialog for hiding during load. Unregister it before destruction'),
'GetCurrentStage':(13,'Get the last stage saved or loaded'),
'GetMapName':(13,'Read the mission title'), 'GetLastError':(13,'Get the most recent error'),
'GetSaveCount':(13,'Count compatible stages'),
}
hints.update(SetRestoreMode=(2,'Choose Safe (0), Balanced (1) or Extended (2)'),AllowLaunch=(15,'Allow this single launch effect in Extended mode'),AllowProduction=(16,'Allow this ability in Extended mode'),GetAbilityMatches=(14,'Count verified ability states after restore'))
for h in list(hints):
    if 'Missile' in h:hints[h]=(15,hints[h][1])
hints['RegisterCooldown']=(14,hints['RegisterCooldown'][1])
hints['ShowDiagnostics']=(21,hints['ShowDiagnostics'][1])
hints.update(GetObjectId=(19,'Keep this session ID before the unit dies'),GetObjectById=(19,'Resolve a session ID to a live unit'),ResolveUnit=(19,'Resolve a still valid handle after load'),WasRecreated=(19,'Test the latest rebuild of this session ID'),RegisterTimerEx=(8,'Track a running timer with known period and clock'),RegisterTimerWindow=(8,'Use the same key as the registered timer'),GetObjective=(17,'Read the current objective ID'),CreateObjective=(17,'Create a UMS managed goal'),DestroyObjective=(17,'Remove a managed goal and keep its registration'))
hints['RegisterObjective']=(17,hints['RegisterObjective'][1])
hints.update(SetFogTracking=(18,'Track visible cells from initialization'),SetFogResolution=(18,'Reset sampled history with a cell size of 2 to 16'),RegisterDialog=(20,'Track a live dialog or pass zero before destruction'),RegisterControl=(20,'Track a live control or pass zero before destruction'),SetDecorationAnimation=(5,'Play and track one animation token on a registered doodad'),SetDecorationScale=(5,'Set and track uniform scale on a registered doodad'),SetDecorationTint=(5,'Set and track RGB tint on a registered doodad'))
hints['ShowRestoreReport']=(21,'Show the last restore report to the team')
hints.update({'GetScenarioLog': (31, 'Read journal entries starting at 1 for the newest event'), 'SetInt': (25, 'Set Int for the current mission checkpoint'), 'GetInt': (25, 'Get Int for the current mission checkpoint'), 'SetLocalInt': (32, 'Set Local Int for the current mission checkpoint'), 'GetLocalInt': (32, 'Get Local Int for the current mission checkpoint'), 'SetArrayInt': (33, 'Set Array Int for the current mission checkpoint'), 'GetArrayInt': (33, 'Get Array Int for the current mission checkpoint'), 'SetBool': (25, 'Set Bool for the current mission checkpoint'), 'GetBool': (25, 'Get Bool for the current mission checkpoint'), 'SetLocalBool': (32, 'Set Local Bool for the current mission checkpoint'), 'GetLocalBool': (32, 'Get Local Bool for the current mission checkpoint'), 'SetArrayBool': (33, 'Set Array Bool for the current mission checkpoint'), 'GetArrayBool': (33, 'Get Array Bool for the current mission checkpoint'), 'SetReal': (25, 'Set Real for the current mission checkpoint'), 'GetReal': (25, 'Get Real for the current mission checkpoint'), 'SetLocalReal': (32, 'Set Local Real for the current mission checkpoint'), 'GetLocalReal': (32, 'Get Local Real for the current mission checkpoint'), 'SetArrayReal': (33, 'Set Array Real for the current mission checkpoint'), 'GetArrayReal': (33, 'Get Array Real for the current mission checkpoint'), 'SetString': (25, 'Set String for the current mission checkpoint'), 'GetString': (25, 'Get String for the current mission checkpoint'), 'SetLocalString': (32, 'Set Local String for the current mission checkpoint'), 'GetLocalString': (32, 'Get Local String for the current mission checkpoint'), 'SetArrayString': (33, 'Set Array String for the current mission checkpoint'), 'GetArrayString': (33, 'Get Array String for the current mission checkpoint'), 'SetText': (25, 'Set Text for the current mission checkpoint'), 'GetText': (25, 'Get Text for the current mission checkpoint'), 'SetLocalText': (32, 'Set Local Text for the current mission checkpoint'), 'GetLocalText': (32, 'Get Local Text for the current mission checkpoint'), 'SetArrayText': (33, 'Set Array Text for the current mission checkpoint'), 'GetArrayText': (33, 'Get Array Text for the current mission checkpoint'), 'SetUnit': (25, 'Set Unit for the current mission checkpoint'), 'GetUnit': (25, 'Get Unit for the current mission checkpoint'), 'SetLocalUnit': (32, 'Set Local Unit for the current mission checkpoint'), 'GetLocalUnit': (32, 'Get Local Unit for the current mission checkpoint'), 'SetArrayUnit': (33, 'Set Array Unit for the current mission checkpoint'), 'GetArrayUnit': (33, 'Get Array Unit for the current mission checkpoint'), 'SetPoint': (25, 'Set Point for the current mission checkpoint'), 'GetPoint': (25, 'Get Point for the current mission checkpoint'), 'SetLocalPoint': (32, 'Set Local Point for the current mission checkpoint'), 'GetLocalPoint': (32, 'Get Local Point for the current mission checkpoint'), 'SetArrayPoint': (33, 'Set Array Point for the current mission checkpoint'), 'GetArrayPoint': (33, 'Get Array Point for the current mission checkpoint'), 'SetGroup': (25, 'Set Group for the current mission checkpoint'), 'GetGroup': (25, 'Get Group for the current mission checkpoint'), 'SetLocalGroup': (32, 'Set Local Group for the current mission checkpoint'), 'GetLocalGroup': (32, 'Get Local Group for the current mission checkpoint'), 'SetArrayGroup': (33, 'Set Array Group for the current mission checkpoint'), 'GetArrayGroup': (33, 'Get Array Group for the current mission checkpoint'), 'SetPlayerGroup': (25, 'Set Player Group for the current mission checkpoint'), 'GetPlayerGroup': (25, 'Get Player Group for the current mission checkpoint'), 'SetLocalPlayerGroup': (32, 'Set Local Player Group for the current mission checkpoint'), 'GetLocalPlayerGroup': (32, 'Get Local Player Group for the current mission checkpoint'), 'SetArrayPlayerGroup': (33, 'Set Array Player Group for the current mission checkpoint'), 'GetArrayPlayerGroup': (33, 'Get Array Player Group for the current mission checkpoint'), 'SetMissionPhase': (26, 'Set Mission Phase for the current mission checkpoint'), 'GetMissionPhase': (26, 'Get Mission Phase for the current mission checkpoint'), 'IsPhase': (26, 'Is Phase for the current mission checkpoint'), 'CompletePhase': (26, 'Complete Phase for the current mission checkpoint'), 'IsPhaseCompleted': (26, 'Is Phase Completed for the current mission checkpoint'), 'SetChoice': (26, 'Set Choice for the current mission checkpoint'), 'GetChoice': (26, 'Get Choice for the current mission checkpoint'), 'SetEventCompleted': (27, 'Set Event Completed for the current mission checkpoint'), 'GetEventState': (27, 'Read event state 0 unused, 1 running, 2 complete or 3 interrupted'), 'IsEventCompleted': (27, 'Is Event Completed for the current mission checkpoint'), 'RunOnce': (27, 'Claim a key before dispatch to prevent repeated rewards'), 'SetRandomSeed': (30, 'Set Random Seed for the current mission checkpoint'), 'RandomStreamInt': (30, 'Random Stream Int for the current mission checkpoint'), 'RandomInt': (30, 'Random Int for the current mission checkpoint'), 'RandomReal': (30, 'Random Real for the current mission checkpoint'), 'RandomBool': (30, 'Roll a percentage from 0 to 100'), 'RegisterTrigger': (22, 'Track a stable trigger key and restore its enabled flag'), 'GetTrigger': (22, 'Get Trigger for the current mission checkpoint'), 'TriggerWasExecuted': (22, 'Trigger Was Executed for the current mission checkpoint'), 'TriggerWasEnabled': (22, 'Trigger Was Enabled for the current mission checkpoint'), 'TriggerWasRunning': (22, 'Trigger Was Running for the current mission checkpoint'), 'GetTriggerExecutionCount': (22, 'Get Trigger Execution Count for the current mission checkpoint'), 'GetTriggerActiveCount': (22, 'Get Trigger Active Count for the current mission checkpoint'), 'CreateSequence': (23, 'Create Sequence for the current mission checkpoint'), 'AddAction': (23, 'Append a short trigger action without native waits'), 'AddWait': (24, 'Append a resumable game-time delay in seconds'), 'GetCurrentInstance': (23, 'Read the instance ID inside a managed action'), 'GetSequenceInstance': (23, 'Get Sequence Instance for the current mission checkpoint'), 'StartSequence': (23, 'Start an independent instance with its own local values'), 'PauseSequence': (23, 'Pause Sequence for the current mission checkpoint'), 'ResumeSequence': (23, 'Resume Sequence for the current mission checkpoint'), 'StopSequence': (23, 'Stop Sequence for the current mission checkpoint'), 'ResetSequence': (23, 'Reset Sequence for the current mission checkpoint'), 'GetSequenceStep': (23, 'Get Sequence Step for the current mission checkpoint'), 'GetSequenceRemaining': (23, 'Get Sequence Remaining for the current mission checkpoint'), 'IsSequenceRunning': (23, 'Is Sequence Running for the current mission checkpoint'), 'RegisterAIWave': (28, 'Register AIWave for the current mission checkpoint'), 'SetAIWaveGroup': (28, 'Set AIWave Group for the current mission checkpoint'), 'SetAIWaveTarget': (28, 'Set AIWave Target for the current mission checkpoint'), 'AddAIWaypoint': (28, 'Add AIWaypoint for the current mission checkpoint'), 'SetAIWaveDelay': (28, 'Set AIWave Delay for the current mission checkpoint'), 'StartAIWave': (28, 'Start AIWave for the current mission checkpoint'), 'RegisterScene': (29, 'Register Scene for the current mission checkpoint'), 'SetSceneRestoreMode': (29, 'Choose 0 restart, 1 continue a managed sequence or 2 skip to completion'), 'SetSceneFinishTrigger': (22, 'Set Scene Finish Trigger for the current mission checkpoint'), 'GetSceneTime': (29, 'Get Scene Time for the current mission checkpoint'), 'StartScene': (29, 'Start Scene for the current mission checkpoint'), 'CompleteScene': (29, 'Complete Scene for the current mission checkpoint')})
for i,s in enumerate(events): hints['On'+s]=(11,notes[i])
for suffix,desc in zip(('Int','Bool','Real','Point','String','Unit','Group'),('an integer','a boolean','a real number','a point','a string','a unit reference','a unit group')):
    hints['Save'+suffix]=(7,'Save '+desc+' in BeforeSave')
    hints['Load'+suffix]=(7,'Read '+desc+' in WorldRestored')
comment(cats[10],'ui','Open the browser from Main. UMS.SC2Layout defines the UI. Handle Exit after a team vote.')
internal={'ums_retryFlights': 'Retry approved launch effects only once per saved missile.', 'ums_links': 'Cache ability cost links by player and ability.', 'ums_costs': 'Transfer cooldown and charge data for this unit.', 'ums_queue': 'Encode production commands in slot order.', 'ums_factory': 'Check whether a command belongs to a supported production ability.', 'ums_factorySave': 'Record production queues and construction progress.', 'ums_factoryLoad': 'Keep matching queues and rebuild supported differences.', 'ums_jobsLoad': 'Restore production before resetting player resources.', 'ums_sessionKey': 'Isolate transient data from previous sessions.', 'ums_spawnSite': 'Build an origin key for a placed unit.', 'ums_origins': 'Mark ambiguous placements before matching any objects.', 'ums_remember': 'Associate a live handle with its original placement.', 'ums_existing': 'Find a compatible survivor before creating a replacement.', 'ums_table': 'Transfer supported public table entries while excluding private UMS keys.', 'ums_view': 'Transfer camera targets and selections by player slot.', 'ums_slot': 'Build the private menu index key.', 'ums_at': 'Return the checkpoint number at a catalog position.', 'ums_header': 'Reject sections belonging to another map or schema.', 'ums_catalog': 'Merge compatible player banks in descending checkpoint order.', 'ums_best': 'Choose the newest available copy outside the exclusion mask.', 'ums_valid': 'Check snapshot limits and checksum before changing the world.', 'ums_choose': 'Try alternate player copies when verification fails.', 'ums_match': 'Map saved participants to active slots according to team policy.', 'ums_copy': 'Copy a verified section while preserving localized text.', 'ums_capture': 'Write a complete temporary snapshot before committing any stage.', 'ums_flights': 'Collect accessible projectile information.', 'ums_captureFlights': 'Capture airborne objects while unit references are indexed.', 'ums_shot': 'Read a serialized missile by index.', 'ums_openFlights': 'Prepare saved missile records for recovery.', 'ums_saveCombat': 'Capture accessible combat state and effects.', 'ums_restoreCombat': 'Apply combat state after units exist.', 'ums_step': 'Update progress and yield for rendering.', 'ums_finishScreen': 'Restore visibility and release the pause held by UMS.', 'ums_clearBrowsers': 'Close private browsers before a shared operation.', 'ums_hold': 'Preserve pause state while capturing or replacing the world.', 'ums_hook': 'Attach an event handler to the selected UMS event.', 'ums_fire': 'Execute enabled subscribers in registration order.', 'ums_msg': 'Show a message to the participants.', 'ums_fail': 'Record and announce a failure to error handlers.', 'ums_human': 'Test whether a slot is an active human participant.', 'ums_roster': 'Rebuild the participant group and select its leader.', 'ums_num': 'Encode a signed integer.', 'ums_fix': 'Encode a real number with fixed precision.', 'ums_pos': 'Encode the horizontal coordinates of a point.', 'ums_number': 'Read a decimal integer with an empty value fallback.', 'ums_real': 'Read a real number with an empty value fallback.', 'ums_i': 'Decode one integer column of a packed record.', 'ums_f': 'Decode one real column of a packed record.', 'ums_pt': 'Read adjacent coordinates as a map point.', 'ums_bit': 'Encode a boolean as a single digit.', 'ums_id': 'Validate the length and characters of a persistent key.', 'ums_prefix': 'Separate map IDs and snapshot generations.', 'ums_section': 'Build the section name for one checkpoint.', 'ums_get': 'Read a field from the current bank section.', 'ums_int': 'Decode an integer from the current section.', 'ums_put': 'Store a field in the current snapshot.', 'ums_packUnit': 'Replace repeated unit type names with dictionary indices.', 'ums_record': 'Expand the unit type dictionary when reading a record.', 'ums_hash': 'Compute a bounded hash of a serialized string.', 'ums_sum': 'Combine record hashes independently of bank iteration order.', 'ums_uid': 'Convert a unit handle to its snapshot index.', 'ums_ref': 'Resolve a snapshot index after object creation.', 'ums_waveIndex': 'Look up a registered attack wave by stable key.', 'ums_sendWave': 'Order surviving troops without recreating the army.', 'ums_sceneIndex': 'Look up a registered scene by stable key.', 'ums_directIO': 'Transfer wave deadlines and scene progress by name.', 'ums_releaseDirectors': 'Resume only saved active scenes and idle wave survivors.', 'ums_scheduleTick': 'Advance game-time waits while no snapshot is in progress.', 'ums_discoverTrigger': 'Deduplicate trigger handles found in the global table.', 'ums_initScenario': 'Start one synchronized scenario clock.', 'ums_closeScenario': 'Invalidate outstanding callbacks and release scenario state.', 'ums_grid': 'Initialize exploration tracking for the playable area.', 'ums_tick': 'Sample a bounded portion of the visibility grid.', 'ums_fogIO': 'Transfer sampled exploration masks by player.', 'ums_caption': 'Set localized text for the requested viewers.', 'ums_host': 'Create a dialog container with explicit layering.', 'ums_panel': 'Attach a named layout panel to its host.', 'ums_ui': 'Bind the menu and report controls from SC2Layout.', 'ums_maskHud': 'Hide and restore the HUD without losing previous visibility.', 'ums_endStep': 'Finish the current progress transition.', 'ums_two': 'Pad short clock fields to two digits.', 'ums_clock': 'Format mission seconds as hours minutes and seconds.', 'ums_row': "Resolve a list row using the viewing player's sort order.", 'ums_select': 'Show details for the selected checkpoint and update permissions.', 'ums_draw': 'Rebuild a player-specific checkpoint list and select its first entry.', 'ums_installMenu': 'Claim a free F10 slot without replacing map commands.', 'ums_closeBrowser': "Close one player's private checkpoint window.", 'ums_onMenu': 'Open the checkpoint browser for the F10 caller.', 'ums_fadeIn': 'Fade the background behind the shared menu.', 'ums_rebuild': 'Restore world objects before resolving scenario references.', 'ums_apply': 'Create a recovery snapshot and attempt the selected checkpoint.', 'ums_decide': 'Finish the current team vote and apply its outcome.', 'ums_vote': 'Count each eligible participant once.', 'ums_request': 'Check permissions and request a load or exit.', 'ums_onClick': 'Dispatch menu commands after checking the caller and current state.', 'ums_onLeave': 'Refresh participant and vote state when a player leaves.', 'ums_panelIO': 'Transfer supported dialog properties.', 'ums_controlIO': 'Transfer supported control state by player.', 'ums_decorIO': 'Apply registered decoration changes in order.', 'ums_observe': 'Track ownership and journal unit events outside restoration.', 'ums_relink': 'Reconnect the original object ID to the restored handle.', 'ums_matchKey': 'Find an existing registration by category and key.', 'ums_expire': 'Restore the repeating period after the first partial interval.', 'ums_timeIO': 'Transfer timer duration and remaining time.', 'ums_goalIO': 'Transfer accessible mission objective properties.', 'ums_stopWatch': 'Detach observers and clear session references.', 'ums_rowText': 'Format a measured count without inventing unknown totals.', 'ums_measure': 'Verify restored objects and record report counters.', 'ums_showReport': 'Render the selected diagnostics page for one player.', 'ums_setNumber': 'Write private integer state without colliding with user keys.', 'ums_readNumber': 'Read a private counter or return zero.', 'ums_setWord': 'Store a named scenario choice or phase.', 'ums_readWord': 'Return a named scenario string or an empty value.', 'ums_next': 'Advance one deterministic stream using bounded integer arithmetic.', 'ums_trIndex': 'Find a tracked trigger by its stable key.', 'ums_triggerIO': 'Match trigger names and restore enabled flags without replaying threads.', 'ums_sample': 'Sample a small rotating subset of observed changes.', 'ums_definition': 'Look up a sequence by stable key.', 'ums_addStep': 'Append an action or delay and update the definition signature.', 'ums_changeSequence': 'Change the state of all instances of this sequence.', 'ums_advance': 'Move the cursor before dispatch to avoid replay during a nested save.', 'ums_sequenceIO': 'Store the next step and remaining delay for each live instance.', 'ums_noteEvent': 'Append a timestamped entry to the bounded journal.', 'ums_logIO': 'Transfer the most recent journal entries in chronological order.', 'ums_field': 'Reserve a managed key once and enforce the value limit.', 'ums_clearFields': 'Remove values created after the selected snapshot.', 'ums_mask': 'Pack a player group into a slot bit mask.', 'ums_fromMask': 'Remap saved slots while rebuilding a player group.', 'ums_fieldsIO': 'Restore typed values after object handles become available.', 'ums_register': 'Reserve a stable key in the object registry.', 'ums_extra': 'Transfer optional registered objects and timer bindings.', 'ums_players': 'Transfer resources alliances and technology for mapped slots.', 'ums_world': 'Collect accessible units for the snapshot.', 'ums_append': 'Assign an index and track cargo or inventory membership.', 'ums_appendGroup': 'Index the members of a unit group.', 'ums_index': 'Build the reference table before serializing units.', 'ums_unindex': 'Release temporary snapshot indices.', 'ums_stat': 'Read the requested unit statistic.', 'ums_writeUnit': 'Record one unit and its relationships.', 'ums_site': 'Build the object matching key from owner type and position.', 'ums_keepStructures': 'Preserve compatible structures before replacing units.', 'ums_spawn': 'Match a survivor or create a missing object.', 'ums_restoreUnit': 'Apply saved attributes to the resolved unit.'}
hints['RegisterDialogBuilder']=(20,'Bind a short rebuild trigger that recreates and registers missing dialogs and controls before properties are applied')
internal['ums_rebuildDialogs']='Rebuild visible missing windows with their registered map callback.'
info={}
examples={'description':'The landing zone is secure.','registered':True,'seconds':90.0,'dialogId':1,'ids':'101 102','index':1,'effectId':'MyLaunchEffect','mapId':'MyMap','title':'Defense','version':1,'stage':2,'allowExit':True,'allowCancel':False,'mode':1,'flag':True,'key':'Wave','slot':1,'visible':True}
def literal(v): return json.dumps(v,ensure_ascii=False)
for ret,fn,args in re.findall(r'^(\w+) (UMS_\w+)\(([^)]*)\)',code,re.M):
    name=fn[4:]
    category,hint=hints[name]
    ev=name.startswith('On')
    params=[] if ev else [tuple(x.strip().split()) for x in args.split(',') if x]
    f=make('FunctionDef',fn,fn,cats[category])
    sub(f,'Identifier',fn)
    label(f,category)
    sub(f,'FlagEvent' if ev else 'FlagAction' if ret=='void' else 'FlagCall')
    sub(f,'FlagNative')
    if ret!='void': sub(sub(f,'ReturnType'),'Type',Value=ret)
    info[fn]=(f.get('Id'),[])
    ex=[]
    for typ,k in params:
        p=make('ParamDef',fn+k,k)
        sub(p,'Identifier',k)
        sub(sub(p,'ParameterType'),'Type',Value=typ)
        ref(f,'Parameter','ParamDef',p.get('Id'))
        info[fn][1].append((p.get('Id'),typ))
        v=examples.get(k,{'int':2,'bool':True,'string':'Example','fixed':1.0}.get(typ))
        ex.append(literal(v) if v is not None else k)
        if v is not None:
            d=make('Param',fn+k+'default')
            ref(p,'Default','Param',d.get('Id'))
            sub(d,'Value',str(v).lower() if typ=='bool' else str(v))
            sub(d,'ValueType',Type=typ)
    loc(f,'Hint',hint+'. '+fn+'('+', '.join(ex)+')')
    loc(f,'Grammar',fn+'('+', '.join('~'+k+'~' for typ,k in params)+')')
assert set('UMS_'+n for n in hints)==set(info)
def call(tr,role,idx,fn,values=()):
    key=tr.get('Id')+role+str(idx)
    c=make('FunctionCall',key)
    ref(tr,role,'FunctionCall',c.get('Id'))
    if fn=='script':
        ref(c,'FunctionDef','FunctionDef','00000123','Ntve')
        sub(c,'ScriptCode','\n'+values[0]+'\n')
        return
    if fn in info:
        fid,params=info[fn]
        lib='' if fn.startswith('KSPU_') else L
    else:
        lib='Ntve'
        fid,params={'init':('00000120',[]),'chat':('00000121',[('00000191','preset'),('00000192','string'),('00000193','preset')]),'preload':('7D278C76',[('437A2BAF','string'),('6B3940B7','int')])}[fn]
    ref(c,'FunctionDef','FunctionDef',fid,lib)
    assert len(params)==len(values)
    for i,((pid,typ),val) in enumerate(zip(params,values)):
        p=make('Param',key+str(i))
        ref(c,'Parameter','Param',p.get('Id'))
        ref(p,'ParameterDef','ParamDef',pid,lib)
        if typ=='preset': ref(p,'Preset','PresetValue',val,'Ntve')
        else:
            if isinstance(val,tuple):
                ref(p,'Parameter','ParamDef',val[0]); continue
            if val!=None: sub(p,'Value',str(val).lower() if typ=='bool' else str(val))
            sub(p,'ValueType',Type=typ)
def trig(name,event,actions):
    e=make('Trigger',name,name,cats[99] if owner else root)
    label(e,{'init':9,'-loss':10,'-menu':10,'-hide':5,'UMS_OnBeforeSave':7,'UMS_OnExit':11}.get(event,1))
    if owner: sub(e,'Disabled')
    if event.startswith('-'): call(e,'Event',0,'chat',('2999701E',event,'00000073'))
    else: call(e,'Event',0,event)
    for i,(fn,*args) in enumerate(actions): call(e,'Action',i,fn,args)
from slots import BANK_NAME, PLAYER_SLOTS, register_banks
pre=[('preload',BANK_NAME,p) for p in PLAYER_SLOTS]
helper=make('FunctionDef','preloadAll','UMS — Preload player banks',cats[90])
sub(helper,'Identifier','PreloadPlayerBanks')
label(helper,90)
sub(helper,'FlagAction')
sub(helper,'FlagHidden')
info['preloadAll']=(helper.get('Id'),[])
loc(helper,'Grammar','Preload UMS banks for every supported player slot')
loc(helper,'Hint','SC2 requires literal bank names and slot numbers before the session starts.')
for i,(fn,*args) in enumerate(pre): call(helper,'FunctionCall',i,fn,args)
# Preloading is a compiler macro. Keep literal slots in one editable GUI function.
load=make('FunctionDef','load_UMS','load_UMS',cats[1])
sub(load,'Identifier','LoadUMS')
label(load,1)
sub(load,'FlagAction')
lp=[]
for name,typ in [('mapId','string'),('title','string'),('version','int')]:
    p=make('ParamDef','load_UMS'+name,name)
    sub(p,'Identifier',name)
    sub(sub(p,'ParameterType'),'Type',Value=typ)
    ref(load,'Parameter','ParamDef',p.get('Id'))
    lp.append((p.get('Id'),typ))
info['load_UMS']=(load.get('Id'),lp)
loc(load,'Grammar','load_UMS(~mapId~, ~title~, ~version~)')
loc(load,'Hint','Open this map for all active human players. No slot setup required.')
call(load,'FunctionCall',0,'preloadAll')
call(load,'FunctionCall',1,'UMS_OPEN',[(id,) for id,t in lp])
trig('Example — Initialization','init',[('load_UMS','MyMap','My mission',1)])
trig('Example — Save Stage','-save',[('UMS_SaveStageWithDescription',2,'Base secured','Prepare the base for the next attack.')])
trig('Example — Load Stage','-load',[('UMS_LoadStage',2)])
trig('Example — Defeat','-loss',[('UMS_ShowLoadMenu',True,False)])
trig('Example — Custom Variables','UMS_OnBeforeSave',[('UMS_SaveInt','Wave',3),('UMS_SaveBool','BossDead',True)])
trig('Example — Decorations','-hide',[('UMS_SetDecoration','Gate',None,False)])
trig('Example - Ability cooldown','-cooldown',[('UMS_RegisterCooldown','StimPack')])
trig('Example - Missile approval','-launch',[('UMS_AllowLaunch','MyLaunchEffect')])
trig('Example - Production approval','-production',[('UMS_AllowProduction','MyTrain')])
trig('Example - Reference','UMS_OnBeforeSave',[('UMS_SaveUnit','Hero',None)])
trig('Example - Register objective','-goal',[('UMS_RegisterObjective','MainBase',1)])
trig('Example - Recurring timer','-timer',[('UMS_RegisterTimerEx','Wave',None,True,60.0,0)])
trig('Example - Fog history','-fog',[('UMS_SetFogResolution',4),('UMS_SetFogTracking',True)])
trig('Example - Track HUD','-hud',[('UMS_RegisterDialog','MissionHUD',1),('UMS_RegisterControl','Progress',2)])
trig('Example - Restore report','-report',[('UMS_ShowRestoreReport',)])
trig('Example - Scenario','-phase',[('UMS_SetMissionPhase','Defense'),('UMS_SetInt','Wave',1),('UMS_SetRandomSeed',47)])
trig('Example - Sequence','-sequence',[('UMS_CreateSequence','Intro'),('UMS_AddWait','Intro',6.0),('UMS_AddAction','Intro',None),('UMS_StartSequence','Intro')])
trig('Example - Trigger and reward','-reward',[('UMS_RegisterTrigger','Prize',None),('UMS_RunOnce','Prize',None)])
trig('Example - Waves','-wave',[('UMS_RegisterAIWave','Raid',5),('UMS_SetAIWaveGroup','Raid',None),('UMS_SetAIWaveDelay','Raid',10.0)])
trig('Example - Scene','-scene',[('UMS_RegisterScene','Arrival',None),('UMS_SetSceneRestoreMode','Arrival',0),('UMS_StartScene','Arrival')])
comment(cats[99],'warning','Enable the copied triggers. Choose a doodad in Decorations. Replace chat commands with mission events.')
from gui import convert
convert(globals())
components(mod)
export=E.Element('TriggerData')
sub(export,'Name',title)
for el in doc:
    clone=deepcopy(el)
    if el.tag=='Element':
        name=names[el.get('Type'),el.get('Id')]
        nm=E.Element('Name')
        nm.text=name
        clone.insert(0,nm)
        for field in ('Hint','Grammar'):
            val=locale.get(el.get('Type')+'/'+field+'/lib_'+L+'_'+el.get('Id'))
            if val: sub(clone,field,val)
    for item in clone.iter():
        if item.get('Library')==L: del item.attrib['Library']
    export.append(clone)
xml(base/'UniversalMultiSave.SC2Lib',export)
prefix='lib'+L
code+='\nvoid libA55E0401_gf_LoadUMS(string mapId,string title,int version) { UMS_OPEN(mapId,title,version); }\n'
write(mod/'Base.SC2Data'/('Lib'+L+'_h.galaxy'),'include "TriggerLibs/natives"\n')
# Only package code that passed the native GUI compiler and the expression audit.
import os,subprocess,sys
if os.getenv('UMS_GENERATED'):
    generated=Path(os.environ['UMS_GENERATED'])
    subprocess.run([sys.executable,str(base/'compare.py'),str(generated)],check=True,cwd=base)
    write(mod/'Base.SC2Data'/('Lib'+L+'.galaxy'),generated.read_text('utf-8-sig'))
else:
    print('Trigger sources only. Compile library:A55E0401 and set UMS_GENERATED before packing.')

begin(False)
banklist=E.Element('BankList')
register_banks(banklist)
xml(demo/'BankList.xml',banklist)
setup="""// Set up the army and camera for each active player.
void DemoArmy(bool first) {
    int p=1;
    int q;
    point pos;
    while (p<c_maxPlayers) {
        if (PlayerStatus(p)==c_playerStatusActive && PlayerType(p)==c_playerTypeUser) {
            pos=Point(14+9*((p-1)%5),18+12*((p-1)/5));
            if (first) {
                CameraPan(p,pos,0.0,0.0,0.0,false);
                q=1;
                while (q<c_maxPlayers) {
                    if (q!=p && PlayerStatus(q)==c_playerStatusActive && PlayerType(q)==c_playerTypeUser) { PlayerSetAlliance(p,c_allianceIdPassive,q,true); PlayerSetAlliance(p,c_allianceIdVision,q,true); }
                    q+=1;
                }
            }
            UnitCreate(3,"Marine",0,p,pos,270.0);
            PlayerModifyPropertyInt(p,c_playerPropMinerals,c_playerPropOperAdd,100);
        }
        p+=1;
    }
}
// Run a single reward after the saved delay.
bool DemoReward(bool testConds,bool runActions) {
    if (runActions) {
        DemoArmy(false);
        UMS_SetMissionPhase("Defense");
        UMS_CompleteScene("Briefing");
        UMS_SetInt("Roll",UMS_RandomStreamInt("Raid",1,100));
        UIDisplayMessage(PlayerGroupAll(),c_messageAreaSubtitle,StringToText("Defense roll "+IntToString(UMS_GetInt("Roll"))));
    }
    return true;
}
// Use a claim key so reentrant calls cannot grant the same reward twice.
bool DemoStep(bool testConds,bool runActions) {
    if (runActions) { UMS_RunOnce("Prize",UMS_GetTrigger("Reward")); }
    return true;
}
// Only the unfinished briefing will play again.
bool DemoScene(bool testConds,bool runActions) {
    if (runActions) { UIDisplayMessage(PlayerGroupAll(),c_messageAreaSubtitle,StringToText("Briefing. Save now to test the pending delay.")); }
    return true;
}
// Define all callbacks before opening any checkpoint.
void DemoScenario() {
    UMS_RegisterTrigger("Reward",TriggerCreate("DemoReward"));
    UMS_RegisterScene("Briefing",TriggerCreate("DemoScene"));
    UMS_CreateSequence("Raid");
    UMS_AddWait("Raid",30.0);
    UMS_AddAction("Raid",TriggerCreate("DemoStep"));
    UMS_SetMissionPhase("Landing");
    UMS_SetRandomSeed(47);
}
// End the demo after a successful exit vote.
void DemoExit() {
    int p=1;
    while (p<c_maxPlayers) {
        if (PlayerStatus(p)==c_playerStatusActive && PlayerType(p)==c_playerTypeUser) { GameOver(p,c_gameOverDefeat,true,true); }
        p+=1;
    }
}
// List the demo chat commands.
void DemoHelp() {
    UIDisplayMessage(PlayerGroupAll(),c_messageAreaSubtitle,StringToText("UMS • -scenario  -s1  -add  -s2  -menu  -loss  -load"));
}
"""
sub(make('CustomScript','demo','Demo army',root),'ScriptCode','\n'+setup)
script='include "TriggerLibs/NativeLib"\ninclude "Lib'+L+'"\n'+setup
init=''
cases=[
('Start','init',[('load_UMS','UMS_Demo','UMS testing grounds',1),('script','DemoArmy(true); DemoScenario(); DemoHelp();')]),
('Scenario','-scenario',[('UMS_StartScene','Briefing'),('UMS_StartSequence','Raid')]),
('First','-s1',[('UMS_SaveStageWithDescription',1,'First landing','The initial landing party')]),
('More','-add',[('script','DemoArmy(false);')]),
('Second','-s2',[('UMS_SaveStageWithDescription',2,'Reinforcements arrive','New troops have arrived')]),
('Menu','-menu',[('UMS_ShowLoadMenu',True,True)]),
('Defeat','-loss',[('UMS_ShowLoadMenu',True,False)]),
('Restore','-load',[('UMS_LoadStage',1)]),
('Exit','UMS_OnExit',[('script','DemoExit();')]),
('SaveWave','UMS_OnBeforeSave',[('UMS_SaveInt','DemoMinerals',100)]),
('Loaded','UMS_OnLoaded',[('script','DemoHelp();')])]
for name,ev,acts in cases:
    trig(name,ev,acts)
    fn='Demo'+name+'Trigger'
    script+='bool '+fn+'(bool testConds,bool runActions) {\n    if (!runActions) { return true; }\n'
    for action,*args in acts:
        if action=='preload': continue
        if action=='load_UMS': action='libA55E0401_gf_LoadUMS'
        script+='    '+(args[0] if action=='script' else action+'('+','.join(map(literal,args))+');')+'\n'
    script+='    return true;\n}\n'
    init+='    t=TriggerCreate("'+fn+'");\n'
    if ev.startswith('-'): init+='    TriggerAddEventChatMessage(t,c_playerAny,"'+ev+'",true);\n'
    elif ev=='init': init+='    TriggerAddEventMapInit(t);\n'
    else: init+='    '+ev+'(t);\n'
script+='void InitMap() {\n    trigger t;\n    '+prefix+'_InitLib();\n'+init+'}\n'
write(demo/'MapScript.galaxy',script)
components(demo)
print('UMS:',len(info)-1,'public functions,',len(cases),'demo triggers')


# Служебные версии из пустого документа того же редактора.
for key in ('GameText','GameData','Triggers','DocumentInfo'):
    f=key+'.version'
    (mod/f).write_bytes((demo/f).read_bytes())
for d in (mod,demo):
    for lang in ('ruRU','enUS'):
        (d/(lang+'.SC2Data')/'GameText.version').write_bytes((d/'GameText.version').read_bytes())


