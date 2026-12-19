// SPDX-License-Identifier: GPL-3.0-or-later
//! Pure decoders over raw property bytes.

use super::*;

/// ICCCM 4.1.3.1 `WM_STATE` value for an iconified (minimized) window.
pub const ICONIC_STATE: u32 = 3;

/// ICCCM XSizeHints wire fields, not the host C struct layout.
/// Xfwm4 4.20.0 reads these in `src/client.c:1157-1203`.
pub fn parse_normal_hints_fixed_size(bytes: &[u8]) -> Result<bool, PropertyError> {
    let words = cardinals(WM_NORMAL_HINTS, bytes)?;
    let Some(&flags) = words.first() else {
        return Err(PropertyError::Empty {
            property: WM_NORMAL_HINTS,
        });
    };
    if flags & ((1 << 4) | (1 << 5)) != ((1 << 4) | (1 << 5)) {
        return Ok(false);
    }
    if words.len() < 9 {
        return Err(PropertyError::Length {
            property: WM_NORMAL_HINTS,
            unit: 36,
            actual: bytes.len(),
        });
    }
    // Xfwm4 normalizes each size bound to at least one before testing whether
    // either axis can grow (client.c:1218-1246 in xfwm4-4.20.0).
    let normalize = |value: u32| value.max(1);
    Ok(is_fixed_size(
        normalize(words[5]),
        normalize(words[6]),
        normalize(words[7]),
        normalize(words[8]),
    ))
}

/// Smallest client size `WM_NORMAL_HINTS` allows, or `None` when the hints
/// declare neither a minimum nor a base size.
///
/// ICCCM 4.1.2.3: `PMinSize` (bit 4) gives words 5-6, `PResizeInc` (bit 6)
/// words 9-10 and `PBaseSize` (bit 8) words 15-16; each of minimum and base
/// stands in for the other when only one is set. A resize increment moves the
/// size in steps from the base, so the smallest accepted size is the minimum
/// rounded up to `base + n * increment`.
pub fn parse_normal_hints_minimum(
    bytes: &[u8],
) -> Result<Option<MinimumClientSize>, PropertyError> {
    const MIN_SIZE: u32 = 1 << 4;
    const RESIZE_INC: u32 = 1 << 6;
    const BASE_SIZE: u32 = 1 << 8;
    let words = cardinals(WM_NORMAL_HINTS, bytes)?;
    let Some(&flags) = words.first() else {
        return Err(PropertyError::Empty {
            property: WM_NORMAL_HINTS,
        });
    };
    let needed = |flag: u32, last_word: usize| -> Result<bool, PropertyError> {
        if flags & flag == 0 {
            return Ok(false);
        }
        if words.len() <= last_word {
            return Err(PropertyError::Length {
                property: WM_NORMAL_HINTS,
                unit: 4 * (last_word + 1),
                actual: bytes.len(),
            });
        }
        Ok(true)
    };
    let min = needed(MIN_SIZE, 6)?.then(|| (words[5], words[6]));
    let base = needed(BASE_SIZE, 16)?.then(|| (words[15], words[16]));
    let increment = needed(RESIZE_INC, 10)?.then(|| (words[9].max(1), words[10].max(1)));
    let Some((min_width, min_height)) = min.or(base) else {
        return Ok(None);
    };
    let (base_width, base_height) = base.or(min).unwrap_or_default();
    let (width_step, height_step) = increment.unwrap_or((1, 1));
    let round_up = |minimum: u32, base: u32, step: u32| {
        if minimum <= base {
            return minimum;
        }
        (minimum - base)
            .div_ceil(step)
            .saturating_mul(step)
            .saturating_add(base)
    };
    Ok(Some(MinimumClientSize {
        width: round_up(min_width, base_width, width_step),
        height: round_up(min_height, base_height, height_step),
    }))
}

/// Largest client size `WM_NORMAL_HINTS` allows (`PMaxSize`, bit 5, words 7-8),
/// or `None` when no maximum is declared or both axes are zero (unlimited).
pub fn parse_normal_hints_maximum(
    bytes: &[u8],
) -> Result<Option<MaximumClientSize>, PropertyError> {
    const MAX_SIZE: u32 = 1 << 5;
    let words = cardinals(WM_NORMAL_HINTS, bytes)?;
    let Some(&flags) = words.first() else {
        return Err(PropertyError::Empty {
            property: WM_NORMAL_HINTS,
        });
    };
    if flags & MAX_SIZE == 0 {
        return Ok(None);
    }
    if words.len() < 9 {
        return Err(PropertyError::Length {
            property: WM_NORMAL_HINTS,
            unit: 36,
            actual: bytes.len(),
        });
    }
    let width = words[7];
    let height = words[8];
    if width == 0 && height == 0 {
        return Ok(None);
    }
    Ok(Some(MaximumClientSize { width, height }))
}
pub fn window_type_from_name(name: &str) -> WindowType {
    match name.strip_prefix("_NET_WM_WINDOW_TYPE_").unwrap_or(name) {
        "NORMAL" => WindowType::Normal,
        "DIALOG" => WindowType::Dialog,
        "UTILITY" => WindowType::Utility,
        "TOOLBAR" => WindowType::Toolbar,
        "SPLASH" => WindowType::Splash,
        "NOTIFICATION" => WindowType::Notification,
        "POPUP_MENU" => WindowType::PopupMenu,
        "DROPDOWN_MENU" => WindowType::DropdownMenu,
        "MENU" => WindowType::Menu,
        "TOOLTIP" => WindowType::Tooltip,
        "DOCK" => WindowType::Dock,
        "DESKTOP" => WindowType::Desktop,
        _ => WindowType::Unknown,
    }
}

/// Structural problem in a property value.
#[derive(Clone, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PropertyError {
    /// The property existed but carried no value at all.
    #[error("{property} carries no value")]
    Empty { property: &'static str },
    /// The value is not a whole number of 32-bit items.
    #[error("{property} is {actual} bytes, not a multiple of {unit}")]
    Length {
        property: &'static str,
        unit: usize,
        actual: usize,
    },
    /// A value cannot be represented by the type Tessera needs.
    #[error("{property} value {value} is out of range")]
    OutOfRange { property: &'static str, value: u32 },
}

/// A structurally invalid property never becomes valid by asking again: every variant is
/// permanent, and a new one must choose its class here.
impl tessera_backend::Classify for PropertyError {
    fn class(&self) -> tessera_backend::ErrorClass {
        match self {
            Self::Empty { .. } | Self::Length { .. } | Self::OutOfRange { .. } => {
                tessera_backend::ErrorClass::Permanent
            }
        }
    }
}

pub(crate) fn cardinals(property: &'static str, bytes: &[u8]) -> Result<Vec<u32>, PropertyError> {
    if !bytes.len().is_multiple_of(4) {
        return Err(PropertyError::Length {
            property,
            unit: 4,
            actual: bytes.len(),
        });
    }
    let (words, _) = bytes.as_chunks::<4>();
    Ok(words.iter().map(|word| u32::from_ne_bytes(*word)).collect())
}

/// Decodes a `CARDINAL[]`/`WINDOW[]` property.
pub fn parse_cardinals(property: &'static str, bytes: &[u8]) -> Result<Vec<u32>, PropertyError> {
    cardinals(property, bytes)
}

/// Decodes a `WINDOW[]` property into opaque window identities.
pub fn parse_window_list(
    property: &'static str,
    bytes: &[u8],
) -> Result<Vec<WindowId>, PropertyError> {
    Ok(cardinals(property, bytes)?
        .into_iter()
        .map(|raw| WindowId::new(u64::from(raw)))
        .collect())
}

/// Decodes a single `CARDINAL` property.
pub fn parse_cardinal(property: &'static str, bytes: &[u8]) -> Result<u32, PropertyError> {
    cardinals(property, bytes)?
        .first()
        .copied()
        .ok_or(PropertyError::Empty { property })
}

/// Decodes `_NET_ACTIVE_WINDOW`; a zero window means "nothing focused".
pub fn parse_active_window(
    property: &'static str,
    bytes: &[u8],
) -> Result<Option<WindowId>, PropertyError> {
    let raw = parse_cardinal(property, bytes)?;
    Ok((raw != 0).then(|| WindowId::new(u64::from(raw))))
}

/// Decodes `_NET_DESKTOP_NAMES` (NUL-separated UTF-8) into desktop names.
///
/// Names are presentation only; identity stays the desktop index. Invalid UTF-8
/// is replaced instead of failing the whole snapshot, because a broken desktop
/// name must not hide every window.
pub fn parse_desktop_names(bytes: &[u8]) -> Vec<String> {
    let bytes = bytes.strip_suffix(&[0]).unwrap_or(bytes);
    if bytes.is_empty() {
        return Vec::new();
    }
    bytes
        .split(|byte| *byte == 0)
        .map(|name| String::from_utf8_lossy(name).into_owned())
        .collect()
}

/// Decodes `_NET_FRAME_EXTENTS` (`[left, right, top, bottom]`, xfwm4-4.20.0
/// `src/hints.c:568-582`).
pub fn parse_frame_extents(bytes: &[u8]) -> Result<FrameExtents, PropertyError> {
    let values = cardinals(NET_FRAME_EXTENTS, bytes)?;
    if values.len() < 4 {
        return Err(PropertyError::Length {
            property: NET_FRAME_EXTENTS,
            unit: 16,
            actual: bytes.len(),
        });
    }
    let mut extents = [0_u32; 4];
    for (slot, value) in extents.iter_mut().zip(values) {
        // Decoration sizes beyond i32 cannot be a real frame; reject instead of
        // silently wrapping them into a negative offset.
        if i32::try_from(value).is_err() {
            return Err(PropertyError::OutOfRange {
                property: NET_FRAME_EXTENTS,
                value,
            });
        }
        *slot = value;
    }
    Ok(FrameExtents::new(
        extents[0], extents[1], extents[2], extents[3],
    ))
}

/// Decodes `_GTK_FRAME_EXTENTS` (`[left, right, top, bottom]`), the invisible
/// margins a client-side-decorated GTK window draws its shadow in, exactly as
/// xfwm4-4.20.0 reads it; `None` when xfwm4 takes the window for server-side
/// decorated.
///
/// xfwm4 reads the property only as `CARDINAL` in format 32 (`getCardinalList`,
/// `src/hints.c:511-513`, `:527`) and honours it only with exactly four values
/// (`clientGetGtkFrameExtents`, `src/client.c:4403`). It casts each value to
/// `int` (`:4408-4411`), so no value makes the property malformed: a value
/// beyond `i32` is still a client-side-decorated window, and since no frame
/// can have a negative margin it counts as zero here.
pub fn gtk_frame_extents(type_: Atom, format: u8, bytes: &[u8]) -> Option<FrameExtents> {
    if type_ != Atom::from(AtomEnum::CARDINAL) || format != 32 {
        return None;
    }
    let values = cardinals(GTK_FRAME_EXTENTS, bytes).ok()?;
    let [left, right, top, bottom] = <[u32; 4]>::try_from(values).ok()?;
    let margin = |value: u32| {
        if i32::try_from(value).is_ok() {
            value
        } else {
            0
        }
    };
    Some(FrameExtents::new(
        margin(left),
        margin(right),
        margin(top),
        margin(bottom),
    ))
}

/// Decodes ICCCM `WM_STATE` and reports whether the window is iconic.
pub fn parse_icccm_iconic(bytes: &[u8]) -> Result<bool, PropertyError> {
    // ICCCM: CARD32 state = 1 (normal) | 3 (iconic), then the icon window.
    Ok(parse_cardinal(WM_STATE, bytes)? == 3)
}

/// The states a `_NET_WM_STATE` list names. The list names every state the window has, so an
/// atom it lacks is a known false.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct NetWmState {
    pub hidden: bool,
    pub fullscreen: bool,
    /// Maximized on both axes, whatever the fullscreen state.
    pub maximized: bool,
    pub modal: bool,
    pub sticky: bool,
}

/// Decodes `_NET_WM_STATE` through the atom table into window-state flags.
pub fn parse_net_wm_state(bytes: &[u8], atoms: &AtomTable) -> Result<NetWmState, PropertyError> {
    let mut state = NetWmState::default();
    let (mut horz, mut vert) = (false, false);
    for atom in cardinals(NET_WM_STATE, bytes)? {
        match atoms.name(atom) {
            Some(NET_WM_STATE_FULLSCREEN) => state.fullscreen = true,
            Some(NET_WM_STATE_MODAL) => state.modal = true,
            Some(NET_WM_STATE_STICKY) => state.sticky = true,
            Some(NET_WM_STATE_HIDDEN) => state.hidden = true,
            Some(NET_WM_STATE_MAXIMIZED_HORZ) => horz = true,
            Some(NET_WM_STATE_MAXIMIZED_VERT) => vert = true,
            // Unknown states are preserved as "not interesting" instead of
            // failing: xfwm4-4.20.0 `src/netwm.c:53-145` writes other states
            // Tessera does not model.
            _ => {}
        }
    }
    state.maximized = horz && vert;
    Ok(state)
}

/// The one construction of a client's [`WindowState`] from its properties: `net_wm_state` and
/// `icccm_iconic` are `None` when the window does not carry `_NET_WM_STATE` or `WM_STATE`.
///
/// xfwm4 writes `_NET_WM_STATE` on every managed client, so a missing list is an unread state,
/// never "no state". `desktop` is the client's `_NET_WM_DESKTOP` and `current` the root's
/// `_NET_CURRENT_DESKTOP`: off-space is the contract rule over the window's membership, and
/// unread when the current desktop was not read.
pub fn window_state(
    net_wm_state: Option<NetWmState>,
    icccm_iconic: Option<bool>,
    fixed_size: Observed<bool>,
    desktop: Option<u32>,
    current: Option<u32>,
) -> WindowState {
    let unread = Observed::Unknown(Unobserved::Unread);
    let listed = |fact: fn(&NetWmState) -> bool| {
        net_wm_state
            .as_ref()
            .map_or(unread, |state| Observed::Known(fact(state)))
    };
    let iconic = match (net_wm_state.map(|state| state.hidden), icccm_iconic) {
        (None, None) => unread,
        (hidden, iconic) => Observed::Known(hidden == Some(true) || iconic == Some(true)),
    };
    // The all-desktops marker is authoritative even without a STICKY state atom.
    let sticky = if is_all_desktops(desktop) {
        Observed::Known(true)
    } else {
        listed(|state| state.sticky)
    };
    WindowState::observed(WindowFacts {
        iconic,
        fullscreen: listed(|state| state.fullscreen),
        maximized: listed(|state| state.maximized),
        modal: listed(|state| state.modal),
        sticky,
        off_space: current.map_or(unread, |current| {
            let membership = window_membership(desktop, sticky.is_known_true(), current);
            tessera_backend::facets::off_space(&membership, tessera_core::WorkspaceId::new(current))
        }),
        fixed_size,
    })
}

/// `WM_TRANSIENT_FOR` as a parent relation: an absent property or the ICCCM `None`
/// window (0) is [`ParentRelation::KnownNone`]; a malformed value is
/// [`ParentRelation::Unknown`], never "no parent".
pub fn parse_transient_for(property: Option<&[u8]>) -> ParentRelation {
    match property.map(|bytes| parse_cardinal(WM_TRANSIENT_FOR, bytes)) {
        None | Some(Ok(0)) => ParentRelation::KnownNone,
        Some(Ok(raw)) => ParentRelation::Parent(WindowId::new(u64::from(raw))),
        Some(Err(_)) => ParentRelation::Unknown,
    }
}

/// Decodes a text property. If `type_` is `STRING` (ICCCM ISO-8859-1), it is
/// decoded as Latin-1 (`bytes.iter().map(|&b| char::from(b)).collect()`);
/// other types (e.g. `UTF8_STRING`) are decoded via [`String::from_utf8_lossy`].
/// A stray trailing NUL is dropped and the result is trimmed.
pub fn parse_property_text(type_: Atom, bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    let slice = &bytes[..end];
    if type_ == u32::from(AtomEnum::STRING) {
        slice
            .iter()
            .map(|&b| char::from(b))
            .collect::<String>()
            .trim()
            .to_owned()
    } else {
        parse_text(slice)
    }
}

/// Decodes `_NET_WM_NAME`/`WM_NAME` bytes; a stray trailing NUL is dropped.
pub fn parse_text(bytes: &[u8]) -> String {
    let end = bytes
        .iter()
        .position(|byte| *byte == 0)
        .unwrap_or(bytes.len());
    String::from_utf8_lossy(&bytes[..end]).trim().to_owned()
}

/// Interprets normalized `WM_NORMAL_HINTS` bounds using Xfwm4 4.20.0's resize rule.
pub const fn is_fixed_size(
    min_width: u32,
    min_height: u32,
    max_width: u32,
    max_height: u32,
) -> bool {
    min_width >= max_width && min_height >= max_height
}
#[cfg(test)]
mod tests {
    #[test]
    fn a_malformed_property_is_a_permanent_failure() {
        use tessera_backend::{Classify, ErrorClass};
        for error in [
            PropertyError::Empty { property: "P" },
            PropertyError::Length {
                property: "P",
                unit: 4,
                actual: 3,
            },
            PropertyError::OutOfRange {
                property: "P",
                value: 1,
            },
        ] {
            assert_eq!(error.class(), ErrorClass::Permanent, "{error}");
        }
    }

    use super::{PropertyError, parse_desktop_names};

    #[test]
    fn desktop_names_keep_empty_positions() {
        assert_eq!(parse_desktop_names(b"Web\0\0Mail\0"), ["Web", "", "Mail"]);
    }
}
