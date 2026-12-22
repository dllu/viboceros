"""Windowless BlendCrv endpoint trim/join checks and affected regressions."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROOF = ROOT / 'docs/blend-curve-empty-proof'

def commands():
    suites = ['blend_curve','blend_curve_points','blend_curve_portions',
              'blend_curve_symmetry','blend_curve_edges','blend_curve_surface_high',
              'blend_curve_alt','blend_curve_controls','blend_curve_closed']
    for mode in ['portable','native']:
        features = [] if mode == 'portable' else ['--features','native-smlib']
        yield 'empty-command-'+mode, ['cargo','test','-p','viboceros-command',*features,'--test','blend_curve_empty','--','--nocapture']
        yield 'blend-regressions-'+mode, ['cargo','test','-p','viboceros-command',*features,*[arg for suite in suites for arg in ['--test',suite]],'--','--nocapture']
        yield 'empty-ui-'+mode, ['cargo','test','--bin','viboceros',*features,'app::tests::blend_curve','--','--nocapture']
        yield 'tolerance-library-'+mode, ['cargo','test','-p','viboceros-command',*features,'--lib','model_tolerance::tests']
        yield 'clippy-'+mode, ['cargo','clippy','--workspace','--all-targets',*features,'--','-D','warnings']
    yield 'fmt', ['cargo','fmt','--all','--check']
    yield 'python', ['python3','-m','unittest',*['tools.rhino_oracle.test_'+name for name in ['structural_sdk','client','blend_curve','blend_curve_points','blend_curve_portions','blend_curve_closed','blend_curve_empty']]]
    yield 'subd-command-native', ['cargo','test','-p','viboceros-command','--features','native-smlib','--test','subd_box_native','--test','subd_plane_native','--','--nocapture']
    yield 'subd-ui-native', ['cargo','test','--bin','viboceros','--features','native-smlib','subd_primitives','--','--nocapture']
    yield 'python-subd', ['python3','-m','unittest','tools.rhino_oracle.test_subd_box','tools.rhino_oracle.test_subd_plane']


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
