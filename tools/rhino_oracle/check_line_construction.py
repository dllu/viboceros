"""Windowless Line construction qualification and shared getter regressions."""
from .check_lines import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-construction-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'line-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_construction','--','--nocapture']
        yield 'line-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::line_construction','--','--nocapture']
        yield 'primitive-input-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::primitive_input','--','--nocapture']
        yield 'rectangle-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::rectangle','--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_construction']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
