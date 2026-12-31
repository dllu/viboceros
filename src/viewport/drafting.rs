//! Drafting cursor resolution and construction-plane overlays.

use super::*;
#[cfg(test)]
use viboceros_drafting::ObjectSnapModes;
use viboceros_drafting::{ObjectSnap, OrthogonalTrack, TrackAxis};

#[cfg(test)]
mod translation_tests;

#[derive(Clone, Copy, Debug)]
pub(super) struct DraftingCursor {
    pub(super) pointer: Pos2,
    pub(super) source_point: Point3,
    pub(super) point: Point3,
    pub(super) object_snap: Option<ObjectSnap>,
    pub(super) track: Option<OrthogonalTrack>,
    pub(super) ortho: bool,
    pub(super) ortho_z: bool,
    pub(super) grid_snapped: bool,
}

#[derive(Clone, Copy, Default)]
pub(super) struct CursorConstraints {
    pub(super) filter: Option<viboceros_drafting::PointFilterSession>,
    pub(super) point: Option<viboceros_drafting::PointConstraintState>,
    pub(super) translation: Option<viboceros_command::translation::DestinationConstraint>,
    pub(super) source_line: Option<viboceros_command::translation::DestinationConstraint>,
}

pub(crate) const MAX_DRAFT_MESH_FACES: usize = 4096;

impl Viewport {
    pub(super) fn paint_sphere_draft(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        definition: viboceros_command::circle_input::CircleDefinition,
    ) {
        let [x, y, z] = definition.frame.axes();
        for (seam, normal) in [(x, z), (x, y), (y, x)] {
            if let Ok(circle) = Circle3::try_from_frame(
                definition.frame.origin(),
                definition.radius,
                seam,
                normal,
                Tolerance::NUMERICAL_VALIDATION,
            ) {
                self.paint_curve_draft(painter, rect, &circle);
            }
        }
    }

    pub(super) fn paint_sphere_output_draft(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        definition: viboceros_command::circle_input::CircleDefinition,
        mesh: Option<viboceros_command::mesh_sphere::Topology>,
        tolerance: Tolerance,
    ) {
        if let Some(topology) =
            mesh.filter(|m| m.face_count().is_some_and(|n| n <= MAX_DRAFT_MESH_FACES))
        {
            if let Ok(mesh) = topology.mesh(definition, tolerance) {
                self.paint_mesh_draft(painter, rect, &mesh);
            }
        } else {
            self.paint_sphere_draft(painter, rect, definition);
        }
    }
    pub(super) fn paint_mesh_draft(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        mesh: &TriangleMesh,
    ) {
        let mut drawn = std::collections::HashSet::new();
        let stroke = Stroke::new(2., Color32::from_rgb(20, 115, 190));
        for face in mesh.faces() {
            let vertices = face.indices();
            for (&a, &b) in vertices.iter().zip(vertices.iter().cycle().skip(1)) {
                if a != b
                    && drawn.insert((a.min(b), a.max(b)))
                    && let Some(segment) = self.project_segment(
                        mesh.vertices()[a as usize],
                        mesh.vertices()[b as usize],
                        rect,
                    )
                {
                    painter.line_segment(segment, stroke);
                }
            }
        }
    }

    pub(super) fn paint_curve_draft(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        curve: &impl ViewportCurve,
    ) {
        // A new curve can extend past every existing object's display depth.
        let stroke = Stroke::new(2., Color32::from_rgb(20, 115, 190));
        curve.visit_segments(|start, end| {
            if let Some(segment) = self.project_segment(start, end, rect) {
                painter.line_segment(segment, stroke);
            }
        });
    }

    /// Translation line picks remain usable when the CPlane is edge-on. A
    /// free mouse pick follows the closest point to the viewing line; object snaps
    /// and point filters continue to provide explicit 3D source coordinates.
    pub(super) fn translation_drafting_cursor(
        &self,
        pointer: Pos2,
        rect: Rect,
        document: &Document,
        input: DraftingInput,
        constraints: CursorConstraints,
    ) -> Option<DraftingCursor> {
        let point_constraint = constraints.point;
        let translation = constraints.translation.filter(|_| {
            !constraints
                .filter
                .is_some_and(viboceros_drafting::PointFilterSession::awaiting_source)
        });
        let input = if translation.is_some_and(|constraint| constraint.direction.is_some()) {
            DraftingInput {
                ortho: false,
                shift_inverts_ortho: false,
                smart_track: false,
                ..input
            }
        } else {
            input
        };
        let cursor = self.filtered_drafting_cursor(pointer, rect, document, input, constraints);
        let Some(translation) = translation else {
            return cursor;
        };
        let projected = if constraints.filter.is_none()
            && cursor.is_none_or(|cursor| cursor.object_snap.is_none())
        {
            self.drafting_view_line_relative_to(translation.anchor, pointer, rect)
                .and_then(|(origin, direction)| translation.project_view_line(origin, direction))
        } else {
            None
        };
        let mut cursor = if let Some(point) = projected {
            DraftingCursor {
                pointer,
                source_point: point,
                point: point_constraint
                    .map_or(Ok(point), |state| state.apply_cursor(point))
                    .ok()?,
                object_snap: None,
                track: None,
                ortho: false,
                ortho_z: false,
                grid_snapped: false,
            }
        } else {
            cursor?
        };
        cursor.point = translation.resolve(cursor.point).ok()?;
        Some(cursor)
    }

    pub(super) fn filtered_drafting_cursor(
        &self,
        pointer: Pos2,
        rect: Rect,
        document: &Document,
        input: DraftingInput,
        constraints: CursorConstraints,
    ) -> Option<DraftingCursor> {
        let filter = constraints.filter;
        let constraint = constraints.point;
        let input =
            if constraint.is_some_and(viboceros_drafting::PointConstraintState::angle_active) {
                DraftingInput {
                    ortho: false,
                    shift_inverts_ortho: false,
                    smart_track: false,
                    ..input
                }
            } else {
                input
            };
        let mut cursor = self.drafting_cursor(pointer, rect, document, input)?;
        if let Some(filter) = filter {
            cursor.point = filter.preview_point(cursor.source_point).ok()?;
        } else if let Some(line) = constraints.source_line
            && cursor.object_snap.is_none()
        {
            let point = line.resolve(cursor.source_point).ok()?;
            cursor.source_point = point;
            cursor.point = point;
        }
        if let Some(constraint) = constraint
            && !filter.is_some_and(viboceros_drafting::PointFilterSession::awaiting_source)
        {
            cursor.point = constraint.apply_cursor(cursor.point).ok()?;
        }
        Some(cursor)
    }

    /// Shared camera-space feature capture for ordinary and constrained prompts.
    /// Parallel views retain indexed point-cloud queries and local-origin precision.
    pub(super) fn object_snap(
        &self,
        pointer: Pos2,
        rect: Rect,
        document: &Document,
        options: impl Into<viboceros_drafting::ObjectSnapOptions>,
    ) -> Option<ObjectSnap> {
        let options = options.into();
        if let Some(projection) = self.point_cloud_projection() {
            let scale = self.pixels_per_unit;
            let target = Point3::try_new(self.target.x, self.target.y, self.target.z).ok()?;
            self.object_snap_cache
                .borrow_mut()
                .nearest_axis_aligned_with_options_and_view(
                    document,
                    (
                        projection,
                        if matches!(
                            self.kind,
                            ViewKind::Bottom | ViewKind::Back | ViewKind::Left
                        ) {
                            -1.0
                        } else {
                            1.0
                        },
                    ),
                    target,
                    self.parallel_query_offset(pointer, rect)?,
                    Real::from(OSNAP_CAPTURE_PIXELS) / scale,
                    options,
                )
                .ok()
                .flatten()
        } else if self.kind == ViewKind::Plan {
            self.object_snap_cache
                .borrow_mut()
                .nearest_in_frame_with_options(
                    document,
                    self.plan_target_frame()?,
                    self.parallel_query_offset(pointer, rect)?,
                    Real::from(OSNAP_CAPTURE_PIXELS) / self.pixels_per_unit,
                    options,
                )
                .ok()
                .flatten()
        } else {
            self.object_snap_cache
                .borrow_mut()
                .nearest_projected_with_options_and_camera_depth(
                    document,
                    [Real::from(pointer.x), Real::from(pointer.y)],
                    Real::from(OSNAP_CAPTURE_PIXELS),
                    |point| self.project_precise(point, rect),
                    |point| Some(self.view_depth(point)),
                    options,
                )
                .ok()
                .flatten()
        }
    }

    pub(super) fn drafting_cursor(
        &self,
        pointer: Pos2,
        rect: Rect,
        document: &Document,
        input: DraftingInput,
    ) -> Option<DraftingCursor> {
        // Free picks use the CPlane origin elevation. Planar and Ortho instead
        // resolve the cursor through the previous picked point's elevation.
        let ortho_active = input.ortho ^ input.shift_inverts_ortho;
        let plane_anchor = if input.planar || ortho_active {
            input.anchor
        } else {
            None
        };
        let plane = input.plane.unwrap_or_else(|| self.construction_plane());
        let raw_point = self.unproject_drafting_frame(
            pointer,
            rect,
            plane.with_origin(plane_anchor.unwrap_or(plane.origin())),
        );
        // Object snaps are a camera-space query. They remain available even
        // when the construction plane is edge-on or behind the camera.
        let object_snap = self.object_snap(pointer, rect, document, input.snap_options());
        let xy_ortho = if object_snap.is_none() && ortho_active {
            raw_point.zip(input.anchor).and_then(|(cursor, anchor)| {
                viboceros_drafting::plane::ortho_point(
                    cursor,
                    anchor,
                    plane,
                    input.ortho_angle_degrees,
                )
            })
        } else {
            None
        };
        let z_ortho = if object_snap.is_none() && ortho_active && input.ortho_snap_to_cplane_z {
            input.anchor.and_then(|anchor| {
                viboceros_drafting::plane::ortho_z_projected(
                    anchor,
                    plane,
                    [Real::from(pointer.x), Real::from(pointer.y)],
                    |point| {
                        let [x, y] = self.project_precise(point, rect)?;
                        let depth = if self.kind == ViewKind::Perspective {
                            self.view_depth(point)
                        } else {
                            1.0
                        };
                        Some([x, y, depth])
                    },
                )
            })
        } else {
            None
        };
        let ortho_z = z_ortho.is_some_and(|(_, z_distance)| {
            xy_ortho
                .and_then(|point| self.project_precise(point, rect))
                .is_none_or(|[x, y]| {
                    z_distance + 1e-6 < (x - Real::from(pointer.x)).hypot(y - Real::from(pointer.y))
                })
        });
        let ortho_point = if ortho_z {
            z_ortho.map(|(point, _)| point)
        } else {
            xy_ortho
        };
        let track = if object_snap.is_none() && ortho_point.is_none() && input.smart_track {
            raw_point.zip(input.anchor).and_then(|(cursor, anchor)| {
                viboceros_drafting::plane::orthogonal_track_projected(
                    cursor,
                    anchor,
                    plane,
                    [Real::from(pointer.x), Real::from(pointer.y)],
                    Real::from(TRACK_CAPTURE_PIXELS),
                    |point| {
                        self.project(point, rect)
                            .map(|p| [Real::from(p.x), Real::from(p.y)])
                    },
                )
                .ok()
                .flatten()
            })
        } else {
            None
        };
        let grid_point = if input.grid_snap {
            raw_point.and_then(|p| {
                viboceros_drafting::plane::snap_to_grid(p, plane, self.grid.snap_spacing).ok()
            })
        } else {
            None
        };
        let snapped_point = if let Some(snap) = object_snap {
            let point = snap.point();
            Some(if let Some(plane) = input.snap_projection {
                let [x, y] = plane.projected_coordinates_of(point).ok()?;
                plane.point_at([x, y, 0.]).ok()?
            } else {
                point
            })
        } else {
            None
        };
        let point = snapped_point
            .or(ortho_point)
            .or_else(|| track.map(OrthogonalTrack::point))
            .or(grid_point)
            .or(raw_point)?;
        Some(DraftingCursor {
            pointer,
            source_point: point,
            point,
            object_snap,
            track,
            ortho: ortho_point.is_some(),
            ortho_z,
            grid_snapped: object_snap.is_none()
                && ortho_point.is_none()
                && track.is_none()
                && grid_point.is_some(),
        })
    }

    #[cfg(test)]
    pub(super) fn snap_to_grid(&self, point: Point3) -> Option<Point3> {
        viboceros_drafting::plane::snap_to_grid(
            point,
            self.construction_plane(),
            self.grid.snap_spacing,
        )
        .ok()
    }

    pub(super) fn paint_draft_points(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        points: &[Point3],
    ) {
        for vertices in points.windows(2) {
            if let (Some(start), Some(end)) = (
                self.project(vertices[0], rect),
                self.project(vertices[1], rect),
            ) {
                painter.line_segment([start, end], Stroke::new(1.5, Color32::from_gray(80)));
            }
        }
        // Keep even a single accepted point visible while typing elsewhere.
        for point in points {
            if let Some(position) = self.project(*point, rect) {
                painter.circle_filled(position, 2.5, Color32::from_gray(80));
            }
        }
    }

    pub(super) fn paint_drafting(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        input: DraftingInput,
        cursor: DraftingCursor,
    ) {
        self.paint_drafting_with_rubber_band(painter, rect, input, cursor, true);
    }

    pub(super) fn paint_drafting_with_rubber_band(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        input: DraftingInput,
        cursor: DraftingCursor,
        rubber_band: bool,
    ) {
        const TRACK_COLOR: Color32 = Color32::from_rgb(15, 155, 190);
        const GRID_COLOR: Color32 = Color32::from_rgb(80, 120, 45);

        if let Some(track) = cursor.track
            && let Some(anchor_point) = input.anchor
            && let Some(anchor) = self.project(anchor_point, rect)
        {
            let stroke = Stroke::new(1.0, TRACK_COLOR);
            let plane = self.construction_plane().with_origin(anchor_point);
            for (axis, coordinate) in [
                (TrackAxis::Horizontal, [1.0, 0.0, 0.0]),
                (TrackAxis::Vertical, [0.0, 1.0, 0.0]),
            ] {
                if (track.axis() == axis || track.axis() == TrackAxis::Both)
                    && let Ok(point) = plane.point_at(coordinate)
                    && let Some(projected) = self.project(point, rect)
                    && let Some(segment) = clip_drafting_line(anchor, projected, rect, true)
                {
                    painter.extend(egui::Shape::dashed_line(&segment, stroke, 6.0, 4.0));
                }
            }
        }

        if rubber_band
            && let Some(anchor) = input.anchor.and_then(|point| self.project(point, rect))
            && let Some(target) = self.project(cursor.point, rect)
            && let Some(segment) = clip_drafting_line(anchor, target, rect, false)
        {
            painter.extend(egui::Shape::dashed_line(
                &segment,
                Stroke::new(1.25, Color32::from_gray(80)),
                7.0,
                4.0,
            ));
        }

        if let (Some(anchor), Some(reference)) = (
            input.anchor.and_then(|point| self.project(point, rect)),
            input.reference.and_then(|point| self.project(point, rect)),
        ) {
            const REFERENCE_COLOR: Color32 = Color32::from_rgb(125, 80, 180);
            if let Some(segment) = clip_drafting_line(anchor, reference, rect, false) {
                painter.extend(egui::Shape::dashed_line(
                    &segment,
                    Stroke::new(1.5, REFERENCE_COLOR),
                    5.0,
                    3.0,
                ));
            }
            painter.circle_stroke(reference, 5.0, Stroke::new(1.25, REFERENCE_COLOR));
            painter.text(
                reference + Vec2::new(8.0, -8.0),
                Align2::LEFT_BOTTOM,
                "Reference",
                FontId::proportional(11.0),
                REFERENCE_COLOR,
            );
        }

        let target = if cursor.object_snap.is_some() {
            // A camera-plane target has no finite image; keep its label and
            // coordinates at the pointer instead of hiding an admitted snap.
            self.project_snap_target(cursor.point, rect)
                .unwrap_or(cursor.pointer)
        } else {
            let Some(target) = self.project(cursor.point, rect) else {
                return;
            };
            target
        };
        let marker_color = if cursor.object_snap.is_some() {
            SNAP_COLOR
        } else if cursor.track.is_some() || cursor.ortho {
            TRACK_COLOR
        } else if cursor.grid_snapped {
            GRID_COLOR
        } else {
            Color32::from_gray(80)
        };
        painter.line_segment(
            [target - Vec2::new(6.0, 0.0), target + Vec2::new(6.0, 0.0)],
            Stroke::new(1.25, marker_color),
        );
        painter.line_segment(
            [target - Vec2::new(0.0, 6.0), target + Vec2::new(0.0, 6.0)],
            Stroke::new(1.25, marker_color),
        );

        let snap_label = cursor
            .object_snap
            .map(|snap| snap.kind().label())
            .or_else(|| cursor.track.map(|track| track.axis().label()))
            .or(cursor.ortho_z.then_some("Ortho Z"))
            .or(cursor.ortho.then_some("Ortho"))
            .or(cursor.grid_snapped.then_some("Grid"));
        if let Some(label) = snap_label {
            painter.text(
                target + Vec2::new(9.0, -8.0),
                Align2::LEFT_BOTTOM,
                label,
                FontId::proportional(12.0),
                marker_color,
            );
        }
        painter.text(
            cursor.pointer + Vec2::new(12.0, 14.0),
            Align2::LEFT_TOP,
            format!(
                "{:.3}, {:.3}, {:.3}",
                cursor.point.x(),
                cursor.point.y(),
                cursor.point.z()
            ),
            FontId::monospace(11.0),
            Color32::from_gray(75),
        );
    }
}

/// Bound dash tessellation to the viewport; point-sized guides are not drawn.
pub(super) fn clip_drafting_line(
    start: Pos2,
    end: Pos2,
    rect: Rect,
    extend: bool,
) -> Option<[Pos2; 2]> {
    if start == end || !rect.is_positive() {
        return None;
    }
    super::screen::clip_line_to_rect(start, end, rect, extend)
}

#[cfg(test)]
mod block_tests;
#[cfg(test)]
mod center_tests;
#[cfg(test)]
mod clipping_tests;
#[cfg(test)]
mod intersection_tests;
#[cfg(test)]
mod mesh_tests;
#[cfg(test)]
mod mid_tests;
#[cfg(test)]
mod near_tests;
