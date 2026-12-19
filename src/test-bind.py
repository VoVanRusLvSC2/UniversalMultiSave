"""Check the optional generator with a small exported map fixture."""
from pathlib import Path
from tempfile import TemporaryDirectory
from scenario_bind import bind, symbol

with TemporaryDirectory() as tmp:
    folder=Path(tmp)
    src=folder/'MapScript.galaxy'
    dst=folder/'Bindings.galaxy'
    fixture='''int gv_wave;
int gv_panel = c_invalidDialogId;
int gv_button = c_invalidDialogControlId;
trigger gt_Selection;
trigger gt_UMSInitialize;
'''
    src.write_text(fixture)
    bind(src,dst,[symbol('gv_panel')],[symbol('gv_button')])
    script=dst.read_text()
    assert script.count('UMS_RegisterTrigger(')==1
    assert 'gt_Selection' in script and 'gt_UMSInitialize' not in script
    assert 'UMS_RegisterDialog(' in script and 'UMS_RegisterControl(' in script
    assert 'gv_wave=UMS_LoadInt' in script
    assert 'gv_button=UMS_LoadInt' not in script
    assert src.read_text()==fixture
    try:
        bind(src,src,[],[])
    except ValueError:
        pass
    else:
        raise AssertionError('The source must never be replaced.')
    second=folder/'Second.galaxy'
    second.write_text(fixture.replace('gv_wave','gv_changed'))
    bind(src,dst,[],[],second)
    assert 'gv_wave' not in dst.read_text()
    assert 'Unstable' in dst.with_suffix('.tsv').read_text(encoding='utf-8-sig')
    print('PASS scenario binding and source preservation')
