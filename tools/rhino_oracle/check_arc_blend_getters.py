"""Windowless ArcBlend nested-getter checks and shared getter/history regressions."""
from .check_arc_blend_radius_general import ROOT, commands as prior_commands

PROOF = ROOT / 'docs/arc-blend-getters-proof'

def commands():
    yield 'fmt', ['cargo', 'fmt', '--all', '--', '--check']
    for mode in ['portable', 'native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'getter-command-'+mode, ['cargo','test','-p','viboceros-command',*features,'--test','arc_blend_radius_getters','--','--nocapture']
        yield 'getter-ui-'+mode, ['cargo','test','--bin','viboceros',*features,'app::tests::arc_blend_radius_getters','--','--nocapture']
    for name, command in prior_commands():
        if name == 'fmt':
            continue
        if name == 'python':
            command = [*command, 'tools.rhino_oracle.test_arc_blend_getters']
        yield name, command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
