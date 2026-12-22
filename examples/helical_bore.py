"""Build a single helical bore cutter from the revision 5 radial gauges.

Put the directory containing bore_measurements.py on PYTHONPATH. The gauge
file stores a sampled radial profile for one flute at each measured height.
This optional example requires NumPy and SciPy.
"""

import argparse
from pathlib import Path

import numpy as np
from scipy.interpolate import CubicSpline, PchipInterpolator, make_interp_spline

from viboceros import NurbsSurface

from .the_part import cap, save_checked


def wall():
    from bore_measurements import PHASE, RATE, STARTS, STATIONS

    heights, profiles = map(np.asarray, zip(*STATIONS))
    # Use integer tenths to keep 0.6 and 0.6000000000000001 from producing
    # two stations and an almost singular span in the interpolation system.
    z = np.unique(np.concatenate((
        [-0.15, 25.15], np.arange(10) / 10, np.arange(10, 252, 6) / 10,
        heights[(heights > 0) & (heights < 25.15)],
    )))
    angles = np.linspace(-1, 61, 326)
    # The gauge is recorded in the opposite traversal direction. Move the
    # phase with Z and evaluate one periodic radial section per station.
    stations = PchipInterpolator(heights, profiles[:, ::-1], axis=0)(z.clip(heights[0], heights[-1]))
    phase = (angles - PHASE - RATE*z[:, None]) * STARTS / 360
    period = np.linspace(-.5, .5, profiles.shape[1])
    radius = np.array([CubicSpline(period, row, bc_type="periodic")(t)
                       for row, t in zip(stations, (phase + .5) % 1 - .5)])

    theta = np.deg2rad(angles)
    points = np.stack((radius*np.cos(theta), radius*np.sin(theta),
                       np.broadcast_to(z[:, None], radius.shape)), axis=-1)
    along = make_interp_spline(np.linspace(0, 1, len(angles)), points, axis=1)
    up = make_interp_spline(z, along.c, axis=1)
    return NurbsSurface(along.k, up.k, along.t.tolist(), up.t.tolist(),
                        up.c.transpose(1, 0, 2).tolist())


def build(model):
    model.run("Tolerance Absolute=0.00002")
    flank = wall()
    faces = [model.add_nurbs_surface(flank, name="Helical bore")]
    for rim in (flank.control_net[0], flank.control_net[-1]):
        axis = [(0, 0, z) for _, _, z in rim]
        radial = NurbsSurface(1, flank.degree_v, [0, 0, 1, 1], flank.knots_v, [axis, rim])
        faces.append(model.add_nurbs_surface(radial))
    shell, = model.command("Join", select=faces).added
    return cap(model, shell)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("output", type=Path)
    args = parser.parse_args()
    save_checked(args.output, build)


if __name__ == "__main__":
    main()
