"""Qualify remote corner admission without replacing the historical proof."""
from .check_srf_pt import ROOT,commands as original_commands

PROOF=ROOT/'docs/srf-pt-followup-proof'

def commands():
    # The fix changes triangle admission, not the shared surface constructor.
    retained={'fmt','creation','commands-portable','commands-native','ui-portable','ui-native',
        'subd-native','clippy-portable','clippy-all-features','python'}
    for name,command in original_commands():
        if name not in retained:continue
        if name=='python':command=[*command,'tools.rhino_oracle.test_srf_pt_followup']
        yield name,command


def main():
    from .run_checks import run_checks
    run_checks(PROOF, commands())


if __name__ == "__main__":
    main()
