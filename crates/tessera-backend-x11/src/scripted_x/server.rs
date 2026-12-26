// SPDX-License-Identifier: GPL-3.0-or-later
//! The scripted server: interned atoms, the script it answers from, and the request log.

use super::*;

/// The server side: interned atoms, the script, and the request log.
#[derive(Default)]
pub struct Server {
    pub atoms: HashMap<String, u32>,
    pub script: Script,
    /// Every opcode the session sent, in order.
    pub log: Vec<u8>,
}

impl Server {
    pub(super) fn atom(&mut self, name: &str) -> u32 {
        let next = FIRST_ATOM + u32::try_from(self.atoms.len()).expect("few atoms");
        *self.atoms.entry(name.to_owned()).or_insert(next)
    }

    pub(super) fn name(&self, atom: u32) -> String {
        self.atoms
            .iter()
            .find(|(_, id)| **id == atom)
            .map(|(name, _)| name.clone())
            .unwrap_or_default()
    }

    pub(super) fn event(&mut self, spec: &EventSpec, sequence: u16) -> [u8; 32] {
        match spec {
            EventSpec::ConfigureRoot => configure(ROOT, sequence),
            EventSpec::Configure(window) => configure(*window, sequence),
            EventSpec::ConfigureOr(window, override_redirect) => {
                configure_override(*window, sequence, *override_redirect)
            }
            EventSpec::Map(window, override_redirect) => MapNotifyEvent {
                response_type: 19,
                sequence,
                event: ROOT,
                window: *window,
                override_redirect: *override_redirect,
            }
            .into(),
            EventSpec::Destroy(window) => DestroyNotifyEvent {
                response_type: 17,
                sequence,
                event: ROOT,
                window: *window,
            }
            .into(),
            EventSpec::Unmap(window) => UnmapNotifyEvent {
                response_type: 18,
                sequence,
                event: ROOT,
                window: *window,
                from_configure: false,
            }
            .into(),
            EventSpec::Property(window, name) => {
                let atom = self.atom(name);
                PropertyNotifyEvent {
                    response_type: 28,
                    sequence,
                    window: *window,
                    atom,
                    time: 0,
                    state: Property::NEW_VALUE,
                }
                .into()
            }
            EventSpec::Enter(window) => EnterNotifyEvent {
                response_type: 7,
                detail: NotifyDetail::ANCESTOR,
                sequence,
                time: 0,
                root: ROOT,
                event: *window,
                child: 0,
                root_x: 10,
                root_y: 10,
                event_x: 10,
                event_y: 10,
                state: Default::default(),
                mode: NotifyMode::NORMAL,
                same_screen_focus: 1,
            }
            .into(),
            EventSpec::Leave(window, detail) => LeaveNotifyEvent {
                response_type: 8,
                detail: *detail,
                sequence,
                time: 0,
                root: ROOT,
                event: *window,
                child: 0,
                root_x: 60,
                root_y: 60,
                event_x: 60,
                event_y: 60,
                state: Default::default(),
                mode: NotifyMode::NORMAL,
                same_screen_focus: 1,
            }
            .into(),
        }
    }

    /// The window manager's reaction to a client message: the state the message asks for is
    /// applied to the window's properties, the way xfwm4 applies it.
    pub(super) fn apply_client_message(&mut self, event: &[u8]) {
        if event.first() != Some(&CLIENT_MESSAGE) || event.get(1) != Some(&32) {
            return;
        }
        let word =
            |offset: usize| u32::from_le_bytes(event[offset..offset + 4].try_into().unwrap());
        let (window, message) = (word(4), word(8));
        let data: Vec<u32> = (0..5).map(|index| word(12 + index * 4)).collect();
        let name = self.name(message);
        // The window manager changes the property and the server announces it, the way a real
        // one does: a client that cached the property learns it changed.
        let mut changed = None;
        match name.as_str() {
            "_NET_ACTIVE_WINDOW" if !self.script.gone.contains(&window) => {
                let hidden = self.atom("_NET_WM_STATE_HIDDEN");
                let properties = &mut self.script.properties;
                if let Some(states) = properties.get_mut(&(window, "_NET_WM_STATE".to_owned())) {
                    states.retain(|atom| *atom != hidden);
                }
                properties.insert((window, "WM_STATE".to_owned()), vec![1, 0]);
                properties.insert((ROOT, "_NET_ACTIVE_WINDOW".to_owned()), vec![window]);
                self.script.events.extend([
                    EventSpec::Property(ROOT, "_NET_ACTIVE_WINDOW"),
                    EventSpec::Property(window, "WM_STATE"),
                ]);
                changed = Some("_NET_WM_STATE");
            }
            "_NET_WM_DESKTOP" => {
                self.script
                    .properties
                    .insert((window, "_NET_WM_DESKTOP".to_owned()), vec![data[0]]);
                changed = Some("_NET_WM_DESKTOP");
            }
            "_NET_WM_STATE" => {
                let key = (window, "_NET_WM_STATE".to_owned());
                let mut states = self
                    .script
                    .properties
                    .get(&key)
                    .cloned()
                    .unwrap_or_default();
                for atom in [data[1], data[2]] {
                    if atom == 0 {
                        continue;
                    }
                    let present = states.contains(&atom);
                    // EWMH: 0 removes, 1 adds, 2 toggles.
                    let add = match data[0] {
                        1 => true,
                        2 => !present,
                        _ => false,
                    };
                    if add {
                        if !present {
                            states.push(atom);
                        }
                    } else {
                        states.retain(|state| *state != atom);
                    }
                }
                self.script.properties.insert(key, states);
                changed = Some("_NET_WM_STATE");
            }
            "_NET_MOVERESIZE_WINDOW" => {
                self.script.frames.insert(
                    window,
                    [
                        data[1] as i32,
                        data[2] as i32,
                        data[3] as i32,
                        data[4] as i32,
                    ],
                );
                // The manager moved the window: the server announces the new geometry.
                self.script.events.push(EventSpec::Configure(window));
            }
            "_NET_CURRENT_DESKTOP" => {
                self.script
                    .properties
                    .insert((ROOT, "_NET_CURRENT_DESKTOP".to_owned()), vec![data[0]]);
                changed = Some("_NET_CURRENT_DESKTOP");
            }
            "WM_CHANGE_STATE" => {
                self.script
                    .properties
                    .insert((window, "WM_STATE".to_owned()), vec![data[0], 0]);
                changed = Some("WM_STATE");
            }
            _ => {}
        }
        if let Some(property) = changed {
            self.script
                .events
                .push(EventSpec::Property(window, property));
        }
    }

    /// The reply to one request, `None` for a request without one.
    pub(super) fn answer(&mut self, opcode: u8, body: &[u8], sequence: u16) -> Option<Vec<u8>> {
        let word = |offset: usize| u32::from_le_bytes(body[offset..offset + 4].try_into().unwrap());
        let mut reply = vec![0_u8; 32];
        reply[0] = 1;
        reply[2..4].copy_from_slice(&sequence.to_le_bytes());
        if opcode == RANDR_MAJOR {
            return self.answer_randr(body, sequence);
        }
        match opcode {
            X_INTERN_ATOM => {
                let length = usize::from(u16::from_le_bytes([body[4], body[5]]));
                let name = String::from_utf8_lossy(&body[8..8 + length]).into_owned();
                let atom = self.atom(&name);
                reply[8..12].copy_from_slice(&atom.to_le_bytes());
            }
            X_GET_ATOM_NAME => {
                let name = self.name(word(4));
                reply[8..10].copy_from_slice(&(name.len() as u16).to_le_bytes());
                extend_padded(&mut reply, name.as_bytes());
            }
            X_GET_PROPERTY => {
                let (window, property) = (word(4), word(8));
                let name = self.name(property);
                if let Some(items) = self.script.properties.get(&(window, name)) {
                    reply[1] = 32;
                    reply[8..12].copy_from_slice(&6_u32.to_le_bytes());
                    reply[16..20].copy_from_slice(&(items.len() as u32).to_le_bytes());
                    let bytes: Vec<u8> = items.iter().flat_map(|item| item.to_le_bytes()).collect();
                    extend_padded(&mut reply, &bytes);
                }
            }
            X_GET_GEOMETRY => {
                reply[1] = 24;
                reply[8..12].copy_from_slice(&ROOT.to_le_bytes());
                if word(4) == ROOT {
                    reply[16..18].copy_from_slice(&SCREEN.0.to_le_bytes());
                    reply[18..20].copy_from_slice(&SCREEN.1.to_le_bytes());
                } else if let Some(frame) = self.script.frames.get(&word(4)) {
                    // The window manager moved the window: the geometry it was asked for.
                    reply[12..14].copy_from_slice(&(frame[0] as i16).to_le_bytes());
                    reply[14..16].copy_from_slice(&(frame[1] as i16).to_le_bytes());
                    reply[16..18].copy_from_slice(&(frame[2] as u16).to_le_bytes());
                    reply[18..20].copy_from_slice(&(frame[3] as u16).to_le_bytes());
                } else {
                    reply[16..18].copy_from_slice(&UNMOVED_SIZE.0.to_le_bytes());
                    reply[18..20].copy_from_slice(&UNMOVED_SIZE.1.to_le_bytes());
                }
            }
            // The attributes the background path reads: a viewable input-output window on the
            // visual the setup declares.
            X_GET_WINDOW_ATTRIBUTES => {
                use x11rb::protocol::xproto::{
                    BackingStore, EventMask, GetWindowAttributesReply, Gravity, MapState,
                    WindowClass,
                };
                return Some(finish(
                    GetWindowAttributesReply {
                        backing_store: BackingStore::NOT_USEFUL,
                        sequence,
                        length: 0,
                        visual: VISUAL,
                        class: WindowClass::INPUT_OUTPUT,
                        bit_gravity: Gravity::NORTH_WEST,
                        win_gravity: Gravity::NORTH_WEST,
                        backing_planes: 0,
                        backing_pixel: 0,
                        save_under: false,
                        map_is_installed: false,
                        map_state: MapState::VIEWABLE,
                        override_redirect: false,
                        colormap: 0,
                        all_event_masks: EventMask::NO_EVENT,
                        your_event_mask: EventMask::NO_EVENT,
                        do_not_propagate_mask: EventMask::NO_EVENT,
                    }
                    .serialize()
                    .to_vec(),
                ));
            }
            X_QUERY_TREE => reply[8..12].copy_from_slice(&ROOT.to_le_bytes()),
            // The pick's active pointer grab and any keyboard grab: the server grants them.
            X_GRAB_POINTER | X_GRAB_KEYBOARD => {
                use x11rb::protocol::xproto::{GrabKeyboardReply, GrabPointerReply, GrabStatus};
                return Some(finish(if opcode == X_GRAB_POINTER {
                    GrabPointerReply {
                        status: GrabStatus::SUCCESS,
                        sequence,
                        length: 0,
                    }
                    .serialize()
                    .to_vec()
                } else {
                    GrabKeyboardReply {
                        status: GrabStatus::SUCCESS,
                        sequence,
                        length: 0,
                    }
                    .serialize()
                    .to_vec()
                }));
            }
            // The keymap the hotkey path reads: one keysym per keycode, the scripted ones bound.
            X_GET_KEYBOARD_MAPPING => {
                use x11rb::protocol::xproto::GetKeyboardMappingReply;
                let (first, count) = (body[4], usize::from(body[5]));
                let mut keysyms = vec![0; count];
                for (keycode, keysym) in SCRIPTED_KEYSYMS {
                    if keycode >= first && usize::from(keycode - first) < count {
                        keysyms[usize::from(keycode - first)] = keysym;
                    }
                }
                return Some(finish(
                    GetKeyboardMappingReply {
                        keysyms_per_keycode: 1,
                        sequence,
                        keysyms,
                    }
                    .serialize(),
                ));
            }
            // Eight modifiers, none of them bound to a keycode.
            X_GET_MODIFIER_MAPPING => {
                use x11rb::protocol::xproto::GetModifierMappingReply;
                return Some(finish(
                    GetModifierMappingReply {
                        sequence,
                        length: 2,
                        keycodes: vec![0; 8],
                    }
                    .serialize(),
                ));
            }
            X_QUERY_POINTER => {
                reply[1] = 1;
                reply[8..12].copy_from_slice(&ROOT.to_le_bytes());
            }
            X_TRANSLATE_COORDINATES => {
                reply[1] = 1;
                // An unparented window's origin in the root is where the manager moved it.
                if let Some(frame) = self.script.frames.get(&word(4)) {
                    reply[12..14].copy_from_slice(&(frame[0] as i16).to_le_bytes());
                    reply[14..16].copy_from_slice(&(frame[1] as i16).to_le_bytes());
                }
            }
            X_GET_INPUT_FOCUS => reply[8..12].copy_from_slice(&ROOT.to_le_bytes()),
            X_QUERY_EXTENSION => {
                let length = usize::from(u16::from_le_bytes([body[4], body[5]]));
                let name = String::from_utf8_lossy(&body[8..8 + length]).into_owned();
                // `present` is one byte and `major_opcode` the next: the typed reply places
                // them, a hand-written one reads as major 0.
                let randr = name == "RANDR";
                return Some(finish(
                    x11rb::protocol::xproto::QueryExtensionReply {
                        sequence,
                        length: 0,
                        present: randr,
                        major_opcode: if randr { RANDR_MAJOR } else { 0 },
                        first_event: if randr { RANDR_FIRST_EVENT } else { 0 },
                        first_error: if randr { RANDR_FIRST_ERROR } else { 0 },
                    }
                    .serialize()
                    .to_vec(),
                ));
            }
            // Every other request the drain sends has no reply.
            opcode if opcode < 128 && !matches!(opcode, 3 | 23 | 26 | 31 | 39 | 84 | 101) => {
                return None;
            }
            other => panic!("the scripted server cannot answer opcode {other}"),
        }
        let extra = u32::try_from((reply.len() - 32) / 4).expect("short reply");
        reply[4..8].copy_from_slice(&extra.to_le_bytes());
        Some(reply)
    }

    /// One RandR reply, built from the typed reply and serialized by `x11rb`.
    ///
    /// The server negotiates RandR 1.4, so the session takes its physical-output path: one
    /// monitor per connected output driving a CRTC, with no `GetMonitors`.
    pub(super) fn answer_randr(&self, body: &[u8], sequence: u16) -> Option<Vec<u8>> {
        use x11rb::protocol::randr::{
            Connection, GET_CRTC_INFO_REQUEST, GET_OUTPUT_INFO_REQUEST, GET_OUTPUT_PRIMARY_REQUEST,
            GET_OUTPUT_PROPERTY_REQUEST, GET_SCREEN_RESOURCES_REQUEST, GetCrtcInfoReply,
            GetOutputInfoReply, GetOutputPrimaryReply, GetOutputPropertyReply,
            GetScreenResourcesReply, QUERY_VERSION_REQUEST, QueryVersionReply,
            Rotation as X11Rotation, SELECT_INPUT_REQUEST, SetConfig,
        };
        use x11rb::protocol::render::SubPixel;

        let word = |offset: usize| u32::from_le_bytes(body[offset..offset + 4].try_into().unwrap());
        let outputs = &self.script.outputs;
        match body[1] {
            // Selecting RandR events answers nothing; a reply here would desync the client.
            SELECT_INPUT_REQUEST => None,
            QUERY_VERSION_REQUEST => Some(finish(
                QueryVersionReply {
                    sequence,
                    length: 0,
                    major_version: 1,
                    minor_version: 4,
                }
                .serialize()
                .to_vec(),
            )),
            GET_SCREEN_RESOURCES_REQUEST => Some(finish(
                GetScreenResourcesReply {
                    sequence,
                    length: 0,
                    timestamp: 1,
                    config_timestamp: 1,
                    crtcs: outputs.iter().map(|output| output.crtc).collect(),
                    outputs: outputs.iter().map(|output| output.id).collect(),
                    modes: Vec::new(),
                    names: Vec::new(),
                }
                .serialize(),
            )),
            GET_OUTPUT_PRIMARY_REQUEST => Some(finish(
                GetOutputPrimaryReply {
                    sequence,
                    length: 0,
                    output: outputs
                        .iter()
                        .find(|output| output.primary)
                        .map_or(0, |output| output.id),
                }
                .serialize()
                .to_vec(),
            )),
            GET_OUTPUT_INFO_REQUEST => {
                let id = word(4);
                // An output the script does not list is disconnected: a real answer the
                // session skips, never a missing reply.
                let output = outputs.iter().find(|output| output.id == id);
                let (crtc, name, connection) =
                    output.map_or((0, Vec::new(), Connection::DISCONNECTED), |output| {
                        (
                            output.crtc,
                            output.name.as_bytes().to_vec(),
                            Connection::CONNECTED,
                        )
                    });
                Some(finish(
                    GetOutputInfoReply {
                        status: SetConfig::SUCCESS,
                        sequence,
                        length: 0,
                        timestamp: 1,
                        crtc,
                        mm_width: 0,
                        mm_height: 0,
                        connection,
                        subpixel_order: SubPixel::UNKNOWN,
                        num_preferred: 0,
                        crtcs: vec![crtc],
                        modes: Vec::new(),
                        clones: Vec::new(),
                        name,
                    }
                    .serialize(),
                ))
            }
            GET_CRTC_INFO_REQUEST => {
                let id = word(4);
                let output = outputs.iter().find(|output| output.crtc == id);
                Some(finish(
                    GetCrtcInfoReply {
                        status: SetConfig::SUCCESS,
                        sequence,
                        length: 0,
                        timestamp: 1,
                        x: output.map_or(0, |output| output.x),
                        y: output.map_or(0, |output| output.y),
                        width: output.map_or(0, |output| output.width),
                        height: output.map_or(0, |output| output.height),
                        mode: 0,
                        rotation: output.map_or(X11Rotation::ROTATE0, |output| output.rotation),
                        rotations: output.map_or(X11Rotation::ROTATE0, |output| output.rotation),
                        outputs: output.map_or_else(Vec::new, |output| vec![output.id]),
                        possible: output.map_or_else(Vec::new, |output| vec![output.id]),
                    }
                    .serialize(),
                ))
            }
            // An output without the property has the type `None`: an answer and not a failure.
            GET_OUTPUT_PROPERTY_REQUEST => {
                let edid = outputs
                    .iter()
                    .find(|output| output.id == word(4))
                    .and_then(|output| output.edid.clone());
                let type_ = edid
                    .as_ref()
                    .map_or(0, |_| u32::from(x11rb::protocol::xproto::AtomEnum::INTEGER));
                let data = edid.unwrap_or_default();
                Some(finish(
                    GetOutputPropertyReply {
                        format: 8,
                        sequence,
                        length: 0,
                        type_,
                        bytes_after: 0,
                        num_items: u32::try_from(data.len()).unwrap(),
                        data,
                    }
                    .serialize(),
                ))
            }
            other => panic!("the scripted server cannot answer RandR minor opcode {other}"),
        }
    }
}

/// Pads a serialized reply to the X reply shape and states its length in four-byte words.
pub(super) fn finish(mut bytes: Vec<u8>) -> Vec<u8> {
    if bytes.len() < 32 {
        bytes.resize(32, 0);
    }
    bytes.resize(bytes.len().next_multiple_of(4), 0);
    let words = (bytes.len() - 32) / 4;
    bytes[4..8].copy_from_slice(&u32::try_from(words).expect("short reply").to_le_bytes());
    bytes
}

pub fn extend_padded(reply: &mut Vec<u8>, bytes: &[u8]) {
    reply.extend_from_slice(bytes);
    reply.resize(reply.len() + (4 - bytes.len() % 4) % 4, 0);
}

pub fn configure(window: u32, sequence: u16) -> [u8; 32] {
    configure_override(window, sequence, false)
}

pub fn configure_override(window: u32, sequence: u16, override_redirect: bool) -> [u8; 32] {
    ConfigureNotifyEvent {
        response_type: 22,
        sequence,
        event: window,
        window,
        above_sibling: 0,
        x: 0,
        y: 0,
        width: SCREEN.0,
        height: SCREEN.1,
        border_width: 0,
        override_redirect,
    }
    .into()
}

pub fn setup() -> Vec<u8> {
    let setup = Setup {
        status: 1,
        protocol_major_version: 11,
        resource_id_base: 0x0400_0000,
        resource_id_mask: 0x001f_ffff,
        maximum_request_length: 0xffff,
        image_byte_order: Default::default(),
        bitmap_format_bit_order: Default::default(),
        bitmap_format_scanline_unit: 32,
        bitmap_format_scanline_pad: 32,
        min_keycode: 8,
        max_keycode: 255,
        roots: vec![Screen {
            root: ROOT,
            width_in_pixels: SCREEN.0,
            height_in_pixels: SCREEN.1,
            root_depth: 24,
            allowed_depths: vec![x11rb::protocol::xproto::Depth {
                depth: 24,
                visuals: vec![x11rb::protocol::xproto::Visualtype {
                    visual_id: VISUAL,
                    class: x11rb::protocol::xproto::VisualClass::TRUE_COLOR,
                    red_mask: 0x00ff_0000,
                    green_mask: 0x0000_ff00,
                    blue_mask: 0x0000_00ff,
                    bits_per_rgb_value: 24,
                    colormap_entries: 256,
                }],
            }],
            ..Default::default()
        }],
        ..Default::default()
    };
    let mut bytes = setup.serialize();
    let length = u16::try_from((bytes.len() - 8) / 4).expect("short setup");
    bytes[6..8].copy_from_slice(&length.to_le_bytes());
    bytes
}
