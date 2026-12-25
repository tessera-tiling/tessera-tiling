//! A window whose clear pixels show what is behind it.

use super::*;
use core::ffi::c_void;

windows_core::imp::define_interface!(
    ICompositionSupportsSystemBackdrop,
    ICompositionSupportsSystemBackdrop_Vtbl,
    0x397dafe4_b6c2_5bb9_951d_f5707de8b7bc
);
#[repr(C)]
pub struct ICompositionSupportsSystemBackdrop_Vtbl {
    base__: windows_core::IInspectable_Vtbl,
    system_backdrop: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    set_system_backdrop: unsafe extern "system" fn(*mut c_void, *mut c_void) -> HRESULT,
}

// `Windows.UI.Composition.ICompositor`, up to the one method used here.
windows_core::imp::define_interface!(
    ICompositor,
    ICompositor_Vtbl,
    0xb403ca50_7f8c_4e83_985f_cc45060036d8
);
#[repr(C)]
pub struct ICompositor_Vtbl {
    base__: windows_core::IInspectable_Vtbl,
    create_color_key_frame_animation:
        unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    create_color_brush: unsafe extern "system" fn(*mut c_void, *mut *mut c_void) -> HRESULT,
    create_color_brush_with_color:
        unsafe extern "system" fn(*mut c_void, native::Color, *mut *mut c_void) -> HRESULT,
}

// `Windows.UI.Composition.ICompositionBrush`, which has no method.
windows_core::imp::define_interface!(
    ICompositionBrush,
    ICompositionBrush_Vtbl,
    0xab0d7608_30c0_40e9_b568_b60a6bd1fb46
);
#[repr(C)]
pub struct ICompositionBrush_Vtbl {
    base__: windows_core::IInspectable_Vtbl,
}

#[repr(C)]
struct DispatcherQueueOptions {
    size: u32,
    thread_type: i32,
    apartment_type: i32,
}

#[repr(C)]
struct BlurBehind {
    flags: u32,
    enable: windows_core::BOOL,
    region: *mut c_void,
    transition_on_maximized: windows_core::BOOL,
}

windows_core::link!("api-ms-win-core-winrt-l1-1-0.dll" "system" fn RoActivateInstance(class : *mut c_void, instance : *mut *mut c_void) -> HRESULT);
windows_core::link!("coremessaging.dll" "system" fn CreateDispatcherQueueController(options : DispatcherQueueOptions, controller : *mut *mut c_void) -> HRESULT);
windows_core::link!("dwmapi.dll" "system" fn DwmEnableBlurBehindWindow(hwnd : native::HWND, blur : *const BlurBehind) -> HRESULT);
windows_core::link!("gdi32.dll" "system" fn CreateRectRgn(left : i32, top : i32, right : i32, bottom : i32) -> *mut c_void);
windows_core::link!("gdi32.dll" "system" fn DeleteObject(object : *mut c_void) -> windows_core::BOOL);

thread_local! {
    /// The system compositor of this thread. It needs a system dispatcher queue on the thread.
    static COMPOSITOR: windows_core::Result<ICompositor> = compositor();
}

fn compositor() -> windows_core::Result<ICompositor> {
    let class = HSTRING::from("Windows.UI.Composition.Compositor");
    unsafe {
        let mut queue = core::ptr::null_mut();
        // DQTYPE_THREAD_CURRENT and DQTAT_COM_NONE. It fails on a thread that has a queue, which is
        // all that is asked for; one made here lasts as long as the thread.
        _ = CreateDispatcherQueueController(
            DispatcherQueueOptions {
                size: size_of::<DispatcherQueueOptions>() as u32,
                thread_type: 2,
                apartment_type: 0,
            },
            &mut queue,
        );
        let mut instance = core::ptr::null_mut();
        RoActivateInstance(core::mem::transmute_copy(&class), &mut instance).ok()?;
        IInspectable::from_raw(instance).cast()
    }
}

/// Takes the frame off `window` and lets the desktop show through every pixel that its content
/// leaves clear.
pub(super) fn show_through(
    window: &native::Window,
    hwnd: native::HWND,
) -> windows_core::Result<()> {
    let target = window.cast::<ICompositionSupportsSystemBackdrop>()?;
    let clear = native::Color {
        a: 0,
        r: 0,
        g: 0,
        b: 0,
    };
    let brush: ICompositionBrush = COMPOSITOR.with(|compositor| unsafe {
        let compositor = compositor.as_ref().map_err(Clone::clone)?;
        let mut brush = core::ptr::null_mut();
        (Interface::vtable(compositor).create_color_brush_with_color)(
            Interface::as_raw(compositor),
            clear,
            &mut brush,
        )
        .ok()?;
        IInspectable::from_raw(brush).cast()
    })?;
    unsafe {
        const GWL_STYLE: i32 = -16;
        const WS_POPUP: isize = 0x8000_0000_u32 as i32 as isize;
        // SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED
        const FLAGS: u32 = 0x0001 | 0x0002 | 0x0004 | 0x0010 | 0x0020;
        native::SetWindowLongPtrW(hwnd, GWL_STYLE, WS_POPUP);
        _ = native::SetWindowPos(hwnd, core::ptr::null_mut(), 0, 0, 0, 0, FLAGS);
        (Interface::vtable(&target).set_system_backdrop)(
            Interface::as_raw(&target),
            Interface::as_raw(&brush),
        )
        .ok()?;
        // DWM reads the alpha of a window only with "blur behind" on. The empty region blurs nothing.
        let region = CreateRectRgn(-2, -2, -1, -1);
        let result = DwmEnableBlurBehindWindow(
            hwnd,
            &BlurBehind {
                flags: 1 | 2, // DWM_BB_ENABLE | DWM_BB_BLURREGION
                enable: true.into(),
                region,
                transition_on_maximized: false.into(),
            },
        );
        _ = DeleteObject(region);
        result.ok()
    }
}
