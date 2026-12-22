"""Windowless ArcBlend general-radius checks and shared getter/history regressions."""
from .check_arc_blend_radius import ROOT, commands as prior_commands

PROOF = ROOT / 'docs/arc-blend-radius-general-proof'

def commands():
    yield 'fmt', ['cargo', 'fmt', '--all', '--', '--check']
    yield 'radius-search-sdk', ['cargo','test','-p','viboceros-geometry','--lib','arc_blend::radius::tests','--','--nocapture']
    for mode in ['portable', 'native']:
        features = [] if mode == 'portable' else ['--features', 'native-smlib']
        yield 'general-command-' + mode, ['cargo', 'test', '-p', 'viboceros-command', *features, '--test', 'arc_blend_radius_general', '--', '--nocapture']
        yield 'general-ui-' + mode, ['cargo', 'test', '--bin', 'viboceros', *features, 'app::tests::arc_blend_radius_general', '--', '--nocapture']
    for name, command in prior_commands():
        if name == 'fmt':
            continue
        if name == 'python':
            command = [*command, 'tools.rhino_oracle.test_arc_blend_radius_general']
        yield name, command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
