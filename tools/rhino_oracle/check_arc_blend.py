"""Windowless ArcBlend checks and shared getter/history regressions."""
from .check_line_pick_context import ROOT, commands as prior_commands

PROOF = ROOT / 'docs/arc-blend-proof'

def commands():
    yield 'fmt', ['cargo', 'fmt', '--all', '--', '--check']
    yield 'arc-geometry', ['cargo', 'test', '-p', 'viboceros-geometry', '--test', 'arc_blend', '--', '--nocapture']
    for mode in ['portable', 'native']:
        features = [] if mode == 'portable' else ['--features', 'native-smlib']
        yield 'arc-command-' + mode, ['cargo', 'test', '-p', 'viboceros-command', *features, '--test', 'arc_blend', '--', '--nocapture']
        yield 'arc-ui-' + mode, ['cargo', 'test', '--bin', 'viboceros', *features, 'app::tests::arc_blend', '--', '--nocapture']
    for name, command in prior_commands():
        if name == 'fmt':
            continue
        if name == 'python':
            command = [*command, 'tools.rhino_oracle.test_arc_blend']
        yield name, command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
