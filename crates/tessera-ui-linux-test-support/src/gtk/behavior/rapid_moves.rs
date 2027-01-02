// SPDX-License-Identifier: GPL-3.0-or-later
use std::{cell::RefCell, rc::Rc};

use gtk4::{gdk, prelude::*};
use tessera_ui::{PreferencesChange, SectionId, preferences::layout_label};
use tessera_ui_gtk_toolkit::preferences::{GtkLook, NativeWindow, PreferencesServices};
use tessera_ui_test_support::conformance::rapid_moves::{
    self, HoldFirst, LAYOUTS, MoveInput, RULES,
};

pub fn check(look: Rc<dyn GtkLook>) {
    use super::super::{
        application, focus_is_inside, press_key, rule_row_control, rule_rows, settle_layout,
        widgets_under,
    };
    for section in [SectionId::Rules, SectionId::Layouts] {
        for input in [MoveInput::Key, MoveInput::Button] {
            let held = Rc::new(RefCell::new(rapid_moves::model()));
            let sent = Rc::new(RefCell::new(Vec::new()));
            let hold = Rc::new(HoldFirst::default());
            let services = PreferencesServices::new(
                {
                    let held = Rc::clone(&held);
                    Rc::new(move || held.borrow().clone())
                },
                {
                    let (hold, sent) = (Rc::clone(&hold), Rc::clone(&sent));
                    Rc::new(move |change: PreferencesChange| {
                        hold.before_answer();
                        rapid_moves::advance(&mut held.borrow_mut(), &change);
                        sent.borrow_mut().push(change);
                        Ok(())
                    })
                },
            );
            let app = application("app.tesseratiling.test.rapidMoves");
            let native = NativeWindow::new(&app, Rc::clone(&look), &services);
            native.open(Some(section.id()));
            let window = native.window().expect("native preferences window");
            settle_layout();
            let root: gtk4::Widget = window.clone().upcast();
            let rows = || {
                if section == SectionId::Rules {
                    rule_rows(&root)
                } else {
                    widgets_under(&root)
                        .into_iter()
                        .filter(|w| w.has_css_class("tessera-cycle-row"))
                        .collect()
                }
            };
            let row = rows().remove(0);
            let control = if section == SectionId::Rules {
                rule_row_control(&root, &row, "move-later")
            } else if matches!(input, MoveInput::Button) {
                widgets_under(&root)
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk4::MenuButton>().ok())
                    .find(|w| {
                        w.widget_name().ends_with("/move")
                            || w.label().is_some_and(|text| text.starts_with("Move"))
                    })
                    .expect("the Layouts Move menu")
                    .upcast()
            } else {
                row.clone()
            };
            if matches!(input, MoveInput::Key) {
                assert!(
                    control.grab_focus()
                        || control.parent().is_some_and(|parent| parent.grab_focus())
                );
            }
            let root_for_press = root.clone();
            hold.press_twice(move || match (section, input) {
                (SectionId::Rules, MoveInput::Button) => control
                    .downcast_ref::<gtk4::Button>()
                    .unwrap()
                    .emit_clicked(),
                (SectionId::Rules, MoveInput::Key) => {
                    assert!(control.activate());
                    super::super::settle_for(4, std::time::Duration::from_millis(100));
                }
                (SectionId::Layouts, MoveInput::Button) => {
                    let (menu, later) = widgets_under(&root_for_press)
                        .into_iter()
                        .filter_map(|w| w.downcast::<gtk4::MenuButton>().ok())
                        .find_map(|menu| {
                            let items = menu.menu_model()?;
                            let at = (0..items.n_items()).find(|&at| {
                                items
                                    .item_attribute_value(at, "label", None)
                                    .and_then(|text| text.get::<String>())
                                    .as_deref()
                                    == Some("Move later")
                            })?;
                            Some((menu, u32::try_from(at).unwrap()))
                        })
                        .expect("the native Move later menu item");
                    assert!(
                        menu.activate_action("menu.pick", Some(&later.to_variant()))
                            .is_ok()
                    );
                    let context = gtk4::glib::MainContext::default();
                    while context.pending() {
                        context.iteration(false);
                    }
                }
                (SectionId::Layouts, MoveInput::Key) => {
                    let mut ancestor = Some(control.clone());
                    while let Some(widget) = ancestor {
                        if press_key(&widget, gdk::Key::Down, gdk::ModifierType::ALT_MASK) > 0 {
                            return;
                        }
                        ancestor = widget.parent();
                    }
                    panic!("no GTK controller accepted Alt+Down");
                }
                _ => unreachable!(),
            });
            settle_layout();
            let rows = rows();
            let labels = LAYOUTS
                .map(|layout| layout_label(layout, &tessera_i18n::Localizer::with_locale("en")));
            let order = std::array::from_fn(|index| {
                let names: Vec<_> = widgets_under(&rows[index])
                    .into_iter()
                    .filter_map(|w| w.downcast::<gtk4::Label>().ok())
                    .map(|w| w.text().to_lowercase())
                    .collect();
                (0..3)
                    .find(|i| {
                        let label = if section == SectionId::Rules {
                            RULES[*i].rsplit('.').next().unwrap()
                        } else {
                            &labels[*i]
                        };
                        names
                            .iter()
                            .any(|name| name.contains(&label.to_lowercase()))
                    })
                    .unwrap_or_else(|| panic!("no match for {names:?}"))
            });
            let focused = focus_is_inside(&window, &rows[2])
                || rows[2].parent().is_some_and(|parent| parent.is_focus());
            rapid_moves::assert_native_move(section, input, &sent.borrow(), order, focused);
            window.close();
            settle_layout();
        }
    }
}
