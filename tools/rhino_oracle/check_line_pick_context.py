"""Windowless Projected curve-pick qualification and shared getter regressions."""
from .check_line_tangent_rays import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-pick-context-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'projection-geometry',['cargo','test','-p','viboceros-geometry','--test','curve_projected_point','--','--nocapture']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'pick-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_pick_context','--','--nocapture']
        yield 'pick-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::line_pick_context','--','--nocapture']
        yield 'pick-viewport-'+mode,['cargo','test','--bin','viboceros',*features,'viewport::edge_point','--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_pick_context']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
