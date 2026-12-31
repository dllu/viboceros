//! Route typed and picked points through the same interactive command state.

use super::*;
use viboceros_drafting::{
    PointConstraintInput, PointConstraintState, PointFilter, PointFilterSession, PointInput,
};

/// Curve's point prompt uses a fixed coordinate-wise comparison, not model
/// distance tolerance. Private Rhino probes check the inclusive 2^-32 boundary
/// and diagonal offsets (see docs/control-point-threshold-measurement.json).
pub(super) fn coincident_curve_controls(first: Point3, second: Point3) -> bool {
    const ZERO_TOLERANCE: f64 = 2.3283064365386963e-10; // 2^-32
    (first.x() - second.x()).abs() <= ZERO_TOLERANCE
        && (first.y() - second.y()).abs() <= ZERO_TOLERANCE
        && (first.z() - second.z()).abs() <= ZERO_TOLERANCE
}

impl VibocerosApp {
    pub(super) fn try_continue_point_constraint(&mut self, input: &str) -> bool {
        let Some(parsed) = PointConstraintInput::parse_with_units(input, self.document.units())
        else {
            return false;
        };
        if (self.active_command.is_none()
            && !self
                .refinement_prompt
                .as_ref()
                .is_some_and(refinement::Prompt::wants_point)
            && self.select_uv_prompt.as_ref().is_none_or(|p| p.selecting()))
            || self.plane_prompt.is_some()
        {
            return false;
        }
        let constraint = match parsed {
            Ok(value) => value,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return true;
            }
        };
        let anchor = if self
            .active_command
            .is_some_and(InteractiveCommand::collects_curve_points)
        {
            self.curve_points.last().copied()
        } else {
            self.arc_length_session
                .and_then(|s| s.first)
                .or_else(|| self.maelstrom_circle_anchor())
                .or_else(|| self.distribute_session.as_ref()?.anchor())
                .or_else(|| self.polyline_session.as_ref()?.input.anchor())
                .or_else(|| self.sweep_axis_origin())
                .or_else(|| self.active_command.and_then(InteractiveCommand::anchor))
                .or(self.last_point.filter(|_| {
                    self.refinement_prompt.is_some() || self.select_uv_prompt.is_some()
                }))
        };
        let Some(anchor) = anchor else {
            self.push_log("Error: distance and angle constraints require a previous point".into());
            return true;
        };
        let plane = self.viewports[self.active_viewport].construction_plane();
        let mut state = self.point_constraint.unwrap_or_else(|| {
            self.paraboloid_session
                .as_ref()
                .and_then(|s| s.input.point_constraint(plane))
                .unwrap_or_else(|| {
                    let state = PointConstraintState::new(anchor, plane);
                    self.pyramid_session
                        .as_ref()
                        .and_then(|session| session.input.mouse_plane())
                        .or_else(|| self.polygon_session.as_ref()?.input.mouse_plane())
                        .map_or(state, |base| state.with_distance_plane(base.z_axis()))
                })
        });
        match state.set(constraint, plane) {
            Ok(()) => {
                self.point_constraint = Some(state);
                self.command_input.clear();
                self.push_log(format!("Constraint: {input}"));
            }
            Err(error) => self.push_log(format!("Error: {error}")),
        }
        true
    }

    pub(super) fn try_continue_point_filter(&mut self, input: &str) -> bool {
        let Some(filter) = PointFilter::parse(input) else {
            return false;
        };
        if (self.active_command.is_none()
            && !self
                .refinement_prompt
                .as_ref()
                .is_some_and(refinement::Prompt::wants_point)
            && self.select_uv_prompt.as_ref().is_none_or(|p| p.selecting()))
            || self.active_command == Some(InteractiveCommand::DomainFace)
            || self.plane_prompt.is_some()
        {
            return false;
        }
        if self.point_filter.is_some() {
            self.push_log("Error: finish the current filtered point first".into());
        } else {
            self.point_filter = Some(PointFilterSession::new(
                filter,
                self.viewports[self.active_viewport].construction_plane(),
            ));
            self.push_log(format!("{input}: pick a coordinate source"));
            self.command_input.clear();
        }
        true
    }

    pub(super) fn try_continue_point_input(&mut self, input: &str) -> bool {
        if input
            .split_whitespace()
            .next()
            .is_some_and(|name| self.commands.recognizes(name))
        {
            return false;
        }
        let Some(parsed) = PointInput::parse_with_units(input, self.document.units()) else {
            return false;
        };
        let point = parsed.and_then(|input| {
            input.resolve(
                self.viewports[self.active_viewport].construction_plane(),
                self.distribute_session
                    .as_ref()
                    .and_then(|s| s.anchor())
                    .or_else(|| self.offset_mesh_session.as_ref()?.anchor())
                    .or_else(|| self.catenary_session.as_ref()?.input.relative_base())
                    .or_else(|| {
                        self.spiral_session
                            .as_ref()
                            .and_then(|s| s.input.relative_base())
                    })
                    .or_else(|| {
                        self.paraboloid_session
                            .as_ref()
                            .and_then(|s| s.input.anchor())
                    })
                    .or_else(|| self.polyline_session.as_ref()?.input.anchor())
                    .or_else(|| self.polygon_session.as_ref()?.input.anchor())
                    .or_else(|| self.pyramid_session.as_ref()?.input.anchor())
                    .or_else(|| {
                        self.tapered_distance_constraint()
                            .map(|constraint| constraint.anchor)
                    })
                    .or_else(|| {
                        let input = self.solid_axial_session.as_ref()?.input;
                        (input.kind == viboceros_command::solid_axial::Kind::Tube)
                            .then(|| input.anchor())
                            .flatten()
                    })
                    .or_else(|| self.sweep_axis_origin())
                    .or(self.last_point),
            )
        });
        match point {
            Ok(point) => {
                self.push_log(format!("> {input}"));
                self.accept_filtered_drafting_point(point, true);
            }
            Err(error) => self.push_log(format!("Error: {error}")),
        }
        true
    }

    pub(super) fn accept_filtered_drafting_point(&mut self, point: Point3, typed: bool) -> bool {
        self.accept_filtered_point_source(point, typed, None)
    }
    pub(super) fn accept_filtered_drafting_snap(
        &mut self,
        point: Point3,
        snap: Option<viboceros_drafting::ObjectSnap>,
    ) -> bool {
        self.accept_filtered_point_source(point, false, snap)
    }
    fn accept_filtered_point_source(
        &mut self,
        point: Point3,
        typed: bool,
        snap: Option<viboceros_drafting::ObjectSnap>,
    ) -> bool {
        if self.set_view_prompt.is_some() {
            return false;
        }
        let point = if let Some(session) = self.point_filter.as_mut() {
            match session.offer_point(point) {
                Ok(None) => {
                    self.snaps.model_override = None;
                    self.command_input.clear();
                    self.push_log("Filter coordinate captured; pick remaining coordinates".into());
                    return true;
                }
                Ok(Some(point)) => point,
                Err(error) => {
                    self.push_log(format!("Error: {error}"));
                    return false;
                }
            }
        } else {
            point
        };
        let point = match self.point_constraint.map_or(Ok(point), |state| {
            if typed {
                state.apply_typed(point)
            } else {
                state.apply_cursor(point)
            }
        }) {
            Ok(point) => point,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        let point = if !typed {
            match self
                .affine_preview()
                .and_then(|p| p.definition.mouse_line(self.document.tolerance()))
                .map_or(Ok(point), |line| line.resolve(point))
            {
                Ok(point) => point,
                Err(error) => {
                    self.push_log(format!("Error: {error}"));
                    return false;
                }
            }
        } else {
            point
        };
        let point = if typed && self.point_filter.is_none() && self.point_constraint.is_none() {
            self.polyline_session
                .as_ref()
                .and_then(|session| {
                    self.viewports[self.active_viewport].resolve_polyline_point(
                        crate::viewport::PolylinePreview {
                            input: &session.input,
                            direction_lock: session.direction_lock,
                        },
                        point,
                    )
                })
                .unwrap_or(point)
        } else {
            point
        };
        self.accept_drafting_point_with_translation(point, true, snap, typed)
    }

    pub(super) fn accept_drafting_point(&mut self, point: Point3) -> bool {
        self.accept_drafting_point_with_translation(point, true, None, false)
    }

    pub(super) fn accept_resolved_translation_point(&mut self, point: Point3) -> bool {
        self.accept_drafting_point_with_translation(point, false, None, false)
    }

    fn accept_drafting_point_with_translation(
        &mut self,
        point: Point3,
        resolve_translation: bool,
        snap: Option<viboceros_drafting::ObjectSnap>,
        typed: bool,
    ) -> bool {
        if self.set_view_prompt.is_some() {
            return false;
        }
        if self.plane_prompt.is_none()
            && let Some(accepted) = self.accept_nested_measurement_point(point)
        {
            return accepted;
        }
        let point = match resolve_translation
            .then(|| self.translation_constraint())
            .flatten()
            .map_or(Ok(point), |constraint| constraint.resolve(point))
        {
            Ok(point) => point,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        let point = match self.resolve_array_curve_surface_point(point) {
            Ok(p) => p,
            Err(e) => {
                self.push_log(format!("Error: {e}"));
                return false;
            }
        };
        let point = match self.resolve_orient_edge_point(point) {
            Ok(p) => p,
            Err(e) => {
                self.push_log(format!("Error: {e}"));
                return false;
            }
        };
        let point = match self.resolve_orient_curve_point(point) {
            Ok(point) => point,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        let point = match self.resolve_orient_surface_point(point) {
            Ok(p) => p,
            Err(e) => {
                self.push_log(format!("Error: {e}"));
                return false;
            }
        };
        let point = match self.resolve_conic_point(point) {
            Ok(p) => p,
            Err(e) => {
                self.push_log(format!("Error: {e}"));
                return false;
            }
        };
        let point = match self
            .arc_extension_session
            .as_ref()
            .map_or(Ok(point), |s| s.input.resolve_point(point))
        {
            Ok(p) => p,
            Err(e) => {
                self.push_log(format!("Error: {e}"));
                return false;
            }
        };
        let point = match self.resolve_circle_around_point(point) {
            Ok(point) => point,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        let point = match self.resolve_ellipse_point(point) {
            Ok(point) => point,
            Err(error) => {
                self.push_log(format!("Error: {error}"));
                return false;
            }
        };
        if self.plane_prompt.is_none()
            && let Some(projected) = self.project_sweep_two_rail_slash_point(point)
        {
            return match projected {
                Ok((rail, point)) => self.accept_drafting_slash(rail, point),
                Err(error) => {
                    self.push_log(format!("Error: {error}"));
                    false
                }
            };
        }
        let plane = self.viewports[self.active_viewport].construction_plane();
        let tangent_coordinate = typed
            .then(|| self.accept_maelstrom_tangent_coordinate(point))
            .flatten();
        let accepted = tangent_coordinate.unwrap_or_else(|| {
            self.apply_drafting_point_with_snap(point, snap.filter(|s| s.point() == point))
        });
        if accepted {
            self.record_drafting_point(plane, point);
            true
        } else {
            false
        }
    }

    pub(super) fn accept_drafting_slash(&mut self, rail: usize, point: Point3) -> bool {
        let plane = self.viewports[self.active_viewport].construction_plane();
        if self.accept_sweep_two_rail_slash_point(rail, point) {
            self.record_drafting_point(plane, point);
            true
        } else {
            false
        }
    }

    fn record_drafting_point(&mut self, plane: Frame3, point: Point3) {
        self.snaps.model_override = None;
        if self.active_command.is_some()
            && self.arc_length_session.is_none()
            && self.arc_extension_session.as_ref().is_none_or(|s| {
                !s.input.wants_center() && !s.input.sweep().is_some_and(|s| s.requests_length())
            })
            && self
                .arc_tilted_session
                .as_ref()
                .is_none_or(|s| !s.input.requests_orientation() && !s.input.requests_length())
        {
            self.drafting_plane.get_or_insert(plane);
        }
        self.last_point = Some(
            self.line_accepted_point
                .take()
                .or_else(|| self.polyline_session.as_ref()?.input.anchor())
                .unwrap_or(point),
        );
        self.point_filter = None;
        self.point_constraint = None;
        self.command_input.clear();
        if let Some(hint) = self.transform_default_hint() {
            self.push_log(hint);
        }
        self.command_file_point_accepted();
    }
}

pub(super) fn plane_radius_exceeds_tolerance(
    plane: Frame3,
    center: Point3,
    point: Point3,
    tolerance: Tolerance,
) -> bool {
    plane
        .with_origin(center)
        .coordinates_of(point)
        .is_ok_and(|[x, y, _]| x.hypot(y) > tolerance.absolute())
}

pub(super) fn plane_rectangle_exceeds_tolerance(
    plane: Frame3,
    first: Point3,
    opposite: Point3,
    tolerance: Tolerance,
) -> bool {
    plane
        .with_origin(first)
        .coordinates_of(opposite)
        .is_ok_and(|[x, y, _]| x.abs() > tolerance.absolute() && y.abs() > tolerance.absolute())
}
