// SPDX-License-Identifier: GPL-3.0-or-later
//! The look of the peers: verdict role classes, insertion, owner width, the user's text scale, the look table and launcher icons.

use super::*;

/// Applies the verdict's theme role to the GTK class consumed by the stylesheet.
pub(super) fn set_verdict_role_class(widget: &gtk4::Widget, node: &ResolvedNode) {
    if node.level == Level::Success {
        widget.add_css_class("tessera-verdict-success");
    } else {
        widget.remove_css_class("tessera-verdict-success");
    }
}

/// Puts `widget` in `target` after `after`. A look may have moved the previous sibling into a
/// container of its own (a radio into the row that holds it): `widget` then goes last.
pub(super) fn insert_in(target: &gtk4::Box, widget: &gtk4::Widget, after: Option<&gtk4::Widget>) {
    match after {
        Some(sibling) if sibling.parent().as_ref() != Some(target.upcast_ref()) => {
            target.append(widget);
        }
        _ => target.insert_child_after(widget, after),
    }
}

/// The width of the outermost window `window` is transient for: the window that owns it.
pub(super) fn owner_width(window: &gtk4::Window) -> Option<i32> {
    let mut owner = window.transient_for()?;
    while let Some(next) = owner.transient_for() {
        owner = next;
    }
    Some(owner.default_size().0)
}

/// A logical length as GTK takes it.
pub(crate) fn px(value: u32) -> i32 {
    i32::try_from(value).unwrap_or(i32::MAX)
}

/// `width` grown by the desktop text scale (`Xft.dpi` over 96, never below 1): the names of a
/// column the text scale widens never break inside a column held at the unscaled width.
pub(crate) fn text_scaled(width: u32) -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let scaled = (f64::from(width) * text_scale()).ceil() as u32;
    scaled
}

/// The desktop text scale (`Xft.dpi` over 96), never below 1.
pub(super) fn text_scale() -> f64 {
    gtk4::Settings::default()
        .map_or(1.0, |settings| {
            f64::from(settings.gtk_xft_dpi()) / (96.0 * 1024.0)
        })
        .max(1.0)
}

/// [`text_scale`] in whole percent (100 = none), the unit the core's scaled board takes.
pub(crate) fn text_scale_percent() -> u32 {
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let percent = (text_scale() * 100.0).round() as u32;
    percent
}

/// The translation table of the look that draws the window, shared by the factory and the
/// containers it makes: the names of the tree turn into the look's native values, never into
/// another look's.
#[derive(Clone)]
pub struct LookTable(Rc<dyn TranslationTable>);

impl LookTable {
    /// The table of the look that draws the window.
    pub fn of(table: impl TranslationTable + 'static) -> Self {
        Self(Rc::new(table))
    }

    /// The table of `design`: Greybird for XFCE, the GNOME HIG for every other design.
    pub fn for_design(design: Design) -> Self {
        match design {
            Design::Xfce => Self::of(XfceGreybird),
            _ => Self::default(),
        }
    }

    /// The sidebar rule for this look. XFCE is the only table whose regular control is 24;
    /// every other table this toolkit draws is the GNOME rule (10 above the line, 4 below).
    pub fn sidebar_separator(&self) -> (u32, u32, u32) {
        let design = if self.control_size(ControlSize::Regular)
            == XfceGreybird.control_size(ControlSize::Regular)
        {
            Design::Xfce
        } else {
            Design::Gnome
        };
        let rule = DrawnValues::for_design(design).sidebar_separator;
        (rule.gap_above, rule.thickness, rule.gap_below)
    }
}

impl Default for LookTable {
    fn default() -> Self {
        Self::of(GnomeHig)
    }
}

impl TranslationTable for LookTable {
    fn spacing(&self, name: Spacing) -> u32 {
        self.0.spacing(name)
    }

    fn control_size(&self, name: ControlSize) -> u32 {
        self.0.control_size(name)
    }

    fn text(&self, name: Text) -> u32 {
        self.0.text(name)
    }

    fn metric(&self, name: Measure) -> u32 {
        self.0.metric(name)
    }

    fn rule_row_step(&self) -> u32 {
        self.0.rule_row_step()
    }

    fn one_control(&self, look: Look) -> bool {
        self.0.one_control(look)
    }

    fn row_cards(&self) -> bool {
        self.0.row_cards()
    }

    fn page_head_in_list(&self) -> bool {
        self.0.page_head_in_list()
    }

    fn shell_frame(&self, role: ShellFrame) -> u32 {
        self.0.shell_frame(role)
    }
}

/// The image of an icon `name`, `pixel_size` logical pixels square: the icon of the launcher of
/// `applications` whose id (`firefox.desktop`, with or without the suffix) is `name`, else the
/// theme icon called `name`, else the generic executable icon. The one place that turns a
/// launcher or icon name into a GTK image; the caller lists the launchers once, not per row.
// shortcut: matches the launcher id, not `StartupWMClass`; upgrade when a window class differs
// from its launcher id.
pub fn launcher_image(
    applications: &[gtk4::gio::AppInfo],
    name: &str,
    pixel_size: i32,
) -> gtk4::Image {
    let image = gtk4::Image::builder().pixel_size(pixel_size).build();
    let theme = gtk4::IconTheme::for_display(&image.display());
    match launcher_icon(applications, name).filter(|icon| theme.has_gicon(icon)) {
        Some(icon) => image.set_from_gicon(&icon),
        None if theme.has_icon(name) => image.set_icon_name(Some(name)),
        None => image.set_icon_name(Some(GENERIC_LAUNCHER_ICON)),
    }
    image
}

pub(super) fn launcher_icon(
    applications: &[gtk4::gio::AppInfo],
    name: &str,
) -> Option<gtk4::gio::Icon> {
    let wanted = name.trim_end_matches(".desktop");
    applications
        .iter()
        .find(|info| {
            info.id()
                .is_some_and(|id| id.trim_end_matches(".desktop").eq_ignore_ascii_case(wanted))
        })
        .and_then(|info| info.icon())
}

#[cfg(test)]
mod table_tests {
    use tessera_ui_test_support::test_support::assert_wrapper_forwards;

    use super::*;

    #[test]
    fn look_table_forwards_every_answer_of_the_gnome_table() {
        assert_wrapper_forwards(&LookTable::of(GnomeHig), &GnomeHig, &[]);
    }

    #[test]
    fn look_table_forwards_every_answer_of_the_xfce_table() {
        assert_wrapper_forwards(&LookTable::of(XfceGreybird), &XfceGreybird, &[]);
    }
}
