"""Mill the inner shoulder with a polar array of rolled 24-degree clearance tools."""

import argparse
from math import cos, hypot, radians, sin
from pathlib import Path

from .the_part import bell, edges, pattern, pilots, save_checked, turn


def cutter(model):
    """Reserve the round-nosed pilot web, then roll its three roots together."""
    model.run("UseExtrusions Polysurface", "Tolerance Absolute=0.00002")
    floor, throat = 54.6715728753, 80.4285728753
    profile = [(44, floor), (75.757, floor), (50, throat), (50, 84), (44, 84)]
    core = turn(model, profile, start=-30, sweep=24)
    rim, = [e for e in edges(model, core) if all(abs(p[2]-throat) < 1e-7 for p in e.points)]
    model.fillet_edges(6, rim)

    def point(x, y):
        a = radians(-18)
        return x*cos(a) - y*sin(a), x*sin(a) + y*cos(a), 52

    sketch, = model.command("Polyline", point(60, -8), "Mode=Arc", "ThroughPoint",
                            point(52, 0), point(60, 8), "Mode=Line", point(90, 8),
                            point(90, -8), "Close").added
    keep, = model.command("ExtrudeCrv", (0, 0, 0), (0, 0, 33), select=[sketch],
                          options={"Solid": True, "SplitAtTangents": True, "DeleteInput": True}).added
    core, = model.boolean_difference(core, keep).added

    # Select by the conical support and the two arc-to-line junctions.
    roots = [e for e in edges(model, core)
             if all(abs(hypot(x, y) + z - (50 + throat)) < 1e-4 for x, y, z in e.points)
             and any(abs(hypot(x, y) - hypot(60, 8)) < 1e-4 for x, y, z in e.points)]
    if len(roots) != 3:
        raise RuntimeError("Expected two straight flanks and one round nose on the cone")
    model.fillet_edges(3, *roots)
    return core


def build(model, tool=None):
    model.run("UseExtrusions Polysurface", "Tolerance Absolute=0.00002")
    # Keep the revolution seam on the boundary between neighboring pitches.
    blank = bell(model, 117.44387, web_stock=True, start=-30)
    if tool:
        core, = model.import_file(tool).added
    else:
        core = cutter(model)
    body, = model.boolean_difference(blank, *pattern(model, [core], 15), *pilots(model)).added
    return body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    group = parser.add_mutually_exclusive_group()
    group.add_argument("--tool-only", action="store_true", help="build one clearance tool")
    group.add_argument("--tool", type=Path, help="reuse a 3DM clearance tool")
    args = parser.parse_args()
    if args.tool and args.tool.resolve() == args.output.resolve():
        parser.error("choose a different output file for the cut stock")
    save_checked(args.output, cutter if args.tool_only else lambda m: build(m, args.tool))


if __name__ == "__main__":
    main()
