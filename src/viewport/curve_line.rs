//! Curve endpoint snaps and previews for the shared curve-contact getter.
use super::picking::PickHit;
use super::*;
use viboceros_command::line::curve_input::Input;

/// A contact is fixed in model space when the pointer is released. Zooming,
/// moving over the menu or activating another view cannot change the branch.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct CurveContact {
    pub object: ObjectId,
    pub edge: Option<usize>,
    pub point: Point3,
    pub source: viboceros_document::GeometrySnapshot,
}

impl Viewport {
    pub(super) fn curve_contacts(
        &self,
        pointer: Pos2,
        rect: Rect,
        doc: &Document,
        all_ties: bool,
    ) -> Vec<CurveContact> {
        let mut hits = Vec::new();
        let mut consider = |object, edge, segments: &[[Point3; 2]]| {
            let distance = segments
                .iter()
                .map(|&[a, b]| self.selection_line_distance(pointer, a, b, rect))
                .fold(f32::INFINITY, f32::min);
            if distance <= PICK_CAPTURE_PIXELS {
                hits.push((PickHit::screen(1, distance), object, edge));
            }
        };
        for object in doc.selectable_objects() {
            let curve = ObjectSelectionFilter::Curves.accepts_object(object);
            if !curve
                && !matches!(
                    object.geometry(),
                    Geometry::Brep(_) | Geometry::NurbsSurface(_)
                )
            {
                continue;
            }
            let display = self.display_cache.borrow_mut().get(
                object,
                doc.tolerance(),
                doc.subd_control_net(),
            );
            if curve {
                consider(object.id(), None, display.wires());
            } else {
                for (edge, segments) in display.edges().iter().enumerate() {
                    consider(object.id(), Some(edge), segments);
                }
            }
        }
        hits.sort_by(|a, b| a.0.rank(b.0));
        let mut best = None;
        let mut contacts = Vec::new();
        for (hit, object, edge) in hits {
            if best.is_some_and(|first| !hit.is_ambiguous_with(first)) {
                break;
            }
            let source = doc.object(object).unwrap().geometry_snapshot();
            if let Some(point) = self.curve_pick_point(source, edge, pointer, doc.tolerance()) {
                contacts.push(CurveContact {
                    object,
                    edge,
                    point,
                    source: source.clone(),
                });
                if !all_ties {
                    break;
                }
                best.get_or_insert(hit);
            }
        }
        contacts
    }

    pub(super) fn paint_curve_line(
        &self,
        painter: &egui::Painter,
        rect: Rect,
        doc: &Document,
        getter: &Input,
        cursor: Option<Point3>,
        hit: Option<&CurveContact>,
    ) {
        if let Some(anchor) = getter.anchor() {
            self.paint_draft_points(painter, rect, &[anchor]);
        }
        let definition = if let Some(hit) = hit {
            getter
                .clone()
                .pick_curve(doc, hit.object, hit.edge, hit.point)
                .ok()
                .flatten()
        } else {
            cursor.and_then(|p| getter.preview(p))
        };
        if let Some(d) = definition
            && let (Some(a), Some(b)) = (
                self.project_selection_point(d.line.start(), rect),
                self.project_selection_point(d.line.end(), rect),
            )
        {
            painter.circle_filled(b, 3.5, SNAP_COLOR);
            painter.line_segment([a, b], Stroke::new(2., Color32::from_rgb(20, 115, 190)));
        }
    }
}
