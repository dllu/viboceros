"""Windowless point-grid input checks and shared command regressions."""
from .check_srf_pt import ROOT
PROOF=ROOT/'docs/point-grid-input-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'command-unit',['cargo','test','-p','viboceros-command','--lib','point_grid','--','--nocapture']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'commands-'+mode,['cargo','test','-p','viboceros-command',*features,
            *sum((['--test',n] for n in ['srf_pt','plane_surface','plane_surface_native','plane_completion','subd_box_native','subd_plane_native']),[]),'--','--nocapture']
        for name,pattern in [('ui','app::tests::surface_point_grid'),('corners','app::tests::srf_pt'),('plane','app::tests::plane_')]:
            yield name+'-'+mode,['cargo','test','--bin','viboceros',*features,pattern,'--','--nocapture']
    yield 'subd-native',['cargo','test','--bin','viboceros','--features','native-smlib','subd_primitives','--','--nocapture']
    yield 'clippy-portable',['cargo','clippy','--workspace','--all-targets','--','-D','warnings']
    yield 'clippy-all-features',['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings']
    yield 'python',['python3','-m','unittest',*('tools.rhino_oracle.test_'+n for n in ['point_grid_input','srf_pt','srf_pt_followup','plane_surface','plane_completion','rectangle','structural_sdk','client','subd_box','subd_plane'])]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
