use std::{
    cell::{Cell, RefCell},
    sync::atomic::{AtomicBool, Ordering},
};

static SUSPENDED: AtomicBool = AtomicBool::new(false);

use windows::Win32::{
    Foundation::{HWND, RECT},
    UI::{
        Accessibility::{HWINEVENTHOOK, SetWinEventHook, UnhookWinEvent},
        WindowsAndMessaging::{
            EVENT_OBJECT_REORDER, EVENT_OBJECT_SHOW, EVENT_SYSTEM_FOREGROUND, GA_ROOT, GW_HWNDPREV,
            GWL_EXSTYLE, GetAncestor, GetDesktopWindow, GetWindow, GetWindowLongW, GetWindowRect,
            GetWindowThreadProcessId, HWND_NOTOPMOST, HWND_TOPMOST, IsIconic, IsWindowVisible,
            OBJID_WINDOW, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOOWNERZORDER, SWP_NOSIZE, SetWindowPos,
            WINEVENT_OUTOFCONTEXT, WINEVENT_SKIPOWNPROCESS, WS_EX_TOPMOST,
        },
    },
};

thread_local! {
    static ISLAND: Cell<HWND> = const { Cell::new(HWND(std::ptr::null_mut())) };
    static HOOKS: RefCell<Vec<HWINEVENTHOOK>> = const { RefCell::new(Vec::new()) };
}

pub fn raise(hwnd: HWND) -> windows::core::Result<()> {
    if SUSPENDED.load(Ordering::Acquire) {
        return Ok(());
    }
    // SAFETY: This is the island HWND. Preserve its geometry and the active window.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_TOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        )
    }
}

pub fn set_suspended(hwnd: HWND, suspend: bool) -> windows::core::Result<()> {
    SUSPENDED.store(suspend, Ordering::Release);
    if !suspend {
        return raise(hwnd);
    }
    // SAFETY: Preserve geometry and focus when yielding to Settings.
    unsafe {
        SetWindowPos(
            hwnd,
            Some(HWND_NOTOPMOST),
            0,
            0,
            0,
            0,
            SWP_NOACTIVATE | SWP_NOMOVE | SWP_NOSIZE | SWP_NOOWNERZORDER,
        )
    }
}

pub fn watch(hwnd: HWND) -> windows::core::Result<()> {
    // OUTOFCONTEXT delivers events on the registering thread, which runs the UI loop.
    ISLAND.set(hwnd);
    for event in [
        EVENT_SYSTEM_FOREGROUND,
        EVENT_OBJECT_SHOW,
        EVENT_OBJECT_REORDER,
    ] {
        // SAFETY: The callback is static and does not inject code into other processes.
        let hook = unsafe {
            SetWinEventHook(
                event,
                event,
                None,
                Some(on_window_event),
                0,
                0,
                WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS,
            )
        };
        if hook.0.is_null() {
            let error = windows::core::Error::from_thread();
            unwatch();
            return Err(error);
        }
        HOOKS.with_borrow_mut(|hooks| hooks.push(hook));
    }
    Ok(())
}

pub fn unwatch() {
    ISLAND.set(HWND(std::ptr::null_mut()));
    HOOKS.with_borrow_mut(|hooks| {
        for hook in hooks.drain(..) {
            // SAFETY: Release each hook on the thread that registered it.
            let _ = unsafe { UnhookWinEvent(hook) };
        }
    });
}

unsafe extern "system" fn on_window_event(
    _: HWINEVENTHOOK,
    event: u32,
    event_window: HWND,
    object: i32,
    child: i32,
    _: u32,
    _: u32,
) {
    if SUSPENDED.load(Ordering::Acquire) {
        return;
    }
    let island = ISLAND.get();
    if island.0.is_null() || event_window.0.is_null() || child != 0 {
        return;
    }
    // SAFETY: Win32 validates the handles. RECT buffers are local.
    let covered = unsafe {
        if !IsWindowVisible(island).as_bool() || IsIconic(island).as_bool() {
            return;
        }

        // REORDER can report a parent window instead of the one that moved above the island.
        // Ignore notifications from child controls.
        if event_window != GetDesktopWindow()
            && (object != OBJID_WINDOW.0 || GetAncestor(event_window, GA_ROOT) != event_window)
        {
            return;
        }

        GetWindowLongW(island, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 == 0
            || has_overlap_above(island, (event == EVENT_OBJECT_SHOW).then_some(event_window))
    };
    if covered {
        let _ = raise(island);
    }
}

fn has_overlap_above(island: HWND, only: Option<HWND>) -> bool {
    let mut rect = RECT::default();
    let mut current = island;
    let mut process = 0;
    // SAFETY: Only query window geometry, visibility and identity.
    unsafe {
        if GetWindowRect(island, &mut rect).is_err() {
            return false;
        }
        GetWindowThreadProcessId(island, Some(&mut process));
        for _ in 0..128 {
            let Ok(previous) = GetWindow(current, GW_HWNDPREV) else {
                break;
            };
            if previous.0.is_null() || previous == current {
                break;
            }
            current = previous;

            if only.is_some_and(|target| target != current)
                || !IsWindowVisible(current).as_bool()
                || IsIconic(current).as_bool()
            {
                continue;
            }
            let mut other_rect = RECT::default();
            let mut other_process = 0;
            GetWindowThreadProcessId(current, Some(&mut other_process));
            // Keep PixelPulse's native menu and popups above its own island.
            if other_process != process
                && GetWindowRect(current, &mut other_rect).is_ok()
                && intersects(rect, other_rect)
            {
                return true;
            }
        }
    }
    false
}

fn intersects(a: RECT, b: RECT) -> bool {
    a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom
}
