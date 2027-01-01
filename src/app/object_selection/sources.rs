//! Bare commands which previously required the user to select sources first.
//! Keep explicit arguments, component selections and preselection on their
//! existing paths. Selection uses the same filter for viewport hits and SelAll.
use super::*;
use ObjectSelectionFilter as Filter;

// Commands with a second, interactive stage after selecting whole objects.
const PICK_THEN_CONTINUE: &[(&str, Filter)] = &[
    ("ExtrudeCrv", Filter::Curves),
    ("ExtrudeCrvToPoint", Filter::Curves),
    ("Revolve", Filter::Curves),
    ("Split", Filter::Curves),
    ("Trim", Filter::Parametric),
    ("DupFaceBorder", Filter::SurfaceComponents),
    ("ExtractIsocurve", Filter::SurfaceComponents),
    ("DupEdge", Filter::PolygonCount),
    ("DeleteFaces", Filter::PolygonCount),
    ("CollapseMeshEdge", Filter::Mesh),
    ("DupMeshEdge", Filter::Mesh),
    ("DupMeshHoleBoundary", Filter::Mesh),
    ("ExtractConnectedMeshFaces", Filter::Mesh),
    ("ExtractMeshFaces", Filter::Mesh),
    ("ExtractMeshPart", Filter::Mesh),
    ("FillMeshHole", Filter::Mesh),
    ("SplitMeshEdge", Filter::Mesh),
    ("SwapMeshEdge", Filter::Mesh),
];

const PICK_THEN_APPLY: &[(&str, Filter)] = &[
    ("BoundingBox", Filter::Any),
    ("Explode", Filter::Any),
    ("GetUserText", Filter::Any),
    ("Group", Filter::Any),
    ("Hide", Filter::Any),
    ("Isolate", Filter::Any),
    ("IsolateLock", Filter::Any),
    ("Lock", Filter::Any),
    ("ProjectToCPlane", Filter::Any),
    ("Ungroup", Filter::Grouped),
    ("UngroupAll", Filter::Grouped),
    ("CloseCrv", Filter::Curves),
    ("CrvStart", Filter::Curves),
    ("CrvEnd", Filter::Curves),
    ("CurveThroughPolyline", Filter::Polylines),
    ("CurveThroughPt", Filter::Points),
    ("EdgeSrf", Filter::Curves),
    ("ExtrudeCrvAlongCrv", Filter::Curves),
    ("FitCrv", Filter::Curves),
    ("TweenCurves", Filter::Curves),
    ("Intersect", Filter::Section),
    ("MakeNonPeriodic", Filter::Parametric),
    ("MakePeriodic", Filter::Parametric),
    ("MakeUniform", Filter::Parametric),
    ("MakeUniformUV", Filter::Surfaces),
    ("RemoveMultiKnot", Filter::Parametric),
    ("DupBorder", Filter::SurfaceComponents),
    ("ExtractWireframe", Filter::SurfaceComponents),
    ("Mesh", Filter::SurfaceComponents),
    ("AlignVertices", Filter::Mesh),
    ("CombineIdenticalMeshVertices", Filter::Mesh),
    ("CullUnusedMeshVertices", Filter::Mesh),
    ("ExtractDuplicateMeshFaces", Filter::Mesh),
    ("ExtractMeshEdges", Filter::Mesh),
    ("ExtractMeshFacesByDraftAngle", Filter::Mesh),
    ("ExtractNonManifoldMeshEdges", Filter::Mesh),
    ("FillMeshHoles", Filter::Mesh),
    ("MatchMeshEdge", Filter::Mesh),
    ("SplitDisjointMesh", Filter::Mesh),
    ("Unweld", Filter::Mesh),
    ("Weld", Filter::Mesh),
];

pub(super) fn applies(name: &str) -> bool {
    PICK_THEN_APPLY.iter().any(|&(command, _)| command == name)
}

pub(super) fn continues(name: &str) -> bool {
    PICK_THEN_CONTINUE
        .iter()
        .any(|&(command, _)| command == name)
}

impl VibocerosApp {
    pub(super) fn source_picker(&self, input: &str) -> Option<ObjectSelectionPrompt> {
        let name = input.trim().trim_start_matches(['_', '-']);
        let &(command, filter) = PICK_THEN_CONTINUE
            .iter()
            .chain(PICK_THEN_APPLY)
            .find(|(command, _)| command.eq_ignore_ascii_case(name))?;
        if self.document.selected_object_count() != 0
            || self.document.selected_control_points().next().is_some()
            || !self
                .component_selection
                .checked_picks(&self.document)
                .ok()?
                .is_empty()
        {
            return None;
        }
        Some(ObjectSelectionPrompt {
            command,
            filter,
            options: vec![],
            menus: vec![],
            choices: vec![],
            workflow: ObjectSelectionWorkflow::OptionsDuringSelection,
        })
    }
}

#[cfg(test)]
mod tests;
