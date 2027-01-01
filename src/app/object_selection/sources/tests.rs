use super::*;
use crate::app::tests::test_app;

fn enter(app: &mut VibocerosApp, text: &str) {
    app.command_input = text.into();
    app.run_command();
}

#[test]
fn every_bare_source_picker_cancels_without_changing_geometry() {
    for &(name, filter) in PICK_THEN_CONTINUE.iter().chain(PICK_THEN_APPLY) {
        let mut app = test_app();
        enter(&mut app, "Line 0,0,0 5,0,0");
        enter(&mut app, "SelNone");
        enter(&mut app, name);
        let prompt = app
            .object_prompt
            .as_ref()
            .unwrap_or_else(|| panic!("{name}"));
        assert_eq!(prompt.selection_filter(), Some(filter), "{name}");
        app.cancel_current_prompt_or_selection();
        assert!(app.command_line_idle(), "{name}");
        assert_eq!(app.document.objects().len(), 1);
        assert_eq!(app.document.selected_object_count(), 0);
    }
}

#[test]
fn curve_sources_filter_selall_and_pass_the_selection_to_the_point_getter() {
    for name in ["ExtrudeCrv", "ExtrudeCrvToPoint", "Revolve", "Split"] {
        let mut app = test_app();
        enter(&mut app, "Line 0,0,0 5,0,0");
        let curve = app.document.objects().next().unwrap().id();
        enter(&mut app, "Point 2,0,0");
        enter(&mut app, "SelNone");
        enter(&mut app, name);
        enter(&mut app, "SelAll");
        assert_eq!(
            app.document.selected_object_ids().collect::<Vec<_>>(),
            vec![curve]
        );
        enter(&mut app, "");
        assert!(app.object_prompt.is_none());
        assert_eq!(app.active_command.unwrap().name(), name);
        assert_eq!(
            app.document.selected_object_ids().collect::<Vec<_>>(),
            vec![curve]
        );
    }
}

#[test]
fn mesh_repairs_use_picked_sources_and_the_active_view() {
    use viboceros_geometry::{Point3, TriangleMesh};
    let vertices = [
        [0., 0., 0.],
        [1., 0., 0.],
        [0., 1., 0.],
        [0., 0., 1.],
        [0., -1., 1.],
        [3., 0., 0.],
        [4., 0., 0.],
        [3., 1., 0.],
    ]
    .map(|[x, y, z]| Point3::try_new(x, y, z).unwrap());
    for (name, faces) in [
        ("CullUnusedMeshVertices", vec![[0, 1, 2]]),
        (
            "ExtractDuplicateMeshFaces",
            vec![[0, 1, 2], [0, 1, 2], [5, 6, 7]],
        ),
        (
            "ExtractMeshFacesByDraftAngle",
            vec![[0, 1, 2], [5, 7, 6], [0, 3, 1]],
        ),
        (
            "ExtractNonManifoldMeshEdges",
            vec![[0, 2, 1], [0, 1, 3], [0, 3, 2], [1, 2, 3], [0, 1, 4]],
        ),
        ("FillMeshHoles", vec![[0, 2, 1], [0, 1, 3], [0, 3, 2]]),
        ("SplitDisjointMesh", vec![[0, 1, 2], [5, 6, 7]]),
    ] {
        let mut app = test_app();
        let mesh =
            TriangleMesh::try_new(vertices.to_vec(), faces, app.document.tolerance()).unwrap();
        app.document.add_geometry(Geometry::Mesh(mesh)).unwrap();
        enter(&mut app, "SelNone");
        enter(&mut app, name);
        enter(&mut app, "SelAll");
        enter(&mut app, "");
        assert!(app.command_line_idle(), "{name} {:?}", app.command_log);
        assert_eq!(
            app.document.undo_label(),
            Some(name),
            "{:?}",
            app.command_log
        );
    }
}
