// SPDX-License-Identifier: GPL-3.0-or-later
use std::{
    ops::Range,
    sync::{LazyLock, OnceLock},
};

static GEOMETRY: LazyLock<String> = LazyLock::new(|| {
    let packed = include_bytes!(concat!(env!("OUT_DIR"), "/plates.deflate"));
    String::from_utf8(
        miniz_oxide::inflate::decompress_to_vec(packed).expect("approved artwork archive"),
    )
    .expect("UTF-8 artwork")
});
static PLATES: LazyLock<Vec<Plate>> =
    LazyLock::new(|| Vec::from(include!(concat!(env!("OUT_DIR"), "/plates.rs"))));

struct Plate {
    name: &'static str,
    range: Range<usize>,
    colors: &'static [(&'static str, &'static str)],
    dark: OnceLock<String>,
}
impl Plate {
    const fn new(
        name: &'static str,
        range: Range<usize>,
        colors: &'static [(&'static str, &'static str)],
    ) -> Self {
        Self {
            name,
            range,
            colors,
            dark: OnceLock::new(),
        }
    }
}

pub(super) fn source(name: &str, dark: bool) -> Option<&'static str> {
    let i = PLATES.binary_search_by_key(&name, |p| p.name).ok()?;
    let plate = &PLATES[i];
    let source = &GEOMETRY[plate.range.clone()];
    if !dark || plate.colors.is_empty() {
        return Some(source);
    }
    Some(plate.dark.get_or_init(|| {
        let mut out = String::with_capacity(source.len());
        let mut pos = 0;
        for (i, _) in source.match_indices('#') {
            if let Some((_, to)) = plate
                .colors
                .iter()
                .find(|(from, _)| source[i..].starts_with(from))
            {
                out.push_str(&source[pos..i]);
                out.push_str(to);
                pos = i + 7;
            }
        }
        out.push_str(&source[pos..]);
        out
    }))
}
