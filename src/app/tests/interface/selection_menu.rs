use super::*;
use crate::app::tests::circle_preview::{screen_point, viewport_click, viewport_frame};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};

fn open_menu() -> (VibocerosApp, egui::Context, Pos2) {
    let mut app = test_app();
    app.maximized_viewport = Some(0);
    for x in [-0.05, 0.05] {
        app.document
            .add_geometry(Geometry::Point(point(x, 0., 0.)))
            .unwrap();
    }
    let context = egui::Context::default();
    viewport_frame(&mut app, &context, vec![]);
    let pos = screen_point(&app, point(0., 0., 0.));
    viewport_frame(&mut app, &context, vec![Event::PointerMoved(pos)]);
    viewport_click(&mut app, &context, pos);
    assert_eq!(
        app.selection_menu.as_ref().unwrap().choice.object_ids.len(),
        2
    );
    // The next idle frame used to deadlock while checking keyboard focus.
    viewport_frame(&mut app, &context, vec![]);
    assert_eq!(app.document.selected_object_count(), 0);
    (app, context, pos)
}

#[test]
fn ambiguous_click_previews_and_selects_the_clicked_menu_entry() {
    let (mut app, context, _) = open_menu();
    let second = app.selection_menu.as_ref().unwrap().choice.object_ids[1];
    let output = context.run_ui(
        egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                Pos2::ZERO,
                egui::vec2(1000., 800.),
            )),
            ..Default::default()
        },
        |ui| app.show_frame(ui, None),
    );
    let row = label_position(&output.shapes, "2. point");
    output.drop_without_applying_deltas();
    viewport_frame(&mut app, &context, vec![Event::PointerMoved(row)]);
    assert_eq!(app.selection_menu.as_ref().unwrap().highlighted, 1);
    assert_eq!(app.document.selected_object_count(), 0);
    viewport_click(&mut app, &context, row);
    assert!(app.selection_menu.is_none());
    assert_eq!(
        app.document.selected_object_ids().collect::<Vec<_>>(),
        [second]
    );
}

#[test]
fn ambiguous_click_cycles_and_accepts_with_enter_or_right_click() {
    for keyboard in [true, false] {
        let (mut app, context, pos) = open_menu();
        let second = app.selection_menu.as_ref().unwrap().choice.object_ids[1];
        if keyboard {
            viewport_frame(
                &mut app,
                &context,
                vec![key(Key::ArrowUp, Modifiers::NONE, true, false)],
            );
        } else {
            viewport_click(&mut app, &context, pos);
        }
        assert_eq!(app.selection_menu.as_ref().unwrap().highlighted, 1);
        if keyboard {
            viewport_frame(
                &mut app,
                &context,
                vec![key(Key::Enter, Modifiers::NONE, true, false)],
            );
        } else {
            for pressed in [true, false] {
                viewport_frame(
                    &mut app,
                    &context,
                    vec![Event::PointerButton {
                        pos,
                        button: PointerButton::Secondary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    }],
                );
            }
        }
        assert!(app.selection_menu.is_none());
        assert_eq!(
            app.document.selected_object_ids().collect::<Vec<_>>(),
            [second]
        );
    }
}

#[test]
fn escape_leaves_the_viewport_ready_for_another_pick() {
    let (mut app, context, _) = open_menu();
    viewport_frame(
        &mut app,
        &context,
        vec![key(Key::Escape, Modifiers::NONE, true, false)],
    );
    assert!(app.selection_menu.is_none());
    assert_eq!(app.document.selected_object_count(), 0);
    let p = point(3., 0., 0.);
    let single = app.document.add_geometry(Geometry::Point(p)).unwrap();
    let pos = screen_point(&app, p);
    viewport_click(&mut app, &context, pos);
    assert!(app.document.is_selected(single));
}

fn contact_scene(command: &str) -> (VibocerosApp, egui::Context, Pos2) {
    let mut app = test_app();
    app.maximized_viewport = Some(0);
    app.viewports[0] = Viewport::new(ViewKind::Top);
    for z in [0., 2.] {
        enter(&mut app, &format!("Circle 0,0,{z} 5"));
    }
    assert_eq!(app.document.objects().len(), 2);
    app.document.clear_selection();
    for response in command.split('|') {
        enter(&mut app, response);
    }
    let context = egui::Context::default();
    viewport_frame(&mut app, &context, vec![]);
    let pos = screen_point(&app, point(3., 4., 0.));
    viewport_frame(&mut app, &context, vec![Event::PointerMoved(pos)]);
    viewport_click(&mut app, &context, pos);
    let menu = app.selection_menu.as_ref().expect("overlapping contacts");
    assert_eq!(menu.contacts.len(), 2);
    assert_eq!(app.document.objects().len(), 2);
    viewport_frame(&mut app, &context, vec![]);
    (app, context, pos)
}

#[test]
fn ambiguous_line_endpoints_use_the_highlighted_contact_after_pointer_motion() {
    for mode in ["Tangent", "Perpendicular"] {
        let (mut app, ctx, _) = contact_scene(&format!("Line {mode} Point|10,0,0"));
        viewport_frame(
            &mut app,
            &ctx,
            vec![key(Key::ArrowDown, Modifiers::NONE, true, false)],
        );
        let hit = app.selection_menu.as_ref().unwrap().contact().unwrap();
        let mut getter = app.curve_line.as_ref().unwrap().input.clone();
        let expected = getter
            .pick_curve(&app.document, hit.object, hit.edge, hit.point)
            .unwrap()
            .unwrap();
        viewport_frame(
            &mut app,
            &ctx,
            vec![Event::PointerMoved(Pos2::new(30., 70.))],
        );
        viewport_frame(
            &mut app,
            &ctx,
            vec![key(Key::Enter, Modifiers::NONE, true, false)],
        );
        assert!(app.selection_menu.is_none());
        assert!(app.active_command.is_none());
        assert_eq!(
            app.document.objects().last().unwrap().geometry(),
            &Geometry::Line(expected.line)
        );
    }
}

#[test]
fn tangent_contacts_survive_cancel_and_reject_sources_changed_while_choosing() {
    let (mut app, ctx, pos) = contact_scene("Circle Tangent");
    viewport_frame(
        &mut app,
        &ctx,
        vec![key(Key::Escape, Modifiers::NONE, true, false)],
    );
    assert!(app.picking_tangent_curve());
    assert!(app.selection_menu.is_none());
    viewport_click(&mut app, &ctx, pos);
    let source = app
        .selection_menu
        .as_ref()
        .unwrap()
        .contact()
        .unwrap()
        .object;
    app.document
        .set_objects_visibility([source], false)
        .unwrap();
    viewport_frame(
        &mut app,
        &ctx,
        vec![key(Key::Enter, Modifiers::NONE, true, false)],
    );
    assert!(app.selection_menu.is_none());
    assert!(
        app.tangent_session
            .as_ref()
            .unwrap()
            .input
            .anchor()
            .is_none()
    );
    viewport_click(&mut app, &ctx, pos);
    assert!(
        app.tangent_session
            .as_ref()
            .unwrap()
            .input
            .anchor()
            .is_some()
    );
    assert_eq!(app.document.selected_object_count(), 0);
}

#[test]
fn tangent_curve_and_brep_edges_can_be_chosen_independently() {
    let mut app = test_app();
    app.maximized_viewport = Some(0);
    app.viewports[0] = Viewport::new(ViewKind::Top);
    enter(&mut app, "Box 0,0,0 10,6,0 2");
    enter(&mut app, "Line 0,0,0 10,0,0");
    enter(&mut app, "Point 4,0,0");
    enter(&mut app, "Circle Tangent");
    let ctx = egui::Context::default();
    viewport_frame(&mut app, &ctx, vec![]);
    let pos = screen_point(&app, point(4., 0., 0.));
    viewport_frame(&mut app, &ctx, vec![Event::PointerMoved(pos)]);
    viewport_click(&mut app, &ctx, pos);
    let menu = app.selection_menu.as_ref().expect("line and box edges");
    assert_eq!(menu.contacts.len(), 3);
    let index = menu
        .contacts
        .iter()
        .position(|hit| hit.edge.is_some() && hit.point.z() > 1.)
        .unwrap();
    for _ in 0..index {
        viewport_frame(
            &mut app,
            &ctx,
            vec![key(Key::ArrowDown, Modifiers::NONE, true, false)],
        );
    }
    viewport_frame(
        &mut app,
        &ctx,
        vec![key(Key::Enter, Modifiers::NONE, true, false)],
    );
    let contact = app
        .tangent_session
        .as_ref()
        .unwrap()
        .input
        .anchor()
        .unwrap();
    assert!(contact.distance_to(point(4., 0., 2.)).unwrap() < 1e-6);
}

#[test]
fn number_keys_choose_a_menu_row_without_typing_into_the_command() {
    let (mut app, context, _) = open_menu();
    let second = app.selection_menu.as_ref().unwrap().choice.object_ids[1];
    for (code, text) in [(Key::Num9, "9"), (Key::Num2, "2")] {
        viewport_frame(
            &mut app,
            &context,
            vec![
                key(code, Modifiers::NONE, true, false),
                Event::Text(text.into()),
                key(code, Modifiers::NONE, false, false),
            ],
        );
        assert!(app.command_input.is_empty());
        assert_eq!(app.selection_menu.is_some(), text == "9");
    }
    assert_eq!(
        app.document.selected_object_ids().collect::<Vec<_>>(),
        [second]
    );
}
