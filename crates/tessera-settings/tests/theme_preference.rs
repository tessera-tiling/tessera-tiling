// SPDX-License-Identifier: GPL-3.0-or-later
//! `ThemePreference` reads each stored name and falls back to `Auto`.

use serde::Deserialize;
use serde::de::IntoDeserializer;
use serde::de::value::{Error, MapDeserializer, StrDeserializer};
use tessera_settings::{Preferences, ThemePreference};

fn read_preferences(pairs: &[(&str, &str)]) -> Preferences {
    Preferences::deserialize(MapDeserializer::<_, Error>::new(pairs.iter().copied()))
        .expect("preferences decode")
}

#[test]
fn each_stored_name_maps_to_its_variant() {
    assert_eq!(ThemePreference::from_value("auto"), ThemePreference::Auto);
    assert_eq!(ThemePreference::from_value("light"), ThemePreference::Light);
    assert_eq!(ThemePreference::from_value("dark"), ThemePreference::Dark);
}

#[test]
fn an_unknown_name_reads_as_auto() {
    assert_eq!(ThemePreference::from_value("sepia"), ThemePreference::Auto);
    assert_eq!(ThemePreference::from_value(""), ThemePreference::Auto);
}

#[test]
fn serde_reads_the_kebab_case_names() {
    for (stored, expected) in [
        ("auto", ThemePreference::Auto),
        ("light", ThemePreference::Light),
        ("dark", ThemePreference::Dark),
    ] {
        let decoded: StrDeserializer<Error> = stored.into_deserializer();
        assert_eq!(
            ThemePreference::deserialize(decoded).expect("known name"),
            expected,
            "{stored}"
        );
    }
}

#[test]
fn a_missing_key_reads_as_auto() {
    assert_eq!(read_preferences(&[]).theme, ThemePreference::Auto);
    assert_eq!(Preferences::default().theme, ThemePreference::Auto);
}

#[test]
fn a_stored_theme_is_read_into_preferences() {
    assert_eq!(
        read_preferences(&[("theme", "dark")]).theme,
        ThemePreference::Dark
    );
    assert_eq!(
        read_preferences(&[("theme", "light")]).theme,
        ThemePreference::Light
    );
}
