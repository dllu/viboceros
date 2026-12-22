"""Windowless remembered ArcBlend settings and shared getter/history regressions."""
from .check_arc_blend_getters import ROOT, commands as prior_commands
PROOF = ROOT / 'docs/arc-blend-preferences-proof'

def commands():
    yield 'fmt', ['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'preferences-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','arc_blend_preferences','--','--nocapture']
        yield 'preferences-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::arc_blend_preferences','--','--nocapture']
    for name,command in prior_commands():
        if name=='fmt':continue
        if name=='python':command=[*command,'tools.rhino_oracle.test_arc_blend_preferences']
        yield name,command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
