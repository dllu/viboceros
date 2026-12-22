"""Windowless curved ArcBlend contacts, numeric input and shared regressions."""
from .check_arc_blend_preferences import ROOT, commands as prior_commands
PROOF = ROOT / 'docs/arc-blend-sources-proof'

def commands():
    yield 'fmt', ['cargo','fmt','--all','--','--check']
    yield 'parameter-map',['cargo','test','-p','viboceros-geometry','curve_parameter_map','--','--nocapture']
    yield 'quantity-parser',['cargo','test','-p','viboceros-drafting','point_input','--','--nocapture']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'sources-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','arc_blend_sources','--','--nocapture']
        yield 'sources-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::arc_blend_sources','--','--nocapture']
    for name,command in prior_commands():
        if name=='fmt':continue
        if name=='python':command=[*command,'tools.rhino_oracle.test_arc_blend_sources']
        yield name,command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
