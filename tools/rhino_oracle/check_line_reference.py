"""Windowless Line reference qualification and shared getter regressions."""
from .check_line_construction import ROOT,commands as prior_commands
PROOF=ROOT/'docs/line-reference-proof'
def commands():
    yield 'fmt',['cargo','fmt','--all','--','--check']
    for mode in ['portable','native']:
        features=[] if mode=='portable' else ['--features','native-smlib']
        yield 'reference-command-'+mode,['cargo','test','-p','viboceros-command',*features,'--test','line_reference','--','--nocapture']
        for name,pattern in [('reference-ui','app::tests::line_reference'),('arc-extension','app::tests::arc_extension')]:
            yield name+'-'+mode,['cargo','test','--bin','viboceros',*features,pattern,'--','--nocapture']
    for name,cmd in prior_commands():
        if name=='fmt':continue
        if name=='python':cmd=[*cmd,'tools.rhino_oracle.test_line_reference']
        yield name,cmd


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
