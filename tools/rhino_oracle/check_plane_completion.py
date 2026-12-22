"""Run windowless Plane completion and shared-getter regression checks."""
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROOF = ROOT / 'docs/plane-completion-proof'

def commands():
    yield 'fmt', ['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features = [] if mode == 'portable' else ['--features','native-smlib']
        yield 'commands-'+mode, ['cargo','test','-p','viboceros-command',*features,
            *sum((['--test',name] for name in ['plane_surface','plane_surface_native','plane_completion','subd_plane_native','subd_box_native']),[]),'--','--nocapture']
        for kind, pattern in [('ui','app::tests::plane_'),('rectangle','rectangle'),('subd','subd_primitives'),('surface-flow','surface_flow')]:
            yield kind+'-'+mode, ['cargo','test','-p','viboceros',*features,'--bin','viboceros',pattern,'--','--nocapture']
    yield 'rectangle-input', ['cargo','test','-p','viboceros-command','--lib','rectangle']
    yield 'clippy-portable', ['cargo','clippy','--workspace','--all-targets','--','-D','warnings']
    yield 'clippy-all-features', ['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings']
    yield 'python', ['python3','-m','unittest',*('tools.rhino_oracle.test_'+name for name in ['plane_completion','plane_surface','rectangle','structural_sdk','client','surface_interpolate_plane','project_plane','subd_plane'])]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
