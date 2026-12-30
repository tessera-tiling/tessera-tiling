// SPDX-License-Identifier: GPL-3.0-or-later
//! Tour of every preferences page on the live display: the daemon opens the window, then shows each
//! section for 14 s and prints `TOUR <slug>` once the page has settled. With `TESSERA_TOUR_DIR` set,
//! each page is captured by window at its opening width (`<slug>.png`) and narrowed to 430 px
//! (`<slug>-430.png`). `TESSERA_TOUR_PAGES=<id>,<id>` shows these, in this order.
//! Same fixture as `preferences_live`. No harness: winit wants the main thread.

use std::process::ExitCode;
use std::rc::Rc;
use std::time::Duration;

use tessera_core::layout::{LayoutId, WindowId};
use tessera_core::model::ApplicationIdentity;
use tessera_i18n::Localizer;
use tessera_ui::hud::{HudPlacement, NativeWindow};
use tessera_ui::preferences::navigation::{SectionId, preferences_page_action};
use tessera_ui::preferences::{OpenWindowRow, OpenWindows, WindowPlacement, WorkspaceLayoutRow};
use tessera_ui::{ActionBus, AppLifecycle, PreferencesHost, PreferencesModel, Timers};
use tessera_ui_iced::IcedRuntime;
use tessera_ui_iced::runtime::IcedRenderer;

/// How long the window stays up after it was asked for.
const HOLD: Duration = Duration::from_secs(14 * 10 + 4);

static REPORT: std::sync::Mutex<
    Option<(tessera_ui_test_support::report::Report, std::time::Instant)>,
> = std::sync::Mutex::new(None);

fn finish_report(outcome: tessera_ui_test_support::report::Outcome<'_>) {
    if let Some((mut report, started)) = REPORT.lock().expect("test report lock").take() {
        report
            .case("preferences_tour", outcome, started.elapsed())
            .expect("write test report");
    }
}
fn main() -> ExitCode {
    tessera_ui_test_support::first_frame::print();
    *REPORT.lock().expect("test report lock") = tessera_ui_test_support::report::Report::from_env(
        "tessera-ui-iced::preferences_tour",
        &["preferences_tour"],
    )
    .expect("open test report")
    .map(|report| (report, std::time::Instant::now()));
    #[cfg(target_os = "macos")]
    if std::env::var("TESSERA_DISPOSABLE_DESKTOP").as_deref() != Ok("1") {
        finish_report(tessera_ui_test_support::report::Outcome::Unrun(
            "needs TESSERA_DISPOSABLE_DESKTOP=1",
        ));
    }
    #[cfg(target_os = "macos")]
    tessera_ui_test_support::test_support::test_env::needs_disposable_desktop("preferences_tour");
    // A session whose event loop never wakes would hang this check: the process kills itself.
    std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_secs(HOLD.as_secs() + 60));
        finish_report(tessera_ui_test_support::report::Outcome::Failed(
            "the daemon did not finish in time",
        ));
        println!("FAIL preferences_tour: the daemon did not finish in time");
        std::process::exit(1);
    });
    let localizer = Localizer::with_locale("en");
    let mut model = PreferencesModel::new(&localizer);
    // Pro is sold here, so the sidebar draws the Pro group with its pages.
    model.features = [tessera_ui::extension::Feature::CUSTOM_LAYOUTS]
        .into_iter()
        .collect();
    // Three areas and four windows, so the Areas page has a board and a list to draw.
    model.per_workspace_layouts = true;
    model.workspace_layout_rows = [
        (0, "Main", LayoutId::Floating),
        (1, "Code", LayoutId::Floating),
        (2, "Chat", LayoutId::Floating),
    ]
    .into_iter()
    .map(|(workspace, name, layout)| WorkspaceLayoutRow {
        workspace,
        name: name.into(),
        layout,
    })
    .collect();
    model.active_workspace = 0;
    let windows = OpenWindows::Listed(
        [
            (1, "firefox", "Docs", 0),
            (2, "alacritty", "shell", 0),
            (3, "code", "main.rs", 1),
            (4, "slack", "team", 2),
        ]
        .into_iter()
        .map(|(id, app, title, area)| OpenWindowRow {
            app: app.into(),
            app_name: None,
            instance: String::new(),
            title: Some(title.into()),
            size: None,
            placement: Some(WindowPlacement::new(WindowId::new(id), area)),
            workspace: Some(area),
            identity: ApplicationIdentity::new(),
        })
        .collect(),
    );
    let runtime = IcedRuntime::new(
        IcedRenderer::Wgpu,
        HudPlacement::WindowManager(NativeWindow {
            id: 0,
            width: 0,
            height: 0,
        }),
    );
    // Registered only for the isolated card: the default tour walks every registered section.
    if std::env::var_os("TESSERA_PREVIEW_ISOLATED_CARD").is_some() {
        let extension = tessera_ui_test_support::test_support::extension::PreviewExtension::fake();
        (extension.reference)(&mut model);
        runtime.set_sections(extension.sections);
    }
    let snapshot_model = model.clone();
    runtime.configure_preferences(
        model,
        Rc::new(move || snapshot_model.clone()),
        Rc::new(move || windows.clone()),
        None,
        Rc::new(|_| Ok(())),
    );
    let runtime = Rc::new(runtime);
    let sections: Vec<SectionId> = match std::env::var("TESSERA_TOUR_PAGES") {
        Ok(pages) => pages
            .split(',')
            .map(|id| SectionId::from_id(id).expect("TESSERA_TOUR_PAGES names a page"))
            .collect(),
        Err(_) => SectionId::all().to_vec(),
    };
    let end = Duration::from_secs(4 + 14 * sections.len() as u64);
    for (at, section) in sections.into_iter().enumerate() {
        let start = Duration::from_secs(2 + 14 * at as u64);
        let action = preferences_page_action(section);
        {
            let runtime = Rc::clone(&runtime);
            runtime
                .clone()
                .once_after(start, Box::new(move || runtime.activate_action(&action)));
        }
        runtime.once_after(
            start + Duration::from_secs(8),
            Box::new(move || {
                println!("TOUR {}", section.id());
                capture(section.id());
            }),
        );
    }
    runtime.once_after(
        end,
        Box::new(|| {
            finish_report(tessera_ui_test_support::report::Outcome::Unrun(
                "capture tool, no assertion",
            ));
            println!("PASS preferences_tour: every section was shown");
            std::process::exit(0);
        }),
    );
    println!("SHOWN preferences_tour");
    let code = runtime.run(&[]);
    finish_report(tessera_ui_test_support::report::Outcome::Failed(
        "the daemon exited before the capture finished",
    ));
    println!("FAIL preferences_tour: the daemon exited ({code})");
    ExitCode::FAILURE
}

/// Writes this process's window, alone, to `$TESSERA_TOUR_DIR/<slug>.png`, then narrows it to 430 px
/// for `<slug>-430.png` and gives it its width back. X11 (and XWayland): xdotool finds the window by
/// pid, ImageMagick `import` grabs it by id. Windows: the process's main window, raised above the
/// rest, copied from the screen within its DWM bounds. No directory, no capture.
fn capture(slug: &str) {
    let Ok(dir) = std::env::var("TESSERA_TOUR_DIR") else {
        return;
    };
    let pid = std::process::id().to_string();
    let (shell, flag, script) = if cfg!(windows) {
        ("powershell", "-Command", WINDOWS_CAPTURE)
    } else {
        ("sh", "-c", X11_CAPTURE)
    };
    let script = script
        .replace("@DIR@", &dir)
        .replace("@SLUG@", slug)
        .replace("@PID@", &pid);
    // Off the runtime thread: the window must handle its resize while the script waits.
    std::thread::spawn(move || {
        let _ = std::process::Command::new(shell)
            .args([flag, &script])
            .status();
    });
}

const X11_CAPTURE: &str = r#"mkdir -p '@DIR@'
id=$(xdotool search --onlyvisible --pid @PID@ | tail -n1)
xdotool windowactivate --sync "$id"; sleep 1
import -window "$id" '@DIR@/@SLUG@.png'
eval "$(xdotool getwindowgeometry --shell "$id")"
xdotool windowsize --sync "$id" 430 "$HEIGHT"; sleep 2
import -window "$id" '@DIR@/@SLUG@-430.png'
xdotool windowsize --sync "$id" "$WIDTH" "$HEIGHT"
echo CAPTURED @SLUG@"#;

const WINDOWS_CAPTURE: &str = r#"Add-Type -AssemblyName System.Drawing
Add-Type @'
using System; using System.Runtime.InteropServices;
public struct TourRect { public int L, T, R, B; }
public static class TourWin {
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out TourRect r);
  [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int cx, int cy, uint flags);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out TourRect r, int size);
}
'@
New-Item -ItemType Directory -Force -Path '@DIR@' | Out-Null
$h = (Get-Process -Id @PID@).MainWindowHandle
function Bounds { $r = New-Object TourRect; [void][TourWin]::DwmGetWindowAttribute($h, 9, [ref]$r, 16); $r }
function Grab($file) {
  $r = Bounds; $w = $r.R - $r.L; $t = $r.B - $r.T
  $b = New-Object System.Drawing.Bitmap $w, $t
  [System.Drawing.Graphics]::FromImage($b).CopyFromScreen($r.L, $r.T, 0, 0, $b.Size)
  $b.Save($file)
}
$outer = New-Object TourRect; [void][TourWin]::GetWindowRect($h, [ref]$outer)
$ow = $outer.R - $outer.L; $oh = $outer.B - $outer.T
$frame = $ow - ((Bounds).R - (Bounds).L)
[void][TourWin]::SetWindowPos($h, [IntPtr]-1, 0, 0, 0, 0, 3); [void][TourWin]::SetForegroundWindow($h)
Start-Sleep 1; Grab '@DIR@\@SLUG@.png'
[void][TourWin]::SetWindowPos($h, [IntPtr]-1, 0, 0, 430 + $frame, $oh, 2)
Start-Sleep 2; Grab '@DIR@\@SLUG@-430.png'
[void][TourWin]::SetWindowPos($h, [IntPtr]-2, 0, 0, $ow, $oh, 2)
Write-Output 'CAPTURED @SLUG@'"#;
