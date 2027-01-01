//! Query the current construction stage. Copyable getters are tested in
//! isolation so option admission stays in the geometry command's parser.
use super::*;

const SIZE: &[&str] = &["Radius", "Diameter", "Circumference", "Area"];
const ROUND: &[&str] = &[
    "2Point",
    "3Point",
    "4Point",
    "Vertical",
    "Radius",
    "Diameter",
    "Circumference",
    "Area",
    "Orientation",
    "DirectionConstraint",
    "BothSides",
    "Solid",
    "None",
    "AroundCurve",
    "WallThickness",
    "FixInnerDimension",
    "AroundFaces",
    "VerticalFaces",
    "Cap",
    "Quad",
    "Tri",
];
const RECTANGLE: &[&str] = &[
    "Center",
    "3Point",
    "Vertical",
    "AroundCurve",
    "EdgeMidpoint",
    "Diagonal",
    "Cube",
    "Rounded",
    "Corner=Arc",
    "Corner=Conic",
];

impl VibocerosApp {
    pub(super) fn construction_modes(&self, command: Cmd, modes: &mut Options) {
        if let Some(s) = &self.tangent_session {
            if s.support.is_none() {
                modes.add(s.input.available_options());
            }
        } else if let Some(s) = &self.arc_blend_session {
            modes.add(s.mode_options());
        } else if let Some(s) = &self.curve_line {
            if s.binding.is_none() {
                modes.add(s.input.available_options());
            }
        } else if let Some(input) = self.line_input {
            use viboceros_command::line::Mode;
            modes.add(&[if input.both_sides() {
                "BothSides=No"
            } else {
                "BothSides"
            }]);
            if input.mode() == Mode::Default && input.anchor().is_none() {
                modes.add(&[
                    "Tangent",
                    "Perpendicular",
                    "Vertical",
                    "FourPoint",
                    "Angled",
                    "Extension",
                    "Normal",
                    "Bisector",
                ]);
            }
            if input.wants_normal_origin() {
                modes.add(&["IgnoreTrims"]);
            }
        } else if let Some(s) = &self.polyline_session {
            modes.add(s.input.available_options());
        } else if self.circle_around_session.is_some() {
            if matches!(command, Cmd::CircleAround { center: Some(_) }) {
                modes.add(SIZE);
            }
        } else if let Some(s) = &self.circle_deform_session {
            if s.input.at_start() {
                modes.add(&["Tangent", "FitPoints", "AroundCurve"]);
            }
            modes.allowed(&["Degree", "PointCount"], |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
            modes.allowed(ROUND, |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.arc_tilted_session {
            modes.allowed(
                &[
                    "Length",
                    "Direction=Clockwise",
                    "Direction=Counterclockwise",
                ],
                |word| {
                    let mut next = s.input;
                    next.option(word)
                },
            );
        } else if let Some(s) = &self.arc_extension_session {
            if !s.input.wants_curve() && !s.input.wants_center() && s.input.sweep().is_none() {
                modes.add(&["Center"]);
            }
        } else if let Some(s) = &self.ellipse_session {
            if !s.waiting_for_topology()
                && s.cursor_curve().is_none()
                && !s.input.point_count_pending()
                && self
                    .subd_ellipsoid_session
                    .as_ref()
                    .is_none_or(|base| !base.input.pending_value())
            {
                modes.allowed(
                    &[
                        "Default",
                        "Vertical",
                        "Corner",
                        "Diameter",
                        "FromFoci",
                        "AroundCurve",
                        "Deformable",
                        "MarkFoci",
                        "PointCount",
                    ],
                    |word| {
                        let mut next = s.input;
                        let allowed = if s.ellipsoid_output().is_some() {
                            viboceros_command::ellipsoid::base_option(&mut next, word)
                                .unwrap_or(false)
                        } else {
                            self.subd_ellipsoid_session
                                .as_ref()
                                .is_none_or(|base| !base.input.unsupported_option(word))
                                && next.option(word).unwrap_or(false)
                        };
                        allowed && next != s.input
                    },
                );
            }
        } else if let Some(s) = &self.rectangle_primitive_session {
            modes.allowed(RECTANGLE, |word| s.accepts_mode(word));
            modes.add(s.count_options());
        } else if let Some(s) = self.rectangle_getter() {
            if s.cursor_curve().is_none() {
                modes.allowed(RECTANGLE, |word| {
                    let mut next = s.input;
                    next.option(word) && next != s.input
                });
            }
        } else if let Some(s) = &self.polygon_session {
            modes.allowed(
                &[
                    "NumSides",
                    "Star",
                    "Edge",
                    "Mode",
                    "Vertical",
                    "AroundCurve",
                    "Flip",
                ],
                |word| {
                    let mut input = s.input;
                    input.option(word).unwrap_or(false)
                },
            );
        } else if let Some(s) = &self.pyramid_session {
            modes.allowed(
                &[
                    "NumSides",
                    "Star",
                    "Edge",
                    "Mode",
                    "Solid",
                    "DirectionConstraint",
                    "Flip",
                    "Vertical",
                    "None",
                    "AroundCurve",
                ],
                |word| {
                    let mut input = s.input;
                    input.option(word).unwrap_or(false)
                },
            );
        } else if let Some(s) = &self.solid_axial_session {
            if s.input.at_start() {
                modes.add(&["Tangent", "FitPoints"]);
            }
            modes.allowed(ROUND, |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.torus_session {
            if s.input.at_start() {
                modes.add(&["Tangent", "FitPoints", "AroundCurve"]);
            }
            modes.allowed(ROUND, |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.subd_axial_session {
            if s.input.at_start() {
                modes.add(&["Tangent", "FitPoints"]);
            }
            modes.allowed(ROUND, |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.subd_sphere_session {
            if s.input.at_start() {
                modes.add(&["Tangent", "FitPoints", "AroundCurve"]);
            }
            modes.allowed(ROUND, |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.spiral_session {
            use viboceros_command::spiral_input::{Axis, Kind, Slot};
            if s.pending.is_none() {
                let axis = s.input.axis();
                if matches!(s.input.slot(), Slot::Start | Slot::Rail) {
                    modes.add(&["Vertical", "AroundCurve"]);
                    if s.input.kind() == Kind::Spiral {
                        modes.add(&["Flat"]);
                    }
                }
                modes.add(&[
                    "Turns",
                    "ReverseTwist",
                    if s.input.options().diameter {
                        "Radius"
                    } else {
                        "Diameter"
                    },
                ]);
                if axis != Axis::Flat {
                    modes.add(&["Pitch", "Mode"]);
                }
                if axis == Axis::AroundCurve {
                    modes.add(&["NumPointsPerTurn"]);
                }
            }
        } else if let Some(s) = &self.catenary_session {
            match s.pending {
                Some("Mode") => modes.add(&["ThroughPoint", "Length", "Parameter", "Apex"]),
                None => modes.add(&["Mode", "Output", "PointCount", "MarkApex"]),
                _ => {}
            }
        } else if let Some(s) = &self.hyperbola_session {
            use viboceros_command::hyperbola::Construction;
            if s.pending.is_none() {
                if s.input.point_count() == 0 {
                    modes.add(&["FromCoefficient", "FromFoci", "FromVertex"]);
                }
                if s.input.construction() == Construction::Coefficient {
                    modes.add(&["A", "B"]);
                }
                modes.add(&["BothBranches", "MarkFoci", "ShowAsymptotes"]);
            }
        } else if let Some(s) = &self.parabola_session {
            use viboceros_command::parabola::Kind;
            match s.pending {
                Some("Mode") => modes.add(&["Focus", "ThroughPoint", "Vertex"]),
                Some("PickOrder") => modes.add(&["Default", "EndsFirst", "EndsLast"]),
                None => {
                    if s.input.kind() == Kind::ThreePoint {
                        if s.input.point_count() < 3 {
                            modes.add(&["Mode"]);
                        }
                        if s.input.point_count() == 0 {
                            modes.add(&["PickOrder"]);
                        }
                    }
                    modes.allowed(&["Focus", "Vertex", "Half", "MarkFocus"], |word| {
                        let mut input = s.input;
                        input.option(word).unwrap_or(false)
                    });
                }
                _ => {}
            }
        } else if let Some(s) = &self.paraboloid_session {
            modes.allowed(&["Vertex", "Direction", "MarkFocus", "Solid"], |word| {
                let mut input = s.input;
                input.option(word).unwrap_or(false)
            });
        } else if let Some(s) = &self.conic_session {
            modes.allowed(&["Tangent", "Perpendicular", "Apex", "Vertical"], |word| {
                let mut next = s.input;
                next.option(word)
            });
        } else {
            self.primitive_modes(command, modes);
        }
        if self.circle_snap_plane().is_some() {
            modes.add(&["ProjectOsnap"]);
        }
    }

    fn primitive_modes(&self, command: Cmd, modes: &mut Options) {
        match command {
            Cmd::Circle { center: None } => {
                modes.add(&[
                    "2Point",
                    "3Point",
                    "Tangent",
                    "Vertical",
                    "AroundCurve",
                    "FitPoints",
                    "Deformable",
                ]);
            }
            Cmd::CircleTwoPoint {
                first: None,
                vertical: false,
            } => modes.add(&["Vertical"]),
            Cmd::CircleVertical { center: None, .. } => modes.add(&["2Point", "Deformable"]),
            Cmd::CircleThreePoint {
                points: [Some(_), Some(_)],
            } => modes.add(&["Radius"]),
            Cmd::Circle { center: Some(_) }
            | Cmd::CircleSize { .. }
            | Cmd::CircleVertical {
                center: Some(_),
                radius: None,
                ..
            }
            | Cmd::CircleOrientation {
                normal_point: Some(_),
                ..
            } => {
                modes.add(SIZE);
                modes.add(&["Orientation"]);
            }
            Cmd::Sphere { input, output } if output.pending_prompt().is_none() => {
                if input.at_start() {
                    modes.add(&["Tangent", "FitPoints", "AroundCurve"]);
                }
                modes.allowed(ROUND, |word| {
                    let mut next = input;
                    next.option(word)
                });
            }
            Cmd::ArcCenter { center: None, .. } | Cmd::ArcDeform { setting: None } => {
                modes.add(&["StartPoint", "Tangent", "Extension"]);
                if let Some(settings) = self.arc_deform_session {
                    modes.add(&["Center"]);
                    modes.allowed(&["Degree", "PointCount"], |word| {
                        let mut next = settings;
                        next.option(word).unwrap_or(false)
                    });
                } else {
                    modes.add(&["Deformable"]);
                }
            }
            Cmd::ArcCenter {
                center: Some(_),
                start: None,
                ..
            } => modes.add(&["Tilted", "Midpoint"]),
            Cmd::ArcStartPoint {
                start: Some(_),
                end: None,
            } => modes.add(&["Direction", "ThroughPoint", "Center"]),
            Cmd::ArcCenter { start: Some(_), .. }
            | Cmd::ArcStartCenter {
                center: Some(_), ..
            }
            | Cmd::ArcCenterMidpoint {
                midpoint: Some(_), ..
            } => {
                modes.add(&[
                    "Length",
                    "Direction=Clockwise",
                    "Direction=Counterclockwise",
                ]);
            }
            _ => self.edit_modes(command, modes),
        }
    }
}
