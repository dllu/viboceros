"""Windowless temporary ArcBlend sources and inherited command regressions."""
from .check_arc_blend_sources import ROOT,commands as prior_commands
PROOF=ROOT/'docs/arc-blend-subcurves-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'subcurves-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','arc_blend_subcurves','--','--nocapture']
        yield 'subcurves-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::arc_blend_subcurves','--','--nocapture']
    for name,command in prior_commands():
        if name=='fmt':continue
        if name=='python':command=[*command,'tools.rhino_oracle.test_arc_blend_subcurves']
        yield name,command
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'shared-preview-'+mode,['cargo','test','--bin','viboceros',*features,'app::subcurve_preview::tests','--','--nocapture']


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
