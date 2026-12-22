"""Windowless adjoining-line checks and affected getter regressions."""
from .check_command_file import ROOT,commands as prior_commands
PROOF=ROOT/'docs/lines-proof'

def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    yield 'registry',['cargo','test','-p','viboceros-command','--lib','tests::document::registry']
    yield 'history',['cargo','test','-p','viboceros-document','--lib']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'lines-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','lines','--','--nocapture']
        for name,pattern in [('lines-ui','app::tests::lines'),('points','app::tests::point'),('curves','app::tests::curve_input')]:
            yield name+'-'+mode,['cargo','test','--bin','viboceros',*features,pattern,'--','--nocapture']
    for name,cmd in prior_commands():
        if name not in {'fmt','history','macro','cuts','closure','two-views','python'}:yield name,cmd
    yield 'python',[*dict(prior_commands())['python'],'tools.rhino_oracle.test_lines']


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
