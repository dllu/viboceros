"""Add the radial fins, bearing bosses and drilled passages to The Part's housing."""

import argparse
from math import cos, dist, hypot, radians, sin
from pathlib import Path

from .gussets import cutter as gusset_cutter
from .the_part import (
    band_cutters, bell, cage_cutters, cap, edges, flange, pattern, pilots,
    polar, save_checked, shoulder_windows,
)


def union(model, stock, additions, *, merge=True):
    body, = model.command("BooleanUnion", select=[stock, *additions],
                          options={"MergeCoplanarFaces": merge}).added
    return body


def fin(model, angle):
    """Turn one 1.04° web with an R32.5 outer meridian."""
    def arc(t):
        return 67 + 32.5*cos(radians(t)), 0, 25 + 32.5*sin(radians(t))

    profile, = model.command("Polyline", (86.4, 0, 25), arc(0), "Mode=Arc", "ThroughPoint",
                             arc(22.5), arc(45), "Mode=Line", (86.4, 0, 51.56), "Close").added
    options = {"StartAngle": angle - .52, "SplitAtTangents": True, "DeleteInput": True}
    wall, = model.command("Revolve", (0, 0, 0), (0, 0, 1), 1.04,
                          select=[profile], options=options).added
    return cap(model, wall)


def boss(model, inclined):
    """Turn the bearing seat and lay out its coaxial drill in one local frame."""
    if inclined:
        origin = 63.82606, -36.12125, 61.23089
        axis = polar(.65534, -30, .75533)
        normal = polar(1, 60, 0)
        profile = [(0, -1), (15, -1), (15, 7.398), (7.5, 14.898),
                   (7.5, 16.898), (6.5, 17.898), (0, 17.898)]
        start, radius, length = -18, 3, 38
    else:
        origin = 87.50134, .0546, 12.5
        axis = polar(1, -.118, 0)
        normal = 0, 0, 1
        profile = [(0, -2), (8, -2), (8, 11.29), (7, 12.3), (0, 12.3)]
        start, radius, length = -19, 2, 33
    axis = tuple(k / hypot(*axis) for k in axis)

    def station(r, z):
        return tuple(o + z*d + r*n for o, d, n in zip(origin, axis, normal))

    sketch, = model.command("Polyline", *(station(*p) for p in profile), "Enter").added
    seat, = model.command("Revolve", origin, station(0, 10), "FullCircle",
                          select=[sketch], options={"DeleteInput": True}).added
    if inclined:
        neck = station(7.5, 14.898)
        rim, = [e for e in edges(model, seat) if all(dist(p, neck) < 1e-6 for p in e.points)]
        model.fillet_edges(3, rim)
    drill, = model.command("Cylinder", station(0, start), radius, length,
                           options={"Axis": axis}).added
    return seat, drill


def machine(model, stock, *, inclined):
    seat, drill = boss(model, inclined)
    body = union(model, stock, pattern(model, [seat], 6))
    if inclined:
        webs = [fin(model, a) for a in (-26.35, -13.65, 13.65, 26.35)]
        # Preserve the boundaries of the radial webs on the seating plane.
        body = union(model, body, pattern(model, webs, 6), merge=False)
    tools = pattern(model, [drill], 6)
    if inclined:
        tools += pilots(model) + shoulder_windows(model)
    body, = model.boolean_difference(body, *tools).added
    return body


def build(model, *, gussets=False):
    model.run("UseExtrusions Polysurface", "Tolerance Absolute=0.00002")
    # The inner cuts meet on pitch boundaries. Align the seam with one of them.
    blank = bell(model, 117.44387, web_stock=gussets, start=-30 if gussets else 0)
    upper = machine(model, blank, inclined=True)
    base = machine(model, flange(model, True), inclined=False)
    stock = union(model, upper, [base])
    cutters = band_cutters(model, 6) + cage_cutters(model, 8)
    if gussets:
        cutters += pattern(model, [gusset_cutter(model)], 15)
    body, = model.boolean_difference(stock, *cutters).added
    return body


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    parser.add_argument("--gussets", action="store_true", help="machine the fifteen inner webs")
    args = parser.parse_args()
    save_checked(args.output, lambda m: build(m, gussets=args.gussets))


if __name__ == "__main__":
    main()
