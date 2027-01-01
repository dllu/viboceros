//! Options shared by the direction, distance and apex stages.
use super::*;
use viboceros_command::CurveExtrusionOutput;

impl Options {
    fn curve_output(&mut self, output: CurveExtrusionOutput, solid: bool, split: Option<bool>) {
        if output == CurveExtrusionOutput::SubD {
            self.add(&["Output=Surface"]);
        } else {
            self.add(&["Output=SubD"]);
            self.toggle("Solid", solid);
            if let Some(value) = split {
                self.toggle("SplitAtTangents", value);
            }
        }
    }

    pub(super) fn extrusion(&mut self, cmd: Cmd, app: &VibocerosApp) {
        use extrude_surface::Stage;
        match cmd {
            Cmd::ExtrudeCurve {
                options: o,
                split_available,
                ..
            } => {
                self.toggle("BothSides", o.both_sides);
                self.toggle("DeleteInput", o.delete_input);
                self.curve_output(
                    o.output,
                    o.solid,
                    split_available.then_some(o.split_at_tangents),
                );
            }
            Cmd::ExtrudeCurveToPoint { options: o } => {
                self.toggle("DeleteInput", o.delete_input);
                self.curve_output(o.output, o.solid, Some(o.split_at_tangents));
            }
            Cmd::ExtrudeSurface {
                stage: Stage::Distance,
                options: o,
            } => {
                self.add(&["Direction", "SetBasePoint", "ToBoundary"]);
                self.toggle("BothSides", o.both_sides);
                self.toggle("Solid", o.solid);
                self.toggle("DeleteInput", o.delete_input);
                self.toggle("SplitAtTangents", o.split_at_tangents);
            }
            Cmd::ExtrudeSurface {
                stage: Stage::Boundary,
                ..
            } => self.add(&["Direction"]),
            Cmd::ExtrudeSurfaceToPoint { options: o } if !app.picking_surface_apex_boundary() => {
                if app.surface_apex_hint().is_none() {
                    self.add(&["ToBoundary"]);
                    self.toggle("Solid", o.solid);
                }
                self.toggle("DeleteInput", o.delete_input);
                self.toggle("SplitAtTangents", o.split_at_tangents);
            }
            Cmd::Revolve { options: o, .. } => {
                self.add(&["FullCircle"]);
                self.toggle("DeleteInput", o.delete_input);
                if o.output == viboceros_command::revolve::Output::Surface {
                    self.add(&["Output=SubD"]);
                    self.toggle("Deformable", o.deformable);
                    self.toggle("SplitAtTangents", o.split_at_tangents);
                } else {
                    self.add(&["Output=Surface"]);
                }
            }
            _ => (),
        }
    }
}
