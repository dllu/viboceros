use super::*;

fn point(x: f64, y: f64) -> Point2 {
    Point2::try_new(x, y).unwrap()
}

fn ring(first: usize, curves: Vec<NurbsCurve2>) -> Vec<BrepTrim> {
    let n = curves.len();
    curves
        .into_iter()
        .enumerate()
        .map(|(i, c)| {
            BrepTrim::try_new(
                [first + i, first + (i + 1) % n],
                Some(first + i),
                false,
                c,
                BrepTrimType::Boundary,
                SurfaceIso::NotIso,
                [0.; 2],
            )
            .unwrap()
        })
        .collect()
}

fn outer() -> Vec<BrepTrim> {
    let pts = [
        point(0.1, 0.1),
        point(0.9, 0.1),
        point(0.9, 0.9),
        point(0.1, 0.9),
    ];
    ring(
        0,
        (0..4)
            .map(|i| NurbsCurve2::try_line(pts[i], pts[(i + 1) % 4]).unwrap())
            .collect(),
    )
}

fn lens(first: usize, center: f64, radius: f64) -> Vec<BrepTrim> {
    let left = point(center - radius, 0.5);
    let right = point(center + radius, 0.5);
    let arc = |a, dy, b| {
        NurbsCurve2::try_new(
            2,
            vec![a, point(center, 0.5 + dy), b],
            vec![0., 0., 0., 1., 1., 1.],
        )
        .unwrap()
    };
    ring(
        first,
        vec![arc(left, radius, right), arc(right, -radius, left)],
    )
}

fn region(rings: Vec<Vec<BrepTrim>>) -> Result<BrepFace, StepError> {
    let surface = NurbsSurface::try_bilinear(
        [[0., 0., 0.], [1., 0., 0.], [1., 1., 0.], [0., 1., 0.]]
            .map(|p| Point3::try_from(p).unwrap()),
    )
    .unwrap();
    face(surface, false, rings, 1)
}

#[test]
fn two_arc_holes_retain_original_trims_and_move_only_the_outer_boundary() {
    let hole = lens(4, 0.31, 0.12);
    let second = lens(6, 0.67, 0.13);
    let face = region(vec![hole.clone(), outer(), second.clone()]).unwrap();
    assert_eq!(face.loops()[0].trims(), outer());
    assert_eq!(face.loops()[1].trims(), hole);
    assert_eq!(face.loops()[2].trims(), second);
}

#[test]
fn curved_holes_may_not_touch_cross_nest_or_escape() {
    for (center, radius) in [
        (0.65, 0.1),
        (0.6, 0.1),
        (0.4, 0.05),
        (0.95, 0.02),
        (0.9, 0.15),
    ] {
        assert!(
            region(vec![outer(), lens(4, 0.4, 0.15), lens(6, center, radius)]).is_err(),
            "{center}, {radius}"
        );
    }
}

#[test]
fn closed_trim_seam_does_not_excuse_an_interior_crossing() {
    let crossing = NurbsCurve2::try_new(
        2,
        vec![
            point(0.25, 0.25),
            point(0.5, 0.55),
            point(0.75, 0.75),
            point(0.5, 0.8),
            point(0.25, 0.75),
            point(0.5, 0.45),
            point(0.75, 0.25),
            point(0.5, 0.2),
            point(0.25, 0.25),
        ],
        vec![0., 0., 0., 1., 1., 2., 2., 3., 3., 4., 4., 4.],
    )
    .unwrap();
    assert!(matches!(
        region(vec![outer(), ring(4, vec![crossing])]),
        Err(StepError::UnsupportedNativeShell {
            reason: "self-intersecting curved trim",
            ..
        })
    ));
}
