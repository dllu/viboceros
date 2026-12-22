"""Higher-order curve blending and inherited windowless regressions."""
from .check_blend_curve import ROOT,commands as prior_commands
PROOF=ROOT/'docs/blend-curve-high-proof'

def commands():
    yield 'fourth-derivatives',['cargo','test','-p','viboceros-geometry','--lib','fourth','--','--nocapture']
    yield 'mixed-orders-portable',['cargo','test','-p','viboceros-geometry','--test','endpoint_orders','--','--nocapture']
    yield 'mixed-orders-native',['cargo','test','-p','viboceros-smlib','--features','native','--test','endpoint_orders','--','--nocapture']
    for name,command in prior_commands():
        if name=='python':command=[*command,'tools.rhino_oracle.test_blend_curve_high']
        yield name,command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
