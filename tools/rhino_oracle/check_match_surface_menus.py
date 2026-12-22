"""Check owned MatchSrf enum choices in portable and SMLib builds without windows."""
from .match_surface_menu_evidence import ROOT,PROOF


def commands():
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::match_surface','--','--nocapture']
        yield 'clippy-'+mode,['cargo','clippy','--workspace','--all-targets',*features,'--','-D','warnings']
    yield 'fmt',['cargo','fmt','--all','--check']
    yield 'subd-command-native',['cargo','test','-p','viboceros-command','--features','native-smlib','--test','subd_box_native','--test','subd_plane_native','--','--nocapture']
    yield 'subd-ui-native',['cargo','test','--bin','viboceros','--features','native-smlib','subd_primitives','--','--nocapture']
    yield 'python-subd',['python3','-m','unittest','tools.rhino_oracle.test_subd_box','tools.rhino_oracle.test_subd_plane']
    yield 'python',['python3','-m','unittest',*['tools.rhino_oracle.test_'+name for name in ['match_surface_menus','match_surface_command','match_surface_command_record','surface_match_record','structural_sdk','client']]]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
