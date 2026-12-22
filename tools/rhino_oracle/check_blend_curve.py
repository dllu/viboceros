"""Windowless adjustable curve blending and inherited command regressions."""
from .check_arc_blend_subcurves import ROOT,commands as prior_commands
PROOF=ROOT/'docs/blend-curve-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'endpoint-jets',['cargo','test','-p','viboceros-geometry','--lib','curve_blend_pair','--','--nocapture']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'blend-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','blend_curve','--','--nocapture']
        yield 'blend-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::blend_curve','--','--nocapture']
        yield 'legacy-blend-'+mode,['cargo','test','-p','viboceros-oracle',*features,'--lib','blend_curve::tests','--','--nocapture']
    yield 'native-blend-interpolation',['cargo','test','-p','viboceros-smlib','--features','native','--test','curve_blend','--','--nocapture']
    for name,command in prior_commands():
        if name=='fmt':continue
        if name=='python':command=[*command,'tools.rhino_oracle.test_blend_curve']
        yield name,command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
