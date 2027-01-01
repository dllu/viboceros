//! Real key and text pairs exercise both egui focus routes and the command parser.
use super::*;
use crate::app::tests::circle_preview::{screen_point, viewport_click, viewport_frame};
use egui::{Event, Key, Modifiers};
use viboceros_command::line::curve_input::{Kind, Stage};

fn press(app: &mut VibocerosApp, ctx: &egui::Context, code: Key, modifiers: Modifiers) {
    let mut events = vec![key(code, modifiers, true, false)];
    if code.name().len() == 1 && modifiers.is_none() {
        events.push(Event::Text(code.name().to_ascii_lowercase()));
    }
    events.push(key(code, modifiers, false, false));
    viewport_frame(app, ctx, events);
}

fn type_line(app: &mut VibocerosApp, ctx: &egui::Context, text: &str) {
    viewport_frame(app, ctx, vec![Event::Text(text.into())]);
    press(app, ctx, Key::Enter, Modifiers::NONE);
}

#[test]
fn typed_command_yields_to_single_keys_and_the_next_viewport_pick() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    app.maximized_viewport = Some(0);
    app.viewports[0] = Viewport::new(ViewKind::Top);
    enter(&mut app, "Circle 0,0,0 5");
    viewport_frame(&mut app, &ctx, vec![]);
    let rect = app.viewports[0].screen_rect();
    viewport_frame(&mut app, &ctx, vec![Event::Text("Line".into())]);
    viewport_frame(&mut app, &ctx, vec![]);
    assert_eq!(app.viewports[0].screen_rect(), rect);
    press(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    press(&mut app, &ctx, Key::T, Modifiers::NONE);
    assert_eq!(app.curve_line.as_ref().unwrap().input.kind(), Kind::Tangent);
    assert!(app.command_hint().contains("curve"));
    press(&mut app, &ctx, Key::P, Modifiers::NONE);
    assert_eq!(
        app.curve_line.as_ref().unwrap().input.stage(),
        Stage::FreeStart
    );
    assert!(app.command_input.is_empty());
    type_line(&mut app, &ctx, "10,0,0");
    assert_eq!(
        app.curve_line.as_ref().unwrap().input.stage(),
        Stage::Endpoint
    );
    assert_eq!(app.viewports[0].screen_rect(), rect);
    let p = screen_point(&app, point(3., 4., 0.));
    viewport_frame(&mut app, &ctx, vec![Event::PointerMoved(p)]);
    viewport_click(&mut app, &ctx, p);
    assert!(app.command_line_idle(), "{:?}", app.command_log);
    let Geometry::Line(line) = app.document.objects().last().unwrap().geometry() else {
        panic!()
    };
    assert!(
        line.end()
            .distance_to(point(2.5, 75f64.sqrt() / 2., 0.))
            .unwrap()
            < 1e-8
    );
    press(&mut app, &ctx, Key::ArrowUp, Modifiers::NONE);
    assert_eq!(app.command_input, "Line");
}

#[test]
fn numeric_shortcuts_leave_coordinates_and_explicit_text_edits_alone() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Circle");
    press(&mut app, &ctx, Key::Num2, Modifiers::NONE);
    assert_eq!(app.command_input, "2");
    type_line(&mut app, &ctx, ",3,0");
    assert_eq!(
        app.active_command,
        Some(InteractiveCommand::Circle {
            center: Some(point(2., 3., 0.))
        })
    );
    press(&mut app, &ctx, Key::D, Modifiers::NONE);
    type_line(&mut app, &ctx, "8");
    assert!(
        matches!(app.document.objects().last().unwrap().geometry(), Geometry::Circle(c) if c.radius()==4.)
    );
    enter(&mut app, "Circle");
    press(&mut app, &ctx, Key::Num3, Modifiers::ALT);
    assert!(matches!(
        app.active_command,
        Some(InteractiveCommand::CircleThreePoint { .. })
    ));
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    enter(&mut app, "Circle");
    app.command_focus_requested = true;
    viewport_frame(&mut app, &ctx, vec![]);
    press(&mut app, &ctx, Key::T, Modifiers::NONE);
    assert_eq!(app.command_input, "t");
    assert!(app.tangent_session.is_none());
    type_line(&mut app, &ctx, "angent");
    assert!(app.picking_tangent_curve());
    assert!(app.command_hint().contains("First tangent curve"));
    press(&mut app, &ctx, Key::P, Modifiers::NONE);
    assert!(!app.picking_tangent_curve());
    assert!(app.viewport_drafting_input(false, false).active);
    type_line(&mut app, &ctx, "w3,0,0");
    assert!(app.picking_tangent_curve());
    assert!(app.command_hint().contains("Second tangent curve"));
}

#[test]
fn suspended_prompts_and_partial_responses_do_not_leak_modes() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Line");
    enter(&mut app, "SetView");
    press(&mut app, &ctx, Key::W, Modifiers::ALT);
    press(&mut app, &ctx, Key::T, Modifiers::NONE);
    assert!(app.set_view_prompt.is_none());
    assert!(app.curve_line.is_none());
    viewport_frame(
        &mut app,
        &ctx,
        vec![
            key(Key::B, Modifiers::NONE, true, false),
            Event::Text("b".into()),
        ],
    );
    assert!(app.line_input.unwrap().both_sides());
    viewport_frame(
        &mut app,
        &ctx,
        vec![
            key(Key::B, Modifiers::NONE, true, true),
            Event::Text("b".into()),
        ],
    );
    assert!(app.line_input.unwrap().both_sides());
    assert!(app.command_input.is_empty());
    viewport_frame(&mut app, &ctx, vec![Event::Text("w1,".into())]);
    press(&mut app, &ctx, Key::T, Modifiers::NONE);
    assert!(app.curve_line.is_none());
    assert_eq!(app.command_input, "w1,t");
}

#[test]
fn option_keys_are_unique_and_follow_nested_selection_choices() {
    let mut app = test_app();
    enter(&mut app, "Box 0,0,0 10,8,0 1");
    app.document.clear_selection();
    enter(&mut app, "Volume");
    assert!(
        app.prompt_modes()
            .iter()
            .any(|option| option.token == "Units")
    );
    let ctx = egui::Context::default();
    press(&mut app, &ctx, Key::U, Modifiers::NONE);
    let choices = app.prompt_modes();
    assert!(
        choices.iter().any(|mode| mode.token == "Meter"),
        "{choices:?}"
    );
    let meter = choices.iter().find(|mode| mode.token == "Meter").unwrap();
    press(
        &mut app,
        &ctx,
        Key::from_name(&meter.key.unwrap().to_string()).unwrap(),
        Modifiers::ALT,
    );
    assert!(
        app.prompt_modes()
            .iter()
            .any(|option| option.token == "Units")
    );
    assert_eq!(
        app.object_prompt.as_ref().unwrap().description.choices[0].value,
        "Meter"
    );
}

#[test]
fn construction_options_dispatch_without_errors_or_stale_editor_text() {
    for name in [
        "Line",
        "Line Tangent",
        "Line Perpendicular",
        "Circle",
        "Arc",
        "ArcBlend",
        "Ellipse",
        "Rectangle",
        "Polyline",
        "Polygon",
        "Plane",
        "Box",
        "MeshBox",
        "SubDBox",
        "Sphere",
        "MeshSphere",
        "SubDSphere",
        "Cylinder",
        "Cone",
        "Tube",
        "Torus",
        "MeshCylinder",
        "SubDCylinder",
        "MeshTorus",
        "SubDTorus",
        "Pyramid",
        "Fillet",
        "Chamfer",
        "Conic",
        "Distance",
        "Offset",
        "OffsetMultiple",
        "Project",
        "Pull",
        "EvaluatePt",
        "Loft",
        "Shell",
        "Untrim",
        "UntrimHoles",
        "FilletSrf",
        "FilletEdge",
        "ChamferEdge",
        "BlendEdge",
        "Divide",
        "Ellipsoid",
        "SubDEllipsoid",
        "MeshEllipsoid",
        "Paraboloid",
        "Hyperbola",
        "Parabola",
        "Parabola3Pt",
        "Catenary",
        "Spiral",
        "Helix",
        "Layer",
        "MergeCoplanarFace",
    ] {
        let mut app = test_app();
        enter(&mut app, name);
        let modes = app.prompt_modes();
        assert!(!modes.is_empty(), "{name} {:?}", app.command_log);
        let mut keys = std::collections::HashSet::new();
        for mode in modes {
            let shortcut = mode.key.unwrap_or_else(|| panic!("{name} {mode:?}"));
            assert!(
                shortcut.is_ascii_alphanumeric() && keys.insert(shortcut),
                "{name} {mode:?}"
            );
            let mut app = test_app();
            enter(&mut app, name);
            app.command_log.clear();
            let modifiers = if shortcut.is_ascii_digit() || matches!(shortcut, 'R' | 'W') {
                Modifiers::ALT
            } else {
                Modifiers::NONE
            };
            press(
                &mut app,
                &egui::Context::default(),
                Key::from_name(&shortcut.to_string()).unwrap(),
                modifiers,
            );
            assert!(
                app.command_input.is_empty()
                    && !app
                        .command_log
                        .iter()
                        .any(|text| text.starts_with("Error:")),
                "{name} {mode:?}: {:?}",
                app.command_log
            );
        }
    }
}

#[test]
fn fast_mode_keys_dispatch_in_order_and_leave_the_first_coordinate_intact() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Line");
    let events = [Key::T, Key::P, Key::Num8]
        .into_iter()
        .flat_map(|code| {
            [
                key(code, Modifiers::NONE, true, false),
                Event::Text(code.name().to_ascii_lowercase()),
                key(code, Modifiers::NONE, false, false),
            ]
        })
        .collect();
    viewport_frame(&mut app, &ctx, events);
    assert_eq!(
        app.curve_line.as_ref().unwrap().input.stage(),
        Stage::FreeStart
    );
    assert_eq!(app.command_input, "8");
    type_line(&mut app, &ctx, ",0,0");
    assert_eq!(
        app.curve_line.as_ref().unwrap().input.stage(),
        Stage::Endpoint
    );
}

#[test]
fn nested_modes_restore_parent_options_and_keep_numeric_edits_literal() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Offset");
    press(&mut app, &ctx, Key::C, Modifiers::NONE);
    assert!(app.command_hint().contains("Sharp"));
    press(&mut app, &ctx, Key::S, Modifiers::NONE);
    assert!(app.command_hint().contains("Corner=Sharp"));
    press(&mut app, &ctx, Key::D, Modifiers::NONE);
    assert!(app.prompt_modes().is_empty());
    type_line(&mut app, &ctx, "2.75");
    assert!(app.command_hint().contains("Distance=2.75"));
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);

    enter(&mut app, "Loft");
    press(&mut app, &ctx, Key::T, Modifiers::NONE);
    assert!(app.prompt_modes().iter().any(|m| m.token == "Loose"));
    press(&mut app, &ctx, Key::L, Modifiers::NONE);
    press(&mut app, &ctx, Key::P, Modifiers::NONE);
    assert!(app.command_hint().contains("start point"));
    assert!(app.prompt_modes().is_empty());
}

#[test]
fn a_layer_name_can_begin_with_an_option_key() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Layer");
    press(&mut app, &ctx, Key::N, Modifiers::NONE);
    assert!(app.prompt_modes().is_empty());
    press(&mut app, &ctx, Key::D, Modifiers::NONE);
    type_line(&mut app, &ctx, "raft");
    assert!(app.document.layer_by_name("draft").is_some());
    assert!(app.prompt_modes().iter().any(|m| m.token == "New"));
}

#[test]
fn arc_blend_ratio_key_opens_the_same_handle_as_a_click() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Line -5,0,0 0,0,0");
    enter(&mut app, "Line 5,4,0 5,9,0");
    let ids = app.document.objects().map(|o| o.id()).collect::<Vec<_>>();
    enter(&mut app, "ArcBlend");
    app.pick_arc_blend_at(ids[0], None, point(0., 0., 0.));
    app.pick_arc_blend_at(ids[1], None, point(5., 4., 0.));
    assert!(app.prompt_modes().iter().any(|m| m.token == "Ratio"));
    press(&mut app, &ctx, Key::R, Modifiers::ALT);
    assert_eq!(
        app.arc_blend_session
            .as_ref()
            .unwrap()
            .input
            .active_handle(),
        Some(viboceros_command::arc_blend::Handle::Ratio)
    );
    assert!(app.command_hint().contains("ratio"));
    assert_eq!(app.document.objects().count(), 2);
}

#[test]
fn extrusion_options_preserve_the_direction_base_and_update_available_modes() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Line 0,0,0 2,0,0");
    enter(&mut app, "SelAll");
    enter(&mut app, "ExtrudeCrv");
    type_line(&mut app, &ctx, "1,2,0");
    press(&mut app, &ctx, Key::B, Modifiers::NONE);
    press(&mut app, &ctx, Key::O, Modifiers::NONE);
    let Some(InteractiveCommand::ExtrudeCurve { base, options, .. }) = app.active_command else {
        panic!()
    };
    assert_eq!(base, Some(point(1., 2., 0.)));
    assert!(options.both_sides);
    assert_eq!(
        options.output,
        viboceros_command::CurveExtrusionOutput::SubD
    );
    assert!(!app.prompt_modes().iter().any(|mode| mode.token == "Solid"));
    press(&mut app, &ctx, Key::O, Modifiers::NONE);
    assert!(app.prompt_modes().iter().any(|mode| mode.token == "Solid"));
    type_line(&mut app, &ctx, "1,2,3");
    assert!(app.command_line_idle(), "{:?}", app.command_log);
    assert_eq!(app.document.objects().len(), 2);
}

#[test]
fn preselected_objects_get_transform_choices_for_the_current_step() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "Line 0,0,0 2,0,0");
    enter(&mut app, "SelAll");
    enter(&mut app, "Align");
    assert!(app.prompt_modes().iter().any(|m| m.token == "ToPlane"));
    assert!(!app.prompt_modes().iter().any(|m| m.token == "ToFitPlane"));
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    enter(&mut app, "SelAll");
    enter(&mut app, "Orient");
    assert!(app.command_hint().contains("first reference"));
    type_line(&mut app, &ctx, "0,0,0");
    press(&mut app, &ctx, Key::C, Modifiers::NONE);
    assert!(app.command_hint().contains("second reference"));
    assert!(app.orient_points_session.as_ref().unwrap().options.copy);
}

#[test]
fn chain_direction_shortcut_keeps_the_chain_and_changes_its_growth() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "SelChain");
    press(&mut app, &ctx, Key::D, Modifiers::NONE);
    assert!(app.prompt_modes().iter().any(|m| m.token == "Forward"));
    assert!(app.object_prompt.is_none());
    press(&mut app, &ctx, Key::F, Modifiers::NONE);
    assert_eq!(
        app.chain_prompt
            .as_ref()
            .unwrap()
            .session
            .options()
            .direction,
        viboceros_geometry::ChainDirection::Forward
    );
    assert!(app.prompt_modes().iter().any(|m| m.token == "Direction"));
}

#[test]
fn window_and_volume_selection_keys_update_the_current_picks() {
    let mut app = test_app();
    let ctx = egui::Context::default();
    enter(&mut app, "SelWindow");
    press(&mut app, &ctx, Key::C, Modifiers::NONE);
    assert_eq!(
        app.selection_window_override,
        Some(RectSelectionMode::Crossing)
    );
    press(&mut app, &ctx, Key::Escape, Modifiers::NONE);
    enter(&mut app, "SelVolumeSphere");
    type_line(&mut app, &ctx, "1,2,0");
    press(&mut app, &ctx, Key::W, Modifiers::ALT);
    let Some(InteractiveCommand::SelVolumeSphere { center, mode }) = app.active_command else {
        panic!("{:?}", app.command_log);
    };
    assert_eq!(mode, RectSelectionMode::Window);
    assert_eq!(center, Some(point(1., 2., 0.)));
    assert!(app.command_input.is_empty());
}

#[test]
fn every_volume_unit_including_short_names_has_a_distinct_key() {
    let mut app = test_app();
    enter(&mut app, "Volume");
    enter(&mut app, "Units");
    let modes = app.prompt_modes();
    assert!(modes.iter().any(|m| m.token == "Mil"));
    let mut keys = std::collections::HashSet::new();
    for mode in modes {
        assert!(keys.insert(mode.key.unwrap()), "{mode:?}");
    }
}
