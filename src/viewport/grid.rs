//! Finite construction grid in CPlane coordinates.
use super::drafting::clip_drafting_line;
use super::*;

#[cfg(test)]
mod tests;

// Fade each family independently as its lines become too dense to distinguish.
const FADE_OUT: Real = 3.;
const FULL_OPACITY: Real = 8.;

/// Screen separation between consecutive lines, in units of the current
/// family (minor or major). Parallel lines have a constant gap. In perspective
/// the gap decreases as the lines approach the horizon.
enum LineSpacing {
    Parallel(Real),
    Perspective {
        focal: Real,
        height: Real,
        center: Real,
    },
}

impl LineSpacing {
    fn gap(&self, index: Real) -> Real {
        match *self {
            Self::Parallel(gap) => gap,
            // Project the change of angle atan((index - center) / height)
            // in the plane perpendicular to the lines.
            Self::Perspective {
                focal,
                height,
                center,
            } => focal * height / (height * height + (index - center).powi(2)),
        }
    }

    fn visible_indices(
        &self,
        mut first: i64,
        mut last: i64,
    ) -> Option<std::ops::RangeInclusive<i64>> {
        match *self {
            Self::Parallel(gap) => {
                if gap <= FADE_OUT {
                    return None;
                }
            }
            Self::Perspective {
                focal,
                height,
                center,
            } => {
                // Solve gap(i) > FADE_OUT to avoid scanning an entire large
                // grid even when the viewport straddles the horizon.
                let reach = (height * (focal / FADE_OUT - height)).sqrt();
                if !reach.is_finite() || reach == 0. {
                    return None;
                }
                first = first.max((center - reach).ceil() as i64);
                last = last.min((center + reach).floor() as i64);
            }
        }
        Some(first..=last)
    }
}

impl Viewport {
    pub(super) fn paint_grid(&self, painter: &egui::Painter, rect: Rect) {
        let extent = Real::from(self.grid.line_count) * self.grid.minor_spacing;
        if self.grid.show_grid && extent > 0. && extent.is_finite() && rect.is_positive() {
            self.paint_grid_lines(painter, rect, extent);
        }
        if self.grid.show_axes && extent.is_finite() {
            let horizontal_color = Color32::from_rgb(190, 65, 65);
            let vertical_color = Color32::from_rgb(60, 145, 75);
            self.paint_grid_line(
                painter,
                rect,
                self.grid_point(-extent, 0.0),
                self.grid_point(extent, 0.0),
                Stroke::new(1.5, horizontal_color),
            );
            self.paint_grid_line(
                painter,
                rect,
                self.grid_point(0.0, -extent),
                self.grid_point(0.0, extent),
                Stroke::new(1.5, vertical_color),
            );
        }
        if self.grid.show_world_axes {
            self.paint_world_axes_icon(painter, rect);
        }
    }

    fn paint_grid_lines(&self, painter: &egui::Painter, rect: Rect, extent: Real) {
        let plane = self.construction_plane();
        let major = i64::from(self.grid.major_interval);
        let count = i64::from(self.grid.line_count);

        // Project the four corners onto the construction plane. If some rays
        // miss it, the perspective spacing test below still bounds the work.
        let corners = screen::rect_corners(rect).map(|corner| {
            self.unproject_drafting_plane(corner, rect, None)
                .and_then(|p| plane.projected_coordinates_of(p).ok())
        });
        let (_, _, forward) = self.screen_axes();
        let local_eye = (self.target - NaVector3::from(plane.origin().to_array()))
            - forward * self.perspective_camera_distance;
        let [x, y, normal] = plane
            .axes()
            .map(|axis| NaVector3::from(axis.as_vector().to_array()));
        let height = local_eye.dot(&normal).abs();

        for (axis, direction) in [x, y].into_iter().enumerate() {
            let (min, max, units_per_point) = match corners {
                [Some(a), Some(b), Some(c), Some(d)] => {
                    let values = [a[axis], b[axis], c[axis], d[axis]];
                    let min = values.into_iter().fold(Real::INFINITY, Real::min);
                    let max = values.into_iter().fold(Real::NEG_INFINITY, Real::max);
                    // Parallel projection is affine, including on a tilted CPlane.
                    let dx = (b[axis] - a[axis]) / Real::from(rect.width());
                    let dy = (d[axis] - a[axis]) / Real::from(rect.height());
                    (min, max, dx.hypot(dy))
                }
                _ if self.kind.is_parallel() => return,
                _ => (-extent, extent, 0.),
            };
            for is_major in [false, true] {
                let (interval, width, gray) = if is_major {
                    (major, 1.25, 170)
                } else {
                    (1, 1., 218)
                };
                if interval == 0 || interval > count || (!is_major && major == 1) {
                    continue;
                }
                let spacing = self.grid.minor_spacing * interval as Real;
                let limit = count / interval;
                let first = ((min / spacing).floor() as i64).max(-limit);
                let last = ((max / spacing).ceil() as i64).min(limit);
                let projection = if self.kind.is_parallel() {
                    LineSpacing::Parallel(spacing / units_per_point)
                } else {
                    LineSpacing::Perspective {
                        focal: self.perspective_focal_length_pixels(rect),
                        height: height / spacing,
                        center: local_eye.dot(&direction) / spacing,
                    }
                };
                let Some(indices) = projection.visible_indices(first, last) else {
                    continue;
                };
                for i in indices {
                    let index = i * interval;
                    if index == 0 || (!is_major && major > 0 && index % major == 0) {
                        continue;
                    }
                    let gap = projection.gap(i as Real);
                    let alpha = ((gap - FADE_OUT) / (FULL_OPACITY - FADE_OUT)).clamp(0., 1.) as f32;
                    let color = Color32::from_gray(gray).gamma_multiply(alpha);
                    let coordinate = index as Real * self.grid.minor_spacing;
                    let point = |end| {
                        if axis == 0 {
                            self.grid_point(coordinate, end)
                        } else {
                            self.grid_point(end, coordinate)
                        }
                    };
                    self.paint_grid_line(
                        painter,
                        rect,
                        point(-extent),
                        point(extent),
                        Stroke::new(width, color),
                    );
                }
            }
        }
    }

    fn paint_world_axes_icon(&self, painter: &egui::Painter, rect: Rect) {
        let anchor = Pos2::new(rect.left() + 22.0, rect.bottom() - 22.0);
        for (label, direction, color) in [
            (
                "X",
                Vector3::try_new(1.0, 0.0, 0.0).unwrap(),
                Color32::from_rgb(190, 65, 65),
            ),
            (
                "Y",
                Vector3::try_new(0.0, 1.0, 0.0).unwrap(),
                Color32::from_rgb(60, 145, 75),
            ),
            (
                "Z",
                Vector3::try_new(0.0, 0.0, 1.0).unwrap(),
                Color32::from_rgb(65, 100, 185),
            ),
        ] {
            if let Some(tip) = self.world_axis_icon_tip(anchor, direction) {
                painter.line_segment([anchor, tip], Stroke::new(1.5, color));
                painter.text(
                    tip,
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(9.0),
                    color,
                );
            } else {
                painter.circle_stroke(anchor, 3.0, Stroke::new(1.5, color));
                painter.text(
                    anchor + Vec2::new(0.0, -9.0),
                    Align2::CENTER_CENTER,
                    label,
                    FontId::proportional(9.0),
                    color,
                );
            }
        }
    }

    fn world_axis_icon_tip(&self, anchor: Pos2, direction: Vector3) -> Option<Pos2> {
        let (right, up, _) = self.screen_axes();
        let direction = NaVector3::from(direction.to_array());
        let x = direction.dot(&right);
        let y = direction.dot(&up);
        let length = x.hypot(y);
        (length.is_finite() && length > 1e-8)
            .then(|| anchor + 13.0 * Vec2::new((x / length) as f32, (-y / length) as f32))
    }

    pub(super) fn grid_point(&self, horizontal: Real, vertical: Real) -> Option<Point3> {
        self.construction_plane()
            .point_at([horizontal, vertical, 0.0])
            .ok()
    }

    fn paint_grid_line(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        start: Option<Point3>,
        end: Option<Point3>,
        stroke: Stroke,
    ) {
        if let (Some(start), Some(end)) = (start, end)
            && let Some(segment) = self.grid_segment(rect, start, end)
        {
            painter.line_segment(segment, stroke);
        }
    }

    // Clip in model space first: a camera-crossing grid line still has a
    // visible part. Then bound its screen coordinates before egui tessellates
    // the stroke, avoiding enormous near-plane endpoints and lost precision.
    fn grid_segment(&self, rect: Rect, start: Point3, end: Point3) -> Option<[Pos2; 2]> {
        let [start, end] = self.project_segment(start, end, rect)?;
        clip_drafting_line(start, end, rect, false)
    }
}
