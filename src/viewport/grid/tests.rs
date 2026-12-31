use super::*;

fn grid_shapes(view: &Viewport) -> Vec<egui::Shape> {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
    let output = egui::Context::default().run_ui(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| view.paint_grid(ui.painter(), rect),
    );
    let shapes = output
        .shapes
        .iter()
        .map(|shape| shape.shape.clone())
        .collect();
    output.drop_without_applying_deltas();
    shapes
}

#[test]
fn grid_settings_control_line_count_major_strokes_axes_and_icon() {
    let mut view = Viewport::new(ViewKind::Top);
    view.grid = GridSettings {
        minor_spacing: 2.0,
        major_interval: 2,
        line_count: 2,
        show_grid: true,
        show_axes: false,
        show_world_axes: false,
        ..GridSettings::default()
    };
    let shapes = grid_shapes(&view);
    let lines = shapes
        .iter()
        .filter_map(|shape| match shape {
            egui::Shape::LineSegment { stroke, .. } => Some(stroke.color),
            _ => None,
        })
        .collect::<Vec<_>>();
    assert_eq!(lines.len(), 8);
    assert_eq!(
        lines
            .iter()
            .filter(|color| **color == Color32::from_gray(170))
            .count(),
        4
    );
    view.grid.major_interval = 0;
    assert!(view.grid.valid());
    assert_eq!(
        grid_shapes(&view)
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { stroke, .. } if stroke.color == Color32::from_gray(170)))
            .count(),
        0
    );
    view.grid.show_grid = false;
    assert!(grid_shapes(&view).is_empty());
    view.grid.show_axes = true;
    assert_eq!(
        grid_shapes(&view)
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { .. }))
            .count(),
        2
    );
    view.grid.show_axes = false;
    view.grid.show_world_axes = true;
    assert_eq!(
        grid_shapes(&view)
            .iter()
            .filter(|shape| matches!(shape, egui::Shape::LineSegment { .. }))
            .count(),
        2
    );
    view.grid.show_world_axes = false;
    view.grid.show_grid = true;
    view.pan = Vec2::new(10_000.0, 0.0);
    assert!(grid_shapes(&view).is_empty());
}

#[test]
fn large_configured_grid_submits_only_visible_nearby_lines() {
    let mut view = Viewport::new(ViewKind::Top);
    view.grid.line_count = 100_000;
    view.grid.show_axes = false;
    let count = grid_shapes(&view)
        .iter()
        .filter(|shape| matches!(shape, egui::Shape::LineSegment { .. }))
        .count();
    assert!(count > 0 && count <= 1_000, "submitted {count} lines");
    view.pan = Vec2::new(40_000.0, -40_000.0);
    let count = grid_shapes(&view)
        .iter()
        .filter(|shape| matches!(shape, egui::Shape::LineSegment { .. }))
        .count();
    assert!(
        count > 0 && count <= 1_000,
        "submitted {count} lines after pan"
    );
}

#[test]
fn zoom_preserves_model_spacing_line_weights_extent_and_snap() {
    let mut view = Viewport::new(ViewKind::Top);
    view.grid.minor_spacing = 2.;
    view.grid.major_interval = 3;
    view.grid.line_count = 7;
    let point = Point3::try_new(12.3, 8.7, 0.).unwrap();
    let snapped = view.snap_to_grid(point);
    // Cross the old 12-point subdivision threshold in both directions.
    for scale in [4., 6., 10., 5., 2.5, 1.] {
        view.pixels_per_unit = scale;
        let mut indices = vec![];
        for shape in grid_shapes(&view) {
            let egui::Shape::LineSegment {
                points: [a, b],
                stroke,
            } = shape
            else {
                continue;
            };
            let vertical = a.x == b.x;
            let offset = if vertical { a.x - 400. } else { a.y - 300. };
            let index = Real::from(offset) / (2. * scale);
            assert_eq!(index, index.round());
            let index = index as i32;
            assert!(index.abs() <= 7);
            if index == 0 {
                assert_eq!(stroke.width, 1.5);
            } else if index % 3 == 0 {
                assert_eq!(stroke.width, 1.25);
            } else {
                assert_eq!(stroke.width, 1.);
                assert_eq!(stroke.color.a() < 255, scale < 4.);
            }
            let half = (14. * scale) as f32;
            if vertical {
                assert_eq!([a.y, b.y], [300. + half, 300. - half]);
                indices.push(index);
            } else {
                assert_eq!([a.x, b.x], [400. - half, 400. + half]);
            }
        }
        indices.sort_unstable();
        let expected = (-7..=7)
            .filter(|i| scale > 1. || i % 3 == 0)
            .collect::<Vec<_>>();
        assert_eq!(indices, expected, "scale {scale}");
        assert_eq!(view.snap_to_grid(point), snapped);
    }
}

#[test]
fn dense_grid_fades_to_axes_without_inventing_coarser_lines() {
    let mut view = Viewport::new(ViewKind::Top);
    view.grid.line_count = 100_000;
    view.pixels_per_unit = 0.25;
    let shapes = grid_shapes(&view);
    assert_eq!(shapes.len(), 2);
    view.grid.show_axes = false;
    assert!(grid_shapes(&view).is_empty());
    view.grid.major_interval = 1;
    view.pixels_per_unit = 10.;
    let lines = grid_shapes(&view);
    assert_eq!(lines.len(), 140);
    assert!(lines.iter().all(|shape| matches!(shape,
        egui::Shape::LineSegment { stroke, .. } if stroke.width == 1.25)));
}

#[test]
fn large_grid_reaches_both_edges_of_a_wide_view() {
    let mut view = Viewport::new(ViewKind::Top);
    view.grid.line_count = 100_000;
    view.pixels_per_unit = 5.;
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(4000., 900.));
    let output = egui::Context::default().run_ui(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| view.paint_grid(ui.painter(), rect),
    );
    for x in [5., 3995.] {
        assert!(output.shapes.iter().any(|shape| matches!(shape.shape,
            egui::Shape::LineSegment { points: [a,b], .. } if a.x == x && b.x == x)));
    }
    output.drop_without_applying_deltas();
}

#[test]
fn perspective_zoom_keeps_grid_corners_on_the_same_model_points() {
    let mut view = Viewport::new(ViewKind::Perspective);
    view.grid.line_count = 10;
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
    for distance in [60., 100., 150.] {
        view.perspective_camera_distance = distance;
        let shapes = grid_shapes(&view);
        for x in [-10., 10.] {
            for y in [-10., 10.] {
                let corner = view.project(view.grid_point(x, y).unwrap(), rect).unwrap();
                let ends = shapes
                    .iter()
                    .filter(|shape| {
                        matches!(shape,
                    egui::Shape::LineSegment { points, stroke } if stroke.width == 1.25
                        && points.iter().any(|p| p.distance(corner) < 0.01))
                    })
                    .count();
                assert_eq!(ends, 2, "distance {distance}, corner {x},{y}");
            }
        }
    }
}

#[test]
fn perspective_grid_crossing_camera_is_clipped_in_both_endpoint_orders() {
    let rect = Rect::from_min_size(Pos2::ZERO, Vec2::new(800., 600.));
    let mut view = Viewport::new(ViewKind::Perspective);
    for yaw in [-0.6, 0., 0.6] {
        for pitch in [-0.5, 0.0001, 0.5] {
            view.orbit_yaw = yaw;
            view.orbit_pitch = pitch;
            let a = view.grid_point(-200., 0.).unwrap();
            let b = view.grid_point(200., 0.).unwrap();
            assert!(view.project(a, rect).is_some());
            assert!(view.project(b, rect).is_none());
            let clipped = view
                .grid_segment(rect, a, b)
                .expect("visible part of camera-crossing grid");
            let reversed = view.grid_segment(rect, b, a).unwrap();
            for point in clipped {
                assert!(point.is_finite() && rect.contains(point));
            }
            for (a, b) in clipped.into_iter().zip(reversed.into_iter().rev()) {
                assert!(a.distance(b) < 0.05, "{yaw} {pitch}: {a:?} != {b:?}");
            }
            let origin = view
                .project(view.grid_point(0., 0.).unwrap(), rect)
                .unwrap();
            assert!(screen::point_segment_distance(origin, clipped[0], clipped[1]) < 0.05);
        }
    }
}

#[test]
fn grid_strokes_are_bounded_and_fully_behind_camera_lines_are_omitted() {
    let rect = Rect::from_min_size(Pos2::new(15., 25.), Vec2::new(800., 600.));
    let mut view = Viewport::new(ViewKind::Perspective);
    view.orbit_yaw = 0.;
    view.orbit_pitch = 0.5;
    assert!(
        view.grid_segment(
            rect,
            view.grid_point(200., -20.).unwrap(),
            view.grid_point(200., 20.).unwrap()
        )
        .is_none()
    );
    let context = egui::Context::default();
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(rect),
            ..Default::default()
        },
        |ui| {
            view.paint_grid(ui.painter(), rect);
        },
    );
    let mut lines = 0;
    for shape in &output.shapes {
        if let egui::Shape::LineSegment { points, .. } = &shape.shape {
            lines += 1;
            assert!(
                points
                    .iter()
                    .all(|point| point.is_finite() && rect.contains(*point))
            );
        }
    }
    assert!(lines > 10);
    output.drop_without_applying_deltas();
}
