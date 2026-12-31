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
    // Allow the command panel to settle before projecting the pick.
    for _ in 0..3 {
        viewport_frame(&mut app, &context, vec![]);
    }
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
