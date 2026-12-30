// SPDX-License-Identifier: GPL-3.0-or-later
use super::*;
use crate::hud::HUD_CARD;
use tessera_ui_test_support::assert_eq;

fn sign(level: Level, dark: bool, scale: u32) -> Option<Thumbnail> {
    let side = HUD_CARD.sign * scale;
    level
        .hud_sign_artwork()?
        .frame(dark, None, None, Playback::Still)?
        .raster(side, side)
}

/// A painter is compared with this raster, and two blank pictures are equal.
#[test]
fn hud_sign_present_in_the_neutral_raster() {
    for dark in [false, true] {
        for scale in [1, 2] {
            for level in [Level::Warning, Level::Failure] {
                let image = sign(level, dark, scale)
                    .unwrap_or_else(|| panic!("no raster: {level:?} dark={dark} scale={scale}"));
                let side = (HUD_CARD.sign * scale) as usize;
                assert_eq!((image.width, image.height), (side, side));
                assert!(
                    image.rgba.as_chunks::<4>().0.iter().any(|p| p[3] != 0),
                    "blank raster: {level:?} dark={dark} scale={scale}"
                );
            }
            for level in [Level::Info, Level::Success] {
                assert!(sign(level, dark, scale).is_none(), "{level:?} has a sign");
            }
        }
    }
}

#[test]
#[ignore = "prints timings; run it alone in the release profile"]
fn raster_timing() {
    use std::{
        collections::HashMap,
        hint::black_box,
        sync::{Arc, Mutex},
        time::Instant,
    };
    const RUNS: usize = 9;
    const RASTERS: u32 = 500;
    const LOOKUPS: u32 = 100_000;
    let time = |rounds: u32, work: &mut dyn FnMut()| {
        let start = Instant::now();
        for _ in 0..rounds {
            work();
        }
        start.elapsed().as_nanos() / u128::from(rounds)
    };
    for level in [Level::Warning, Level::Failure] {
        for scale in [1, 2] {
            let held = Arc::new(sign(level, false, scale).expect("a sign"));
            // As many bytes as the identity of a symbol picture has, to hash the same amount.
            let key = ([7_u8; 16], [u64::from(scale); 3]);
            let cache = Mutex::new(HashMap::from([(key, Arc::downgrade(&held))]));
            let lookup = || cache.lock().unwrap().get(black_box(&key))?.upgrade();
            assert!(Arc::ptr_eq(&held, &lookup().expect("a held raster")));
            let (mut rasters, mut lookups) = (Vec::new(), Vec::new());
            for _ in 0..RUNS {
                rasters.push(time(RASTERS, &mut || {
                    assert!(black_box(sign(black_box(level), false, scale)).is_some());
                }));
                lookups.push(time(LOOKUPS, &mut || {
                    assert!(black_box(lookup()).is_some());
                }));
            }
            for (name, mut runs) in [("raster", rasters), ("lookup", lookups)] {
                runs.sort_unstable();
                eprintln!(
                    "{level:?} scale {scale} {name}: median {} ns, range {} to {} ns, {RUNS} runs",
                    runs[RUNS / 2],
                    runs[0],
                    runs[RUNS - 1]
                );
            }
        }
    }
}
