"""Command construction of The Part's cage, turned shoulder and scalloped flange.

Run from the repository root: python3 -m examples.the_part cage cage.3dm
All dimensions are in mm. A sector is useful for fast design iteration.
"""

import argparse
from math import acos, asin, cos, degrees, hypot, radians, sin, tan
from pathlib import Path

from viboceros import Session


def polar(radius, angle, z):
    return radius * cos(radians(angle)), radius * sin(radians(angle)), z


def edges(model, body):
    return [c for c in model.components(body) if c.kind == "brep_edge"]


def turned_stock(model, inner, outer, bottom, top, start, sweep):
    return turn(model, [(inner, bottom), (outer, bottom), (outer, top), (inner, top)], start, sweep)


def turn(model, meridian, start=0, sweep=360):
    profile, = model.command("Polyline", *((r, 0, z) for r, z in meridian), "Close").added
    body, = model.command("Revolve", (0, 0, 0), (0, 0, 1), "FullCircle" if sweep == 360 else sweep,
                          select=[profile], options={"StartAngle": start, "DeleteInput": True}).added
    return body if sweep == 360 else cap(model, body)


def cap(model, surface):
    result = model.command("Cap", select=[surface])
    body, = result.added or result.modified
    return body


def extrude(model, curve, height):
    tool, = model.command("ExtrudeCrv", (0, 0, 0), (0, 0, height), select=[curve],
                          options={"Solid": True, "DeleteInput": True}).added
    return tool


def pattern(model, tools, count):
    if count == 1:
        return tools
    copies = model.command("ArrayPolar", count, (0, 0, 0), 360, select=tools,
                           options={"Rotate": True, "ZOffset": 0}).added
    if len(copies) != (count - 1) * len(tools):
        raise RuntimeError("Incomplete polar pattern")
    return [*tools, *copies]


def relief(model):
    # Leave a 4 mm web between recessed bays. Round the inside rim and
    # the four adjoining edges together so SMLib makes the ball corners.
    inner, outer = 52, 61

    def arc(radius):
        a = 22.5 - degrees(asin(2 / radius))
        return [polar(radius, t, 84.5) for t in (-a, 0, a)]

    a, b, c = arc(inner)
    d, e, f = reversed(arc(outer))
    profile, = model.command("Polyline", a, "Mode=Arc", "ThroughPoint", b, c,
                             "Mode=Line", d, "Mode=Arc", "ThroughPoint", e, f,
                             "Mode=Line", "Close").added
    tool = extrude(model, profile, 32.92387)
    rim = [edge for edge in edges(model, tool)
           if any(abs(hypot(x, y) - inner) < 1e-5 for x, y, _ in edge.points)]
    if len(rim) != 8:
        raise RuntimeError("Expected eight connected relief edges")
    model.fillet_edges(3, *rim, corner="Ball")
    return tool


# Sharp triangle dimensions at the two draft stations. The radii are
# applied to the sketches, so both loft sections have corresponding seams.
END = [(46, 10.9263386224, 2.0062723055), (56, 13.3074047576, 2.0149796341)]
SIDE = [(46, 11.2093500271, -10.2559638252), (56, 11.0013176676, -12.4926209311)]


def round_sketch(model, radius, *curves):
    result = model.command("FilletCorners", radius, select=curves)
    if set(result.modified) != set(curves):
        raise RuntimeError(f"Failed to round all sketch corners at R{radius}")


def aperture(model, side, sign):
    angle = radians(sign * 15.09 if side else 0)
    sections = []
    for x, half, apex in SIDE if side else END:
        if side:
            corners = [(sign * 1.034, -half), (sign * 1.034, half), (sign * apex, 0)]
        else:
            corners = [(-half, sign * 12.961935), (half, sign * 12.961935), (0, sign * apex)]
        points = [(x*cos(angle) - y*sin(angle), x*sin(angle) + y*cos(angle), 100.961935 + z)
                  for y, z in corners]
        section, = model.command("Polyline", *points, "Close").added
        sections.append(section)
    round_sketch(model, 3, *sections)
    wall, = model.command("Loft", select=sections,
                          options={"Type": "Straight", "SplitAtTangents": True}).added
    tool = cap(model, wall)
    model.command("Delete", select=sections)
    return tool


def cage(model, full):
    count = 8 if full else 1
    body = turned_stock(model, 50, 55, 84.48, 117.44387, -22.5, 45 * count)
    body, = model.boolean_difference(body, *cage_cutters(model, count)).added
    return body


def cage_cutters(model, count):
    recesses = pattern(model, [relief(model)], count)
    tools = [aperture(model, side, sign) for side in (False, True) for sign in (1, -1)]
    for height in (89.73148, 112.19238):
        for angle in (-14.7145, 14.7145):
            drill, = model.command("Cylinder", polar(47, angle, height), 2.25, 10,
                                   options={"Axis": polar(1, angle, 0)}).added
            tools.append(drill)
    return recesses + pattern(model, tools, count)


def belt_slot(model):
    # Rounding the four radial edges of a wedge gives true cylindrical
    # corners, including the elliptical traces on both oblique ends.
    slope = tan(radians(8.75))
    outline = [(x, x*slope*sign, 9) for x, sign in [(61.5, -1), (105.5, -1),
                                                    (105.5, 1), (61.5, 1)]]
    curve, = model.command("Polyline", *outline, "Close").added
    tool = extrude(model, curve, 7)
    radial = [e for e in edges(model, tool) if abs(e.points[0][0] - e.points[1][0]) > 40]
    if len(radial) != 4:
        raise RuntimeError("Expected four radial slot edges")
    model.fillet_edges(3, *radial)
    return tool


def flange(model, full, inner=83.736):
    # Sharp profile of a 20-degree pitch with 45-degree flanks. Join
    # the R6 tip to the two root arcs before rounding the R5 junctions.
    tip = 103.9606807737
    angle = degrees(acos(tip * cos(radians(55)) / 87.5)) - 45

    def root(a, b):
        arc, = model.command("Polyline", polar(87.5, a, 0), "Mode=Arc", "ThroughPoint",
                             polar(87.5, (a+b)/2, 0), polar(87.5, b, 0), "Mode=Line", "Enter").added
        return arc

    crown, = model.command("Polyline", polar(87.5, angle, 0), "Mode=Line", polar(tip, 10, 0),
                           polar(87.5, 20-angle, 0), "Enter").added
    round_sketch(model, 6, crown)
    pitch, = model.command("Join", select=[root(0, angle), crown, root(20-angle, 20)]).added
    round_sketch(model, 5, pitch)
    if full:
        outline, = model.command("Join", select=pattern(model, [pitch], 18)).added
        bore, = model.command("Circle", (0, 0, 0), inner).added
        profiles = [outline, bore]
    else:
        copies = model.command("ArrayPolar", 3, (0, 0, 0), 40, select=[pitch],
                               options={"Rotate": True}).added
        inside, = model.command("Polyline", polar(87.5, 60, 0), polar(inner, 60, 0),
                                "Mode=Arc", "ThroughPoint", polar(inner, 30, 0), polar(inner, 0, 0),
                                "Mode=Line", polar(87.5, 0, 0), "Enter").added
        profiles = model.command("Join", select=[pitch, *copies, inside]).added
    face, = model.command("PlanarSrf", select=profiles, options={"DeleteInput": True}).added
    body, = model.command("ExtrudeSrf", (0, 0, 0), (0, 0, 25), select=[face],
                          options={"Solid": True, "DeleteInput": True, "SplitAtTangents": True}).added
    return body


def band_cutters(model, count):
    slot = belt_slot(model)
    model.command("Rotate", (0, 0, 0), 18.75, select=[slot], options={"Copy": False})
    other, = model.command("Rotate", (0, 0, 0), 22.5, select=[slot], options={"Copy": True}).added
    slots = pattern(model, [slot, other], count)
    drills = [model.command("Cylinder", polar(93.5, angle, -1), 2, 27).added[0]
              for angle in (10, 30, 50)]
    return slots + pattern(model, drills, count)


def lower_band(model, full, bore_cutter=None):
    stock = flange(model, full, inner=73.8 if bore_cutter else 83.736)
    tools = band_cutters(model, 6 if full else 1)
    if bore_cutter:
        tools.append(bore_cutter)
    body, = model.boolean_difference(stock, *tools).added
    return body


def bell(model, top, *, web_stock=False, start=0, sweep=360):
    # The cone has a 45-degree generatrix. The R6 shoulder and R3 neck
    # run around different circular edges of the same turned blank.
    if web_stock:
        # Leave material around the pilots for the gusset cut.
        interior = [(50, 54.6715728753), (75.757, 54.6715728753), (85, 45.4285728753)]
    else:
        interior = [(50, 80), (52, 78), (52, 54.6715728753), (75.756, 54.6715728753),
                    (85, 45.4275728753)]
    body = turn(model, [(87.5, 25), (87.5, 50), (55, 82.5), (55, top), (50, top),
                        *interior, (85, 25)], start, sweep)
    for radius, height in [(6, 50), (3, 82.5)]:
        rim, = [e for e in edges(model, body) if all(abs(p[2]-height) < 1e-7 for p in e.points)]
        model.fillet_edges(radius, rim)
    return body


def pilots(model):
    drill, = model.command("Cylinder", polar(60, -18, 51), 2, 31).added
    return pattern(model, [drill], 15)


def shoulder_windows(model):
    # Each radial tool starts as a sharp, drafted trapezoid in its own
    # vertical plane. Cut both sides of the pitch before repeating it.
    tools = []
    for angle in (19.960344287, -20.039546915):
        c, s = cos(radians(angle)), sin(radians(angle))
        section = [(-4.4447, 33), (4.4447, 33), (5.1533, 45), (-5.1533, 45)]
        points = [(68*c - (u+.06226)*s, 68*s + (u+.06226)*c, z) for u, z in section]
        profile, = model.command("Polyline", *points, "Close").added
        round_sketch(model, 3, profile)
        tool, = model.command("ExtrudeCrv", (0, 0, 0), polar(38, angle, 0), select=[profile],
                              options={"Solid": True, "DeleteInput": True}).added
        tools.append(tool)
    return pattern(model, tools, 6)


def machine_bell(model, top):
    body, = model.boolean_difference(bell(model, top), *pilots(model), *shoulder_windows(model)).added
    return body


def shoulder(model, full):
    return machine_bell(model, 84.48)


def housing(model, full):
    upper = machine_bell(model, 117.44387)
    stock, = model.command("BooleanUnion", select=[upper, flange(model, True)]).added
    cutters = band_cutters(model, 6) + cage_cutters(model, 8)
    body, = model.boolean_difference(stock, *cutters).added
    return body


def check(model, body):
    if len(model.objects()) != 1:
        raise RuntimeError("Expected one body after cutting")
    result = model.command("Check", select=[body])
    if "1 valid, 0 invalid, 0 not checked" not in result.messages[-1]:
        raise RuntimeError(result.messages)
    parts = model.components(body)
    faces = [c for c in parts if c.kind == "brep_face"]
    uses = {c.index: 0 for c in parts if c.kind == "brep_edge"}
    for face in faces:
        for loop in face.loops:
            for index in loop:
                uses[index] += 1
    if not uses or set(uses.values()) != {2}:
        raise RuntimeError("Expected every edge to be used twice")
    return len(faces), len(uses)


FEATURES = {"cage": cage, "band": lower_band, "shoulder": shoulder, "housing": housing}


def build(model, feature, full=False, *, bore_cutter=None):
    model.run("UseExtrusions Polysurface", "Tolerance Absolute=0.00002")
    if bore_cutter:
        if feature != "band" or full:
            raise ValueError("A bore cutter requires a single band sector")
        return lower_band(model, False, bore_cutter)
    return FEATURES[feature](model, full)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("feature", choices=FEATURES)
    parser.add_argument("output", type=Path)
    parser.add_argument("--full", action="store_true", help="pattern cutters around the entire ring")
    parser.add_argument("--bore-cutter", type=Path, help="3DM with a single solid covering the 0–60° band sector")
    args = parser.parse_args()
    if args.bore_cutter and (args.feature != "band" or args.full):
        parser.error("--bore-cutter requires band without --full")
    if args.bore_cutter and args.bore_cutter.resolve() == args.output.resolve():
        parser.error("choose a different output file for the cut stock")

    def construct(model):
        tool = None
        if args.bore_cutter:
            model.open(args.bore_cutter)
            tool, = model.objects()
        return build(model, args.feature, args.full, bore_cutter=tool)

    save_checked(args.output, construct)


def save_checked(output, construct):
    """Build a single solid and compare topology in a fresh application process."""
    step = output.suffix.lower() in (".step", ".stp")
    with Session() as model:
        body = construct(model)
        topology = check(model, body)
        model.select()
        if step:
            model.export(output, native_step=True)
        else:
            model.save(output)
    with Session() as model:
        if step:
            model.run("Tolerance Absolute=0.00002")
            model.import_file(output, native_step=True)
        else:
            model.open(output)
        body, = model.objects()
        if check(model, body) != topology:
            raise RuntimeError(f"Topology changed on readback of {output}")
        print(f"Checked {output} with {topology[0]} faces and {topology[1]} paired edges")


if __name__ == "__main__":
    main()
