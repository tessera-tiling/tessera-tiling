// SPDX-License-Identifier: GPL-3.0-or-later
//! The iced provider's entry in the registry: the opt-in experimental provider.
//!
//! The provider answers only when named (`TESSERA_UI=iced`): anywhere else its
//! probe says the session's desktop has its own toolkit, so the native
//! providers keep serving unchanged.

use tessera_ui::hud::HudPlacement;
use tessera_ui::{
    ApplicationHandle, Platform, UiProbe, UiProviderFactory, UiProviderId, UiSessionFacts,
    UiUnavailableReason, provider::priority,
};

use crate::hud::placement_for;
use crate::runtime::{IcedRenderer, IcedRuntime};

/// Neither the GPU nor the software renderer could start.
pub const RENDERERS_FAILED: tessera_i18n::Message =
    tessera_i18n::ids::ERROR_UI_PROVIDER_ICED_RENDERERS_FAILED;

/// The typed refusal: iced was named, but neither renderer started. No
/// arguments — the two start errors are logged, not carried, matching the
/// WinUI runtime refusal that ships `args: Vec::new()`.
const fn reason() -> UiUnavailableReason {
    UiUnavailableReason::Provider {
        provider: UiProviderId::ICED,
        reason_id: RENDERERS_FAILED,
        args: Vec::new(),
    }
}

/// iced, realizing the whole neutral tree through the [`crate::MirrorStore`].
///
/// Pattern: Strategy (one provider of the registry) through
/// [`UiProviderFactory`].
#[derive(Clone, Copy, Debug, Default)]
pub struct IcedProvider;

impl IcedProvider {
    /// The provider the composition root registers on macOS and Windows, and
    /// the Linux plugin carries.
    pub const SYSTEM: Self = Self;

    /// wgpu (GPU) first, the software renderer second, a typed refusal when
    /// neither starts. The starts come in as results, so the choice is tested
    /// on any host, with no GPU; the two start errors are logged on the way.
    fn renderer_or_refusal<T>(
        wgpu: Result<T, String>,
        software: Result<T, String>,
    ) -> Result<T, UiUnavailableReason> {
        wgpu.or_else(|wgpu_error| {
            eprintln!("iced: wgpu renderer failed to start: {wgpu_error}");
            software.map_err(|software_error| {
                eprintln!("iced: software renderer failed to start: {software_error}");
                reason()
            })
        })
    }

    /// The wgpu (GPU) renderer start: boots the daemon with the session's
    /// placement. The real iced window init fills this in (deferred); until
    /// then the boot always succeeds, so the fallback below stays a seam.
    fn start_wgpu(placement: HudPlacement) -> Result<ApplicationHandle, String> {
        Ok(ApplicationHandle::from_runtime(IcedRuntime::new(
            IcedRenderer::Wgpu,
            placement,
        )))
    }

    /// The software (tiny-skia) renderer start: same daemon boot as wgpu.
    fn start_software(placement: HudPlacement) -> Result<ApplicationHandle, String> {
        Ok(ApplicationHandle::from_runtime(IcedRuntime::new(
            IcedRenderer::Software,
            placement,
        )))
    }
}

impl UiProviderFactory for IcedProvider {
    fn id(&self) -> UiProviderId {
        UiProviderId::ICED
    }

    fn platforms(&self) -> &'static [Platform] {
        &[Platform::Linux, Platform::MacOs, Platform::Windows]
    }

    fn priority(&self) -> u8 {
        priority::ICED
    }

    /// Available only when asked for by name; anywhere else the session's
    /// desktop has its own toolkit. Starts no renderer.
    fn probe(&self, facts: &UiSessionFacts<'_>) -> UiProbe {
        let named = facts
            .forced
            .is_some_and(|name| name.eq_ignore_ascii_case(UiProviderId::ICED.as_str()));
        if named {
            UiProbe::Available
        } else {
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NotTheDesktopToolkit {
                    desktop: facts.desktop.unwrap_or_default().to_owned(),
                },
            }
        }
    }

    /// Opens the iced application. A Linux session without a display is refused
    /// like the native providers refuse it; a display session boots the daemon
    /// on wgpu, falling back to the software renderer, and is refused with a
    /// typed reason when neither starts.
    fn open(&self, facts: &UiSessionFacts<'_>) -> Result<ApplicationHandle, UiUnavailableReason> {
        if facts.os == Platform::Linux && facts.display.is_none_or(str::is_empty) {
            return Err(UiUnavailableReason::NoDisplay);
        }
        let placement = placement_for(facts);
        Self::renderer_or_refusal(Self::start_wgpu(placement), Self::start_software(placement))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn facts(
        desktop: Option<&'static str>,
        display: Option<&'static str>,
    ) -> UiSessionFacts<'static> {
        UiSessionFacts::new(Platform::Linux)
            .with_desktop(desktop)
            .with_display(display)
    }

    /// The probe answers only when named: silence on every desktop, available
    /// for `forced = "iced"`.
    #[test]
    fn probe_answers_only_when_named() {
        for desktop in [None, Some("GNOME"), Some("KDE")] {
            let UiProbe::Unavailable { reason } = IcedProvider.probe(&facts(desktop, Some(":0")))
            else {
                panic!("the iced probe is silent unless named");
            };
            assert_eq!(
                reason,
                UiUnavailableReason::NotTheDesktopToolkit {
                    desktop: desktop.unwrap_or_default().to_owned(),
                }
            );
        }
        assert_eq!(
            IcedProvider.probe(&facts(Some("GNOME"), Some(":0")).with_forced(Some("gtk"))),
            UiProbe::Unavailable {
                reason: UiUnavailableReason::NotTheDesktopToolkit {
                    desktop: "GNOME".to_owned(),
                },
            }
        );
        assert_eq!(
            IcedProvider.probe(&facts(Some("GNOME"), Some(":0")).with_forced(Some("iced"))),
            UiProbe::Available
        );
    }

    /// wgpu when it starts, the software renderer when wgpu does not.
    #[test]
    fn wgpu_falls_back_to_the_software_renderer() {
        assert_eq!(
            IcedProvider::renderer_or_refusal::<&str>(Ok("wgpu"), Ok("tiny-skia")),
            Ok("wgpu")
        );
        assert_eq!(
            IcedProvider::renderer_or_refusal::<&str>(Err("no GPU".to_owned()), Ok("tiny-skia")),
            Ok("tiny-skia")
        );
    }

    /// Neither renderer: a typed refusal (not a panic, not `NotCompiled`).
    #[test]
    fn typed_refusal_when_neither_renderer_starts() {
        let Err(UiUnavailableReason::Provider {
            provider,
            reason_id,
            ..
        }) = IcedProvider::renderer_or_refusal::<&str>(
            Err("no GPU".to_owned()),
            Err("init failed".to_owned()),
        )
        else {
            panic!("neither renderer starting must be a typed refusal");
        };
        assert_eq!(provider, UiProviderId::ICED);
        assert_eq!(reason_id, RENDERERS_FAILED);
    }

    /// A display session boots the daemon; without one it is refused like the natives.
    #[test]
    fn open_boots_the_daemon_when_a_display_is_present() {
        assert!(IcedProvider.open(&facts(Some("GNOME"), Some(":0"))).is_ok());
        assert!(matches!(
            IcedProvider.open(&facts(Some("GNOME"), None)),
            Err(UiUnavailableReason::NoDisplay)
        ));
    }
}
