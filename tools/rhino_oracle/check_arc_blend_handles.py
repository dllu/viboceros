"""Windowless ArcBlend handle checks and shared getter/history regressions."""
from .check_arc_blend import ROOT, commands as prior_commands

PROOF = ROOT / 'docs/arc-blend-handles-proof'

def commands():
    yield 'fmt', ['cargo', 'fmt', '--all', '--', '--check']
    for mode in ['portable', 'native']:
        features = [] if mode == 'portable' else ['--features', 'native-smlib']
        yield 'handles-command-' + mode, ['cargo', 'test', '-p', 'viboceros-command', *features, '--test', 'arc_blend_handles', '--', '--nocapture']
        yield 'handles-ui-' + mode, ['cargo', 'test', '--bin', 'viboceros', *features, 'app::tests::arc_blend_handles', '--', '--nocapture']
    for name, command in prior_commands():
        if name == 'fmt':
            continue
        if name == 'python':
            command = [*command, 'tools.rhino_oracle.test_arc_blend_handles']
        yield name, command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
