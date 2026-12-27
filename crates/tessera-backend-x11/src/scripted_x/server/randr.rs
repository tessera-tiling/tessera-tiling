// SPDX-License-Identifier: GPL-3.0-or-later
//! RandR replies for the scripted X server.

use super::*;

impl Server {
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
            // Selecting RandR events has no reply. Sending one would desync the client.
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
                // An unlisted output gives a disconnected reply, not a missing reply.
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
