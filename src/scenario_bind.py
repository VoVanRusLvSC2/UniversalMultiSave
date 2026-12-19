"""Create optional scenario hooks from exported Galaxy. The input file stays unchanged."""
import argparse
import hashlib
from pathlib import Path
import re
from autostate import generate


def symbol(value):
    """Allow a Galaxy variable path with literal indices, never arbitrary expressions."""
    if not re.fullmatch(r'gv_\w+(?:\.\w+|\[\d+\])*', value, re.ASCII):
        raise argparse.ArgumentTypeError('Expected gv_Name or gv_Record.lv_Field[0]')
    return value


def bind(source, destination, dialogs, controls):
    """Write GUI value handlers, a review report and deterministic trigger registrations."""
    review = destination.with_suffix('.tsv')
    paths = [p.resolve() for p in (source, destination, review)]
    if len(set(paths)) != 3:
        raise ValueError('Choose distinct input, output and report paths.')
    code = source.read_text(encoding='utf-8-sig')
    if 'void UMS_BindScenario(' in code:
        raise ValueError('Export your map without a previously generated adapter.')
    triggers = sorted(set(re.findall(r'^trigger\s+(gt_\w+)\s*;', code, re.M)))
    triggers = [name for name in triggers if not name.lower().startswith('gt_ums')]
    if len(triggers)>512 or len(dialogs)+len(controls)>256:
        raise ValueError('Registry capacity exceeded. Narrow the export or use manual bindings.')
    for field in dialogs + controls:
        if not re.search(r'\b'+re.escape(field.split('.')[0].split('[')[0])+r'\b',code):
            raise ValueError('Missing root field for '+field)
    if re.search(r'^\w+(?:\[\d+\])*\s+gv_\w+', code, re.M):
        base = generate(code,review)
    else:
        base = ''
        review.write_text('Mode\tType\tField\n',encoding='utf-8-sig')
    lines = [base, '// Register only live UI handles supplied explicitly by the map author.',
             'void UMS_RebindWindows() {']
    with review.open('a',encoding='utf8') as report:
        for kind, fields in [('Dialog', dialogs), ('Control', controls)]:
            for field in fields:
                key = 'Widget_'+hashlib.sha256(field.encode()).hexdigest()[:16]
                lines.append(f'    UMS_Register{kind}("{key}",{field});')
                report.write(f'Binding\t{kind}\t{field}\n')
        lines += ['}', '// Call once after load_UMS and after trigger initialization.',
                  'void UMS_BindScenario() {']
        if base:
            lines.append('    UMS_AutoBind();')
        for trigger in triggers:
            key = 'Trigger_'+hashlib.sha256(trigger.encode()).hexdigest()[:16]
            lines.append(f'    UMS_RegisterTrigger("{key}",{trigger});')
            report.write(f'Binding\tTrigger\t{trigger}\n')
        lines += ['    UMS_RebindWindows();', '}']
    destination.write_text('\n'.join(lines)+'\n',encoding='utf8')


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('source',type=Path)
    parser.add_argument('destination',type=Path)
    parser.add_argument('--dialog',action='append',type=symbol,default=[])
    parser.add_argument('--control',action='append',type=symbol,default=[])
    args = parser.parse_args()
    bind(args.source,args.destination,args.dialog,args.control)
