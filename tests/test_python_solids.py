"""Real command transactions and feature-sized regressions for The Part."""

import unittest
from math import dist, hypot
from pathlib import Path
from tempfile import TemporaryDirectory

from examples.the_part import build, check, edges, relief
from viboceros import CommandError, Session, SessionError


def spherical_supports(model, body, radius):
    """On a sphere, moving a radius along each normal recovers one center."""
    for face in model.components(body):
        if face.kind != "brep_face":
            continue
        (u0, u1), (v0, v1) = model.surface_definition(body, face=face.index).domain
        uv = [(u0 + (u1-u0)*u, v0 + (v1-v0)*v)
              for u in (.15, .51, .85) for v in (.2, .43, .78)]
        centers = {1: [], -1: []}
        for jet in model.surface_jets(body, *uv, face=face.index):
            a, b, c = jet.du
            d, e, f = jet.dv
            normal = (b*f-c*e, c*d-a*f, a*e-b*d)
            for sign, points in centers.items():
                k = sign * radius / hypot(*normal)
                points.append(tuple(p+k*n for p, n in zip(jet.point, normal)))
        for points in centers.values():
            if all(dist(p, points[0]) < 1e-6 for p in points[1:]):
                yield points[0]


class PythonSolidTests(unittest.TestCase):
    def test_edge_fillet_is_a_single_revision_checked_transaction(self):
        with Session() as model:
            box, = model.run("Box 0,0,0 20,20,0 20").added
            original = edges(model, box)
            with self.assertRaises(ValueError):
                model.fillet_edges(float("nan"), *original)
            with self.assertRaises(CommandError):
                model.fillet_edges(30, *original)
            self.assertEqual(check(model, box), (6, 12))
            result = model.fillet_edges(2, *original, corner="Ball")
            self.assertEqual(result.modified, (box,))
            self.assertFalse(result.pending)
            with self.assertRaisesRegex(SessionError, "geometry has changed"):
                model.fillet_edges(2, *original)
            self.assertEqual(len(list(spherical_supports(model, box, 2))), 8)
            self.assertEqual(model.run("Undo").modified, (box,))
            self.assertEqual(check(model, box), (6, 12))

    def test_ordered_difference_ignores_preselection_and_keeps_cutters(self):
        with Session() as model:
            stock, a, b = model.run("Box 0,0,0 10,10,0 5", "Box 6,3,-1 12,7,-1 7",
                                    "Box -1,3,-1 2,7,-1 7").added
            model.select(a)
            with self.assertRaises(ValueError):
                model.boolean_difference(stock, f"{a},{b}")
            result = model.boolean_difference(model.object(stock), a, b, delete_cutters=False)
            self.assertEqual(result.deleted, (stock,))
            volume = model.run("Volume", select=result.added).messages[-1]
            self.assertAlmostEqual(float(volume.split()[-1]), 380.)
            model.run("Undo")
            self.assertEqual({o.id for o in model.objects()}, {stock, a, b})

    def test_untrimmed_recess_has_four_r3_ball_corners(self):
        with Session() as model:
            model.run("UseExtrusions Polysurface", "Tolerance Absolute=0.00002")
            tool = relief(model)
            self.assertEqual(len(list(spherical_supports(model, tool, 3))), 4)

    def test_part_features_reopen_with_paired_edges(self):
        for name, expected in [("cage", (61, 174)), ("band", (55, 174)), ("shoulder", (124, 359))]:
            with self.subTest(feature=name), TemporaryDirectory() as directory:
                path = Path(directory, name + ".3dm")
                with Session() as model:
                    self.assertEqual(check(model, build(model, name)), expected)
                    model.save(path)
                with Session() as model:
                    model.open(path)
                    body, = model.objects()
                    self.assertEqual(check(model, body), expected)

    def test_cage_windows_and_ball_corners_reopen_as_editable_step(self):
        with TemporaryDirectory() as directory:
            path = Path(directory, "cage.step")
            with Session() as model:
                expected = check(model, build(model, "cage"))
                model.export(path, native_step=True)
            with Session() as model:
                model.run("Tolerance Absolute=0.00002")
                model.import_file(path, native_step=True)
                body, = model.objects()
                self.assertEqual(check(model, body), expected)


if __name__ == "__main__":
    unittest.main()
