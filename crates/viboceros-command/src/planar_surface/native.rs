//! One native boundary per input. Planning keeps Rhino seam and contact policy.
use super::*;
use viboceros_smlib::{KernelCurve, Shape};
mod equivalent;
mod independent;
mod regions;

struct PlanarSurfaceBoundary {
    native: KernelCurve,
    curve: NurbsCurve,
    untrimmed_face: Brep,
    area: Real,
    bounds: BoundingBox3,
    probe: Point3,
    plane: Frame3,
}

fn bounds_overlap(left: BoundingBox3, right: BoundingBox3, tolerance: Tolerance) -> bool {
    left.min()
        .to_array()
        .into_iter()
        .zip(left.max().to_array())
        .zip(
            right
                .min()
                .to_array()
                .into_iter()
                .zip(right.max().to_array()),
        )
        .all(|((left_min, left_max), (right_min, right_max))| {
            (left_min <= right_max || tolerance.approx_eq(left_min, right_max))
                && (right_min <= left_max || tolerance.approx_eq(right_min, left_max))
        })
}

fn bounds_contain_point(bounds: BoundingBox3, point: Point3, tolerance: Tolerance) -> bool {
    bounds
        .min()
        .to_array()
        .into_iter()
        .zip(bounds.max().to_array())
        .zip(point.to_array())
        .all(|((min, max), coordinate)| {
            (min <= coordinate || tolerance.approx_eq(min, coordinate))
                && (coordinate <= max || tolerance.approx_eq(coordinate, max))
        })
}

fn curves_contact(
    a: &NurbsCurve,
    b: &NurbsCurve,
    tolerance: Tolerance,
) -> Result<bool, CommandError> {
    if !bounds_overlap(
        a.control_point_bounds(),
        b.control_point_bounds(),
        tolerance,
    ) {
        return Ok(false);
    }
    Ok(!viboceros_smlib::curve_intersection_events(a, b, tolerance)?.is_empty())
}

pub(super) fn stage(
    curves: Vec<NurbsCurve>,
    tolerance: Tolerance,
    independent_contacts: bool,
) -> Result<(Vec<Brep>, Vec<usize>), CommandError> {
    let mut consumed = Vec::new();
    let mut boundaries = Vec::new();
    for (id, curve) in curves.into_iter().enumerate() {
        if curve.is_closed()? && curve.is_planar(tolerance)? {
            if boundaries.len() == 128 {
                return Err(viboceros_smlib::Error::Kernel(
                    "Too many planar surface profiles".into(),
                )
                .into());
            }
            let native = KernelCurve::from_nurbs_for_modeling(&curve)?;
            consumed.push(id);
            let untrimmed_face = Brep::try_planar_face(&curve, tolerance)?;
            let plane = viboceros_geometry::CurveRef::NurbsCurve(&curve)
                .supporting_plane_frame(tolerance)?
                .ok_or(GeometryError::InvalidPlanarFaceBoundary)?;
            let area = untrimmed_face.area(tolerance)?;
            let bounds = curve.control_point_bounds();
            let probe = curve.evaluate(*curve.domain().start())?;
            boundaries.push(PlanarSurfaceBoundary {
                native,
                curve,
                untrimmed_face,
                area,
                bounds,
                probe,
                plane,
            });
        }
    }
    if boundaries.is_empty() {
        return Err(CommandError::NoPlanarSurfaceBoundaries);
    }

    let groups = if independent_contacts {
        independent::groups(&boundaries, tolerance)?
    } else {
        regions::groups(&boundaries, tolerance)?
    };
    let faces = groups
        .iter()
        .map(|group| region(&boundaries, group, tolerance))
        .collect::<Result<_, _>>()?;
    Ok((faces, consumed))
}

fn region(
    boundaries: &[PlanarSurfaceBoundary],
    group: &[usize],
    tolerance: Tolerance,
) -> Result<Brep, CommandError> {
    let curves = group
        .iter()
        .map(|&i| &boundaries[i].native)
        .collect::<Vec<_>>();
    let matches =
        |brep: &Brep| brep.faces().len() == 1 && brep.faces()[0].loops().len() == group.len();
    if let Ok(face) =
        Shape::planar_faces(&curves, tolerance).and_then(|shape| shape.to_brep(tolerance))
        && matches(&face)
    {
        return Ok(face);
    }

    // The high-level native constructor can reject a concave loop or
    // coalesce touching holes. Supply SMLib with the explicit UV loops
    // selected by the planner and check the exported topology as usual.
    let outer = &boundaries[group[0]];
    let explicit;
    let template = if group.len() == 1 {
        &outer.untrimmed_face
    } else {
        let holes = group[1..]
            .iter()
            .map(|&i| boundaries[i].curve.clone())
            .collect::<Vec<_>>();
        explicit = Brep::try_planar_face_with_overlapping_holes(&outer.curve, &holes, tolerance)?;
        &explicit
    };
    let face = Shape::from_brep(template, tolerance)?.to_brep(tolerance)?;
    if !matches(&face) {
        return Err(viboceros_smlib::Error::InvalidOutput.into());
    }
    Ok(face)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn concave_profile_roundtrips_as_one_native_sheet() {
        let mut doc = Document::default();
        let registry = CommandRegistry::with_builtins();
        registry
            .execute(&mut doc, "Polyline 0,0,0 4,0,0 4,4,0 2,1,0 0,4,0 0,0,0")
            .unwrap();
        let source = doc.objects().next().unwrap().id();
        doc.select_object(source, SelectionMode::Replace).unwrap();
        registry.execute(&mut doc, "PlanarSrf").unwrap();
        let area = doc
            .objects()
            .filter_map(|o| match o.geometry() {
                Geometry::Brep(b) => Some(b.area(doc.tolerance()).unwrap()),
                _ => None,
            })
            .sum::<Real>();
        assert!((area - 10.).abs() < 1e-10);
        assert!(doc.object(source).is_some());
        doc.undo().unwrap();
        assert_eq!(doc.objects().count(), 1);
    }
    #[test]
    fn rejected_later_profile_preserves_model_groups_selection_and_redo() {
        let mut doc = Document::default();
        let registry = CommandRegistry::with_builtins();
        registry.execute(&mut doc, "Circle 0,0,0 2").unwrap();
        let first = doc.objects().next().unwrap().id();
        let points = [[5., 0.], [6., 0.], [6., 1.], [5., 1.], [5., 0.]];
        let bad = NurbsCurve::try_new_rational(
            2,
            points
                .into_iter()
                .zip([1., 1., -0.2, 1., 1.])
                .map(|(p, w)| {
                    WeightedPoint3::try_new(Point3::try_new(p[0], p[1], 0.).unwrap(), w).unwrap()
                })
                .collect(),
            vec![0., 0., 0., 1., 2., 3., 3., 3.],
        )
        .unwrap();
        let second = doc.add_geometry(Geometry::NurbsCurve(bad)).unwrap();
        let group = doc.add_group(None, [first, second]).unwrap();
        registry.execute(&mut doc, "Point 30,0,0").unwrap();
        registry.execute(&mut doc, "Undo").unwrap();
        doc.select_objects_direct([first, second], SelectionMode::Replace)
            .unwrap();
        let before = doc.objects().cloned().collect::<Vec<_>>();
        let members = doc.group(group).unwrap().members().collect::<Vec<_>>();
        let error = registry
            .execute(&mut doc, "PlanarSrf DeleteInput=Yes")
            .unwrap_err();
        assert!(matches!(error, CommandError::NativeSmlib(_)), "{error:?}");
        assert_eq!(doc.objects().cloned().collect::<Vec<_>>(), before);
        assert_eq!(
            doc.group(group).unwrap().members().collect::<Vec<_>>(),
            members
        );
        assert!(doc.is_selected(first) && doc.is_selected(second));
        assert_eq!(doc.redo_label(), Some("Point"));
    }
}
