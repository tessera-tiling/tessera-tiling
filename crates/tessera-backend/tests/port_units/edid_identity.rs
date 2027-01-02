// SPDX-License-Identifier: GPL-3.0-or-later
use tessera_backend::{EdidIdentity, parse_edid};
use tessera_backend_test_support::assert_eq;
use tessera_backend_test_support::contract::monitors::{edid, with_descriptor};

fn key(bytes: &[u8]) -> Option<String> {
    parse_edid(bytes).map(|identity| identity.key())
}

fn label(bytes: &[u8]) -> String {
    parse_edid(bytes).expect("an EDID").label()
}

#[rstest::rstest]
#[case::a_serial("DEL", 0xa0b1, 0x0012_ab34, "del-a0b1-0012ab34")]
#[case::no_serial("BOE", 0x0a1b, 0, "boe-0a1b")]
#[case::all_bits_of_the_serial("DEL", 0xa0b1, u32::MAX, "del-a0b1")]
#[case::a_placeholder_that_counts("DEL", 0xa0b1, 0x0101_0101, "del-a0b1-01010101")]
#[case::a_virtualbox_screen("VBX", 0, 0x0438_0780, "vbx-0000")]
#[case::a_virtualbox_product("VBX", 1, 7, "vbx-0001-00000007")]
#[case::the_first_and_last_letter("AZA", 0xffff, 1, "aza-ffff-00000001")]
fn the_numbers_make_the_key(
    #[case] maker: &str,
    #[case] product: u16,
    #[case] serial: u32,
    #[case] expected: &str,
) {
    assert_eq!(
        key(&edid(maker, product, serial)).as_deref(),
        Some(expected)
    );
}

/// The numbers that macOS gives and the bytes that the other systems give are one identity.
#[test]
fn numbers_and_bytes_give_the_same_identity() {
    assert_eq!(
        EdidIdentity::from_numbers(0x10ac, 0xa0b1, 0x0012_ab34),
        parse_edid(&edid("DEL", 0xa0b1, 0x0012_ab34))
    );
}

#[rstest::rstest]
#[case::the_unknown_maker_of_macos(0x756e_6b6e, 0x717)]
#[case::no_maker(0, 1)]
#[case::a_letter_above_z(27 << 10 | 1 << 5 | 1, 1)]
#[case::the_reserved_bit(0x8000 | 0x10ac, 1)]
#[case::a_product_of_more_than_16_bits(0x10ac, 0x1_0000)]
fn numbers_that_no_edid_has_are_refused(#[case] maker: u32, #[case] product: u32) {
    assert_eq!(EdidIdentity::from_numbers(maker, product, 7), None);
}

#[test]
fn only_the_first_block_counts() {
    let mut bytes = edid("DEL", 0xa0b1, 7);
    let expected = key(&bytes);
    assert!(expected.is_some());
    bytes[126] = 3;
    assert_eq!(key(&bytes), expected, "three blocks announced, none there");
    bytes.extend([0xff; 128 + 5]);
    assert_eq!(key(&bytes), expected, "a cut second block");
    assert_eq!(key(&bytes[..127]), None);
    assert_eq!(key(&[]), None);
}

#[test]
fn a_broken_header_is_refused() {
    let mut bytes = edid("DEL", 0xa0b1, 7);
    bytes[7] = 1;
    assert_eq!(key(&bytes), None);
}

#[rstest::rstest]
#[case::padded(b"DELL U2720Q\n ", "DELL U2720Q")]
#[case::full_length(b"DELL U2720QMX", "DELL U2720QMX")]
#[case::blank(b"\n", "DEL A0B1")]
#[case::a_control_character(b"DELL\x07U2720Q\n", "DEL A0B1")]
#[case::another_code_page(b"DELL \xe9\n", "DEL A0B1")]
fn the_label_is_the_model_name_when_a_person_can_read_it(
    #[case] text: &[u8],
    #[case] expected: &str,
) {
    let plain = edid("DEL", 0xa0b1, 7);
    let named = with_descriptor(plain.clone(), 0xfc, text);
    assert_eq!(label(&named), expected);
    assert_eq!(key(&named), key(&plain), "the name is not in the key");
}

#[test]
fn the_text_serial_is_neither_in_the_key_nor_in_the_label() {
    let bytes = with_descriptor(edid("BOE", 0x0a1b, 0), 0xff, b"TEXT-1\n");
    assert_eq!(key(&bytes).as_deref(), Some("boe-0a1b"));
    assert_eq!(label(&bytes), "BOE 0A1B");
}

#[test]
fn debug_shows_no_content() {
    let bytes = with_descriptor(edid("DEL", 0xa0b1, 0x0012_ab34), 0xfc, b"U2720Q\n");
    assert_eq!(
        format!("{:?}", parse_edid(&bytes).unwrap()),
        "EdidIdentity([redacted])"
    );
}
