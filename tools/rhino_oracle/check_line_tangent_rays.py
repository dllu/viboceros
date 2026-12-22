"""Windowless Line Tangent viewing-ray qualification and shared getter regressions."""
from .check_line_tangent_boundary import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-tangent-rays-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'tangent-rays-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_tangent_rays','--','--nocapture']
        yield 'tangent-rays-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::line_tangent_rays','--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_tangent_rays']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
