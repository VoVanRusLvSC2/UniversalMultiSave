"""Cross-check parked dialog ownership against the executable replay path."""
from ..compiler.dialogs import guarded_recipe, retirement
from ..compiler.parked_windows import compact, worker_index, worker_proof
from ..presentation import binding_key
from ..templates import galaxy


def inventory(rows, entries, occupied):
    records = [r.split("\t") for r in rows if r.startswith("ParkedWindow50\t")]
    claims = [r.split("\t")[2] for r in rows if r.startswith("Supported\tDialog\t")
              and "\tParked startup window." in r]
    owners = set(claims)
    if (len(records) != len(owners) or len(claims) != len(owners)
            or any(len(r) != 8 or r[1] != "Dialog" for r in records)
            or {r[2] for r in records} != owners or owners & occupied
            or not owners <= {r[2] for r in entries}):
        raise ValueError("Invalid parked window inventory")
    return records, owners


def verify(records, rows, words, ends, packed, phases, packed_script):
    if not records:
        if "UMSF50_ParkedLife" in words:
            raise ValueError("Unreported parked window")
        return
    if (packed.count(compact(galaxy("ParkedLife50"))) != 1
            or words.count("UMSF50_ParkedLife") != len(records)+1):
        raise ValueError("Damaged parked window validator")
    index = worker_index(words, ends, packed) if packed_script else None
    for _, _, field, trigger, callback, owner, step, ctor in records:
        key = binding_key(field, "Dialog")
        lines, evidence = [], []
        retirement(lines, evidence, {field: []}, {}, set())
        recipe = guarded_recipe(ctor+";"+field+"=DialogLastCreated();", key)
        startup = f"Supported\ttrigger\t{trigger}\tSingle startup binding {callback}, TriggerAddEventMapInit."
        if (not step.isdecimal() or not owner.isdecimal() or not field.isidentifier()
                or rows.count(evidence[0]) != 1 or packed.count(compact(lines[0])) != 1
                or packed.count(f"voidUMSX_UI{key}(){{{compact(recipe)}}}") != 1
                or sum(r.startswith(startup) for r in rows) != 1):
            raise ValueError("Invalid parked window constructor "+field)
        prefix = f'k="{key}";'
        checks = {
            "UMS_AutoSave": prefix+f'UMS_SaveBool(k+"Live",{field}>0);'
                f'if({field}<=0){{UMS_SaveInt(k+"Life",1);}}else{{UMS_SaveInt(k+"Life",2);}}',
            "UMS_AutoCheckFields": f'if(!UMSF50_ParkedLife("{key}")){{returnfalse;}}',
            "UMS_AutoPrepareFields": prefix+f'if(UMS_LoadBool(k+"Live")&&{field}<=0){{UMSX_UI{key}();}}'
                f'elseif(!UMS_LoadBool(k+"Live")&&UMS_LoadInt(k+"Life")==1&&{field}>0){{UMSX_Retire{key}();}}',
            "UMS_AutoRestore": prefix+f'if(!UMSF50_BuilderSurface(k,{field},false)){{return;}}'
                f'if(!UMS_LoadBool(k+"Live")&&{field}!=c_invalidDialogId){{'
                'DataTableSetString(true,"UMS.VerifyError","Future parked window "+k);return;}',
        }
        for phase, guard in checks.items():
            if phases.get(phase, "").count(guard) != 1:
                raise ValueError(f"Missing parked window {field} in {phase}")
        if packed_script and worker_proof(index, trigger, step, field, ctor) != owner:
            raise ValueError("Changed parked worker "+field)
