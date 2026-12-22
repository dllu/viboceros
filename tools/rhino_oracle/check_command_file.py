"""Run command-file qualification and shared regressions without desktop windows."""
from .check_srf_pt import ROOT
PROOF=ROOT/'docs/command-file-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'history',['cargo','test','-p','viboceros-document','--lib']
    yield 'macro',['cargo','test','-p','viboceros-command','--lib','command_macro']
    for name,pattern in [('cuts','curve_cut::tests'),('closure','tests::curves::closure'),('two-views','curve_two_views::tests')]:
        yield name,['cargo','test','-p','viboceros-command','--lib',pattern]
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'commands-'+mode,['cargo','test','-p','viboceros-command',*features,
            *sum((['--test',n] for n in ['srf_pt','plane_surface','plane_surface_native','plane_completion','subd_box_native','subd_plane_native']),[]),'--','--nocapture']
        for name,pattern in [('ui','app::tests::command_file'),('grid','app::tests::surface_point_grid'),('corners','app::tests::srf_pt'),('plane','app::tests::plane_'),('polyline','invalid_polyline_close_preserves')]:
            yield name+'-'+mode,['cargo','test','--bin','viboceros',*features,pattern,'--','--nocapture']
    yield 'subd-native',['cargo','test','--bin','viboceros','--features','native-smlib','subd_primitives','--','--nocapture']
    yield 'clippy-portable',['cargo','clippy','--workspace','--all-targets','--','-D','warnings']
    yield 'clippy-all-features',['cargo','clippy','--workspace','--all-targets','--all-features','--','-D','warnings']
    yield 'python',['python3','-m','unittest',*('tools.rhino_oracle.test_'+n for n in ['command_file','point_grid_input','srf_pt','srf_pt_followup','plane_surface','plane_completion','rectangle','structural_sdk','client','subd_box','subd_plane'])]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
