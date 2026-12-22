"""Verify MatchSrf command and shared edge workflows without desktop windows."""
from .match_surface_command_evidence import ROOT,PROOF


def commands():
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'api-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','match_surface_command',
            '--test','match_surfaces','--test','merge_surfaces','--','--nocapture']
        yield 'ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::match_surface','--','--nocapture']
        yield 'edge-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::merge','--','--nocapture']
        yield 'split-ui-'+mode,['cargo','test','--bin','viboceros',*features,'app::tests::split_edge','--','--nocapture']
        yield 'clippy-'+mode,['cargo','clippy','--workspace','--all-targets',*features,'--','-D','warnings']
    yield 'fmt',['cargo','fmt','--all','--check']
    yield 'subd-command-native',['cargo','test','-p','viboceros-command','--features','native-smlib',
        '--test','subd_box_native','--test','subd_plane_native','--','--nocapture']
    yield 'subd-ui-native',['cargo','test','--bin','viboceros','--features','native-smlib','subd_primitives','--','--nocapture']
    yield 'python-subd',['python3','-m','unittest','tools.rhino_oracle.test_subd_box','tools.rhino_oracle.test_subd_plane']
    yield 'python',['python3','-m','unittest',*['tools.rhino_oracle.test_'+name for name in [
        'match_surface_command','surface_match','surface_match_record','merge_surfaces','merge_surface_command',
        'merge_surface_command_record','client','capture_family','structural_sdk']]]


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
