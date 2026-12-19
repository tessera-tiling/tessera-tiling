// SPDX-License-Identifier: GPL-3.0-or-later
//! OS-neutral helpers for the Win32 shell: fixed UTF-16 buffers, colours and DPI
//! math. They hold no Win32 types so they are unit-tested on every host.

/// Win32 `USER_DEFAULT_SCREEN_DPI`.
pub const BASE_DPI: u32 = 96;

/// `s` as a NUL-terminated UTF-16 string.
pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// Scales a logical (96-dpi) length to device pixels, rounding to nearest.
pub fn scale_dpi(value: u32, dpi: u32) -> i32 {
    let dpi = if dpi == 0 { BASE_DPI } else { dpi };
    i32::try_from(
        (u64::from(value) * u64::from(dpi) + u64::from(BASE_DPI) / 2) / u64::from(BASE_DPI),
    )
    .unwrap_or(i32::MAX)
}

/// `device` pixels at `dpi` as 96-dpi lengths, rounding to nearest (as `scale_dpi` does).
pub fn to_logical(device: u32, dpi: u32) -> u32 {
    let dpi = if dpi == 0 { BASE_DPI } else { dpi };
    u32::try_from((u64::from(device) * u64::from(BASE_DPI) + u64::from(dpi) / 2) / u64::from(dpi))
        .unwrap_or(u32::MAX)
}

/// Milliseconds for `SetTimer`: at least 1 (0 would fire at the minimum
/// resolution anyway) and at most `USER_TIMER_MAXIMUM` (`i32::MAX`).
pub fn timer_millis(duration: std::time::Duration) -> u32 {
    u32::try_from(duration.as_millis().clamp(1, i32::MAX as u128)).unwrap_or(i32::MAX as u32)
}

/// The per-session named mutex that makes the controller a single instance.
pub fn instance_mutex_name(name: &str) -> String {
    format!("Local\\{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wide_is_nul_terminated() {
        assert_eq!(wide("ab"), [97, 98, 0]);
    }

    #[test]
    fn dpi_scaling_rounds_and_tolerates_zero() {
        assert_eq!(scale_dpi(100, 96), 100);
        assert_eq!(scale_dpi(100, 144), 150);
        assert_eq!(scale_dpi(1, 120), 1);
        assert_eq!(scale_dpi(100, 0), 100);
    }

    #[test]
    fn timer_millis_is_clamped() {
        assert_eq!(timer_millis(std::time::Duration::ZERO), 1);
        assert_eq!(
            timer_millis(std::time::Duration::from_secs(u64::MAX / 2)),
            i32::MAX as u32
        );
    }

    #[test]
    fn the_instance_mutex_lives_in_the_local_namespace_of_the_logon_session() {
        assert_eq!(
            instance_mutex_name("app.tesseratiling.Tessera"),
            "Local\\app.tesseratiling.Tessera"
        );
    }
}
