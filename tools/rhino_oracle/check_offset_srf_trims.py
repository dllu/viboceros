"""Windowless trimmed-offset qualification and affected regression checks."""
from .check_offset_srf_tolerance import ROOT, commands as tolerance_commands
PROOF = ROOT/'docs/offset-srf-trims-proof'

def commands():
    yield 'geometry', ['cargo','test','-p','viboceros-geometry','--lib']
    for name, command in tolerance_commands():
        if name == 'command-native':
            yield 'native-sheet-export',['cargo','test','-p','viboceros-smlib','--features','native','--test','sheets']
            yield 'trim-curvature-guard',['cargo','test','-p','viboceros-command','--features','native-smlib','--test','offset_surface_tolerance','trimmed_curvature_breaks','--','--nocapture']
            yield name,[*command,'--skip','trimmed_offsets']
            yield 'trim-command-native',[*command[:-2],'trimmed_offsets','--','--nocapture']
            continue
        if name == 'python':
            command = [*command, 'tools.rhino_oracle.test_offset_srf_trims']
        yield name, command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
