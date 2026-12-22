"""Windowless corner-surface qualification and shared-surface regressions."""
from pathlib import Path

ROOT=Path(__file__).resolve().parents[2]
PROOF=ROOT/'docs/srf-pt-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'geometry',['cargo','test','-p','viboceros-geometry','--lib','brep::rectangular_surface','--','--nocapture']
    yield 'creation',['cargo','test','-p','viboceros-command','--lib','tests::surfaces::creation','--','--nocapture']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'commands-'+mode,['cargo','test','-p','viboceros-command',*features,
            *sum((['--test',n] for n in ['srf_pt','plane_surface','plane_surface_native','plane_completion','subd_box_native','subd_plane_native']),[]),'--','--nocapture']
        for kind,pattern in [('ui','app::tests::srf_pt'),('plane','app::tests::plane_'),('face-input','face_edge_input'),('primitive-prompts','interface::primitive_prompts'),('subd','subd_primitives'),('surface-flow','surface_flow')]:
            yield kind+'-'+mode,['cargo','test','-p','viboceros',*features,'--bin','viboceros',pattern,'--','--nocapture']
    yield 'clippy-portable',['cargo','clippy','--workspace','--all-targets','--','-D','warnings']
    yield 'clippy-all-features',['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings']
    yield 'python',['python3','-m','unittest',*('tools.rhino_oracle.test_'+n for n in ['srf_pt','plane_surface','plane_completion','rectangle','structural_sdk','client','subd_box','subd_plane'])]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
