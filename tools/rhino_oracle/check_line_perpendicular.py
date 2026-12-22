"""Windowless Line Perpendicular qualification and shared getter regressions."""
from .check_line_normal import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-perpendicular-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'perpendicular-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_perpendicular','--','--nocapture']
        yield 'perpendicular-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::line_perpendicular','--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_perpendicular']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
