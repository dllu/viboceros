//! Curve self-contacts, computed from distinct parameter intervals.

use super::*;

const USAGE: &str = "IntersectSelf";

pub(super) struct IntersectSelfCommand;
pub(super) struct SelSelfIntersectingCrvCommand;

impl Command for SelSelfIntersectingCrvCommand {
    fn name(&self) -> &'static str {
        "SelSelfIntersectingCrv"
    }

    fn records_history(&self) -> bool {
        false
    }

    fn run(&self, document: &mut Document, arguments: &[&str]) -> Result<String, CommandError> {
        require_consumed(arguments, 0, self.name())?;
        let mut matches = Vec::new();
        for object in document.selectable_objects() {
            let Some(curve) = object.geometry().nurbs_curve_representation()? else {
                continue;
            };
            let mut contacts = SelfContacts::new(document.tolerance());
            contacts.search(&curve)?;
            if !contacts.output.is_empty() {
                matches.push(object.id());
            }
        }
        document.select_objects_direct(matches, SelectionMode::Add)?;
        Ok(format!(
            "Selected {} object(s)",
            document.selected_object_count()
        ))
    }
}

impl Command for IntersectSelfCommand {
    fn name(&self) -> &'static str {
        "IntersectSelf"
    }

    fn object_selection_prompt(
        &self,
        arguments: &[&str],
    ) -> Result<Option<ObjectSelectionPrompt>, CommandError> {
        require_consumed(arguments, 0, USAGE)?;
        Ok(Some(ObjectSelectionPrompt {
            command: self.name(),
            filter: ObjectSelectionFilter::Curves,
            workflow: ObjectSelectionWorkflow::ConfirmAfterSelection,
            menus: vec![],
            choices: vec![],
            options: vec![],
        }))
    }

    fn run(&self, document: &mut Document, arguments: &[&str]) -> Result<String, CommandError> {
        require_consumed(arguments, 0, USAGE)?;
        let sources = document
            .selected_objects()
            .map(|object| {
                object
                    .geometry()
                    .nurbs_curve_representation()?
                    .ok_or(CommandError::Usage("IntersectSelf requires curves"))
            })
            .collect::<Result<Vec<_>, CommandError>>()?;
        if sources.is_empty() {
            return Err(CommandError::NoObjectsSelected);
        }
        let mut outputs = Vec::new();
        for curve in &sources {
            let mut contacts = SelfContacts::new(document.tolerance());
            contacts.search(curve)?;
            outputs.extend(contacts.output);
            if outputs.len() > MAX_INTERSECT_OUTPUTS {
                return Err(CommandError::TooManyIntersectOutputs {
                    maximum: MAX_INTERSECT_OUTPUTS,
                });
            }
        }
        let point_count = outputs
            .iter()
            .filter(|geometry| matches!(geometry, Geometry::Point(_)))
            .count();
        let overlap_count = outputs.len() - point_count;
        let mut selected_overlap_ids = Vec::with_capacity(overlap_count);
        for geometry in outputs {
            let is_overlap = matches!(geometry, Geometry::NurbsCurve(_));
            let id = document.add_geometry(geometry)?;
            if is_overlap {
                selected_overlap_ids.push(id);
            }
        }
        document.select_objects_direct(selected_overlap_ids, SelectionMode::Replace)?;
        Ok(match (point_count, overlap_count) {
            (0, 0) => "Found 0 self-intersections.".to_owned(),
            (points, 0) => format!(
                "Found {points} self-intersection point{}.",
                if points == 1 { "" } else { "s" }
            ),
            (0, overlaps) => format!(
                "Found {overlaps} self-intersection overlap{}.",
                if overlaps == 1 { "" } else { "s" }
            ),
            (points, overlaps) => format!(
                "Found {points} self-intersection point(s) and {overlaps} self-intersection overlap(s)."
            ),
        })
    }
}

struct SelfContacts {
    tolerance: Tolerance,
    output: Vec<Geometry>,
}

impl SelfContacts {
    fn new(tolerance: Tolerance) -> Self {
        Self {
            tolerance,
            output: Vec::new(),
        }
    }

    fn search(&mut self, curve: &NurbsCurve) -> Result<(), CommandError> {
        let (working, events) =
            viboceros_smlib::modeling_curve_self_intersections(curve, self.tolerance)?;
        for event in events {
            let geometry = match event {
                CurveCurveIntersectionEvent::Point(contact) => Geometry::Point(contact.point()),
                CurveCurveIntersectionEvent::Overlap(overlap) => {
                    Geometry::NurbsCurve(curve_segments::trim(&working, overlap.first_interval())?)
                }
            };
            if self
                .output
                .iter()
                .any(|existing| same_contact(existing, &geometry, self.tolerance))
            {
                continue;
            }
            if self.output.len() == MAX_INTERSECT_OUTPUTS {
                return Err(CommandError::TooManyIntersectOutputs {
                    maximum: MAX_INTERSECT_OUTPUTS,
                });
            }
            self.output.push(geometry);
        }
        self.cull_overlap_points()
    }

    fn cull_overlap_points(&mut self) -> Result<(), CommandError> {
        let overlaps = self
            .output
            .iter()
            .filter_map(|geometry| match geometry {
                Geometry::NurbsCurve(curve) => Some(curve),
                _ => None,
            })
            .collect::<Vec<_>>();
        let mut redundant_points = Vec::new();
        for (index, geometry) in self.output.iter().enumerate() {
            let Geometry::Point(point) = geometry else {
                continue;
            };
            for overlap in &overlaps {
                let parameter =
                    CurveRef::NurbsCurve(overlap).closest_parameter(*point, self.tolerance)?;
                if model_points_near(overlap.evaluate(parameter)?, *point, self.tolerance) {
                    redundant_points.push(index);
                    break;
                }
            }
        }
        for index in redundant_points.into_iter().rev() {
            self.output.remove(index);
        }
        Ok(())
    }
}

fn same_contact(first: &Geometry, second: &Geometry, tolerance: Tolerance) -> bool {
    match (first, second) {
        (Geometry::Point(a), Geometry::Point(b)) => model_points_near(*a, *b, tolerance),
        (Geometry::NurbsCurve(a), Geometry::NurbsCurve(b)) => {
            let endpoints = |curve: &NurbsCurve| {
                let domain = curve.domain();
                Some((
                    curve.evaluate(*domain.start()).ok()?,
                    curve.evaluate(*domain.end()).ok()?,
                ))
            };
            let (Some((a0, a1)), Some((b0, b1))) = (endpoints(a), endpoints(b)) else {
                return false;
            };
            let aligned =
                model_points_near(a0, b0, tolerance) && model_points_near(a1, b1, tolerance);
            let reversed =
                model_points_near(a0, b1, tolerance) && model_points_near(a1, b0, tolerance);
            if !aligned && !reversed {
                return false;
            }
            let sample = |curve: &NurbsCurve, fraction: Real| {
                let domain = curve.domain();
                curve
                    .evaluate((*domain.start()).mul_add(1.0 - fraction, *domain.end() * fraction))
                    .ok()
            };
            [0.25, 0.5, 0.75].into_iter().all(|fraction| {
                let other_fraction = if aligned { fraction } else { 1.0 - fraction };
                match (sample(a, fraction), sample(b, other_fraction)) {
                    (Some(left), Some(right)) => model_points_near(left, right, tolerance),
                    _ => false,
                }
            })
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use viboceros_geometry::Polyline3;

    fn point(x: Real, y: Real) -> Point3 {
        Point3::try_new(x, y, 0.0).unwrap()
    }

    #[test]
    fn crossing_closed_and_backtracking_polylines() {
        let registry = CommandRegistry::with_builtins();
        let cases = [
            (
                "Polyline 0,0,0 2,2,0 0,2,0 2,0,0",
                "Found 1 self-intersection point.",
                Some([1.0, 1.0, 0.0]),
            ),
            (
                "Polyline 0,0,0 2,0,0 2,2,0 0,2,0 0,0,0",
                "Found 0 self-intersections.",
                None,
            ),
            (
                "Polyline 0,0,0 2,0,0 1,0,0 1,2,0",
                "Found 1 self-intersection overlap.",
                None,
            ),
        ];
        for (construction, expected, point) in cases {
            let mut document = Document::default();
            registry.execute(&mut document, construction).unwrap();
            registry.execute(&mut document, "SelAll").unwrap();
            assert_eq!(
                registry.execute(&mut document, "IntersectSelf").unwrap(),
                expected
            );
            if let Some(expected_point) = point {
                assert!(document.objects().any(|object| matches!(object.geometry(), Geometry::Point(actual) if actual.to_array() == expected_point)));
                assert_eq!(document.selected_object_count(), 0);
            } else if expected.contains("overlap") {
                assert_eq!(document.selected_object_count(), 1);
            }
        }
    }

    #[test]
    fn curved_single_span_crossing_and_simple_closed_seam() {
        let registry = CommandRegistry::with_builtins();
        for (controls, expected) in [
            (
                [
                    point(-1.0, 0.0),
                    point(3.0, 2.0),
                    point(-3.0, 2.0),
                    point(1.0, 0.0),
                ],
                "Found 1 self-intersection point.",
            ),
            (
                [
                    point(0.0, 0.0),
                    point(1.0, 2.0),
                    point(-1.0, 2.0),
                    point(0.0, 0.0),
                ],
                "Found 0 self-intersections.",
            ),
        ] {
            let mut document = Document::default();
            let curve =
                NurbsCurve::try_new(3, controls.to_vec(), vec![0., 0., 0., 0., 1., 1., 1., 1.])
                    .unwrap();
            let id = document.add_geometry(Geometry::NurbsCurve(curve)).unwrap();
            document
                .select_objects_direct([id], SelectionMode::Replace)
                .unwrap();
            assert_eq!(
                registry.execute(&mut document, "IntersectSelf").unwrap(),
                expected
            );
            if expected.contains("1 self-intersection point") {
                let marker = document
                    .objects()
                    .find_map(|object| match object.geometry() {
                        Geometry::Point(point) => Some(*point),
                        _ => None,
                    })
                    .unwrap();
                assert!(marker.distance_to(point(0.0, 0.6)).unwrap() < 1e-10);
            }
        }
        let mut document = Document::default();
        registry.execute(&mut document, "Circle 0,0,0 2").unwrap();
        registry.execute(&mut document, "SelAll").unwrap();
        assert_eq!(
            registry.execute(&mut document, "IntersectSelf").unwrap(),
            "Found 0 self-intersections."
        );
    }

    #[test]
    fn selects_only_curves_with_self_contacts() {
        let registry = CommandRegistry::with_builtins();
        let mut document = Document::default();
        let mut add_polyline = |points: &[(Real, Real)]| {
            document
                .add_geometry(Geometry::Polyline(
                    Polyline3::try_new(
                        points.iter().map(|&(x, y)| point(x, y)).collect(),
                        Tolerance::DEFAULT,
                    )
                    .unwrap(),
                ))
                .unwrap()
        };
        let crossing = add_polyline(&[(0., 0.), (2., 2.), (0., 2.), (2., 0.)]);
        let simple_closed = add_polyline(&[(4., 0.), (6., 0.), (6., 2.), (4., 2.), (4., 0.)]);
        let overlap = add_polyline(&[(8., 0.), (10., 0.), (9., 0.), (9., 2.)]);
        assert_eq!(
            registry
                .execute(&mut document, "SelSelfIntersectingCrv")
                .unwrap(),
            "Selected 2 object(s)"
        );
        assert!(document.is_selected(crossing));
        assert!(document.is_selected(overlap));
        assert!(!document.is_selected(simple_closed));
    }

    #[test]
    fn self_contact_outputs_preserve_sources_and_replay_one_history_step() {
        let registry = CommandRegistry::with_builtins();
        for construction in [
            "Polyline 0,0,0 2,2,0 0,2,0 2,0,0",
            "Polyline 0,0,0 2,0,0 1,0,0 1,2,0",
        ] {
            let mut document = Document::default();
            registry.execute(&mut document, construction).unwrap();
            let source = document.objects().next().unwrap().clone();
            document
                .select_objects_direct([source.id()], SelectionMode::Replace)
                .unwrap();
            registry.execute(&mut document, "IntersectSelf").unwrap();
            assert_eq!(document.objects().count(), 2);
            assert_eq!(
                document.object(source.id()).unwrap().geometry(),
                source.geometry()
            );
            assert_eq!(
                document.object(source.id()).unwrap().attributes(),
                source.attributes()
            );
            registry.execute(&mut document, "Undo").unwrap();
            assert_eq!(document.objects().count(), 1);
            assert_eq!(
                document.object(source.id()).unwrap().geometry(),
                source.geometry()
            );
            registry.execute(&mut document, "Redo").unwrap();
            assert_eq!(document.objects().count(), 2);
            assert_eq!(
                document.object(source.id()).unwrap().geometry(),
                source.geometry()
            );
        }
    }

    #[test]
    fn elevated_line_uses_certified_native_self_search() {
        let curve = NurbsCurve::try_new(
            18,
            (0..=18).map(|i| point(i as Real, 0.)).collect(),
            [vec![0.; 19], vec![1.; 19]].concat(),
        )
        .unwrap();
        let mut document = Document::default();
        let source = document.add_geometry(Geometry::NurbsCurve(curve)).unwrap();
        document
            .select_objects_direct([source], SelectionMode::Replace)
            .unwrap();
        let registry = CommandRegistry::with_builtins();
        assert_eq!(
            registry.execute(&mut document, "IntersectSelf").unwrap(),
            "Found 0 self-intersections."
        );
        assert_eq!(document.objects().count(), 1);
    }

    #[test]
    fn elevated_return_uses_native_overlap_extraction() {
        let controls = (0..=18)
            .map(|i| point(i as Real / 9., 0.))
            .chain((1..=18).map(|i| point(2. - i as Real / 18., 0.)))
            .collect();
        let curve = NurbsCurve::try_new(
            18,
            controls,
            [vec![0.; 19], vec![1.; 18], vec![2.; 19]].concat(),
        )
        .unwrap();
        let mut document = Document::default();
        let source = document
            .add_geometry(Geometry::NurbsCurve(curve.clone()))
            .unwrap();
        document
            .select_objects_direct([source], SelectionMode::Replace)
            .unwrap();
        let registry = CommandRegistry::with_builtins();
        assert_eq!(
            registry.execute(&mut document, "IntersectSelf").unwrap(),
            "Found 1 self-intersection overlap."
        );
        assert_eq!(
            document.object(source).unwrap().geometry(),
            &Geometry::NurbsCurve(curve)
        );
        let overlap = document
            .selected_objects()
            .next()
            .unwrap()
            .geometry()
            .curve_ref()
            .unwrap();
        assert!(
            overlap
                .start_point()
                .unwrap()
                .distance_to(point(1., 0.))
                .unwrap()
                < 1e-8
        );
        assert!(
            overlap
                .end_point()
                .unwrap()
                .distance_to(point(2., 0.))
                .unwrap()
                < 1e-8
        );
    }
}
