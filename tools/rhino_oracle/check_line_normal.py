"""Windowless Line Normal qualification and shared getter regressions."""
from .check_line_reference import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-normal-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'normal-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_normal','--','--nocapture']
        yield 'normal-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::line_normal','--','--nocapture']
        yield 'move-normal-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::transform_copy','--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_normal']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
