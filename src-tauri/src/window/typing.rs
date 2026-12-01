//! 타이핑하는 동안 지금 쓰는 창(맨 앞 창)의 상자를 stage 창에 알려 준다. 그 창과 겹치는 인형이 흐려져서
//! 쓰는 글자가 보인다.
//!
//! 0.1초마다 마지막 입력 시각을 보고, 입력 시각은 바뀌었는데 마우스는 그대로면 키보드 입력으로 본다
//! (키보드 훅은 쓰지 않는다). 마지막 입력에서 `HOLD`가 지나면 "없음"을 보내 인형을 되돌린다.
//! 펫 모드에서만 한다 (바탕화면 모드의 인형은 창 뒤에 있다).

use super::stage::STAGE_RECT;
use crate::config::Mode;
use crate::state::{lock, Shared};
use serde::Serialize;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// 타이핑을 멈추고 이만큼 지나면 인형이 돌아온다.
const HOLD: Duration = Duration::from_secs(4);
const POLL: Duration = Duration::from_millis(100);

/// 타이핑 중인 창의 상자 (stage 창 기준 비율).
#[derive(Serialize, Clone, Copy, PartialEq, Debug)]
struct TypingRect {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

/// 화면 좌표(물리 픽셀)의 상자: 왼쪽, 위, 너비, 높이.
type ScreenRect = (i32, i32, i32, i32);

pub fn start(app: AppHandle, state: Shared) {
    let _ = std::thread::Builder::new().name("typing-watch".into()).spawn(move || {
        let mut input = Input::default();
        // 마지막으로 보낸 (창 label, 값).
        let mut sent: Option<(String, Option<TypingRect>)> = None;
        let mut typed_at: Option<Instant> = None;
        loop {
            let on = {
                let c = lock(&state.config);
                c.display.typing_fade && c.display.mode == Mode::Pet
            } && !lock(&state.runtime).edit_mode;
            let label = lock(&state.stage_label).clone();
            if !on || label.is_empty() {
                if let Some((l, Some(_))) = &sent {
                    let _ = app.emit_to(l.as_str(), "typing", None::<TypingRect>);
                }
                sent = None;
                typed_at = None;
                input = Input::default();
                std::thread::sleep(Duration::from_millis(250));
                continue;
            }
            if input.typed() {
                typed_at = Some(Instant::now());
            }
            // 타이핑 중에는 창을 매번 다시 본다 (창을 바꾸거나 옮겨도 따라가게, 호출 두어 번이라 가볍다).
            let rect = typed_at.filter(|t| t.elapsed() < HOLD).and_then(|_| foreground_rect()).map(|(l, t, w, h)| {
                let (x, y, sw, sh) = *lock(&STAGE_RECT);
                let (sw, sh) = (sw.max(1) as f32, sh.max(1) as f32);
                TypingRect { x: (l - x) as f32 / sw, y: (t - y) as f32 / sh, w: w as f32 / sw, h: h as f32 / sh }
            });
            let changed = match &sent {
                Some((l, prev)) => *l != label || *prev != rect,
                None => true,
            };
            if changed {
                let _ = app.emit_to(label.as_str(), "typing", rect);
                sent = Some((label, rect));
            }
            std::thread::sleep(POLL);
        }
    });
}

/// 키보드 입력 감지: 마지막 입력 시각과 마우스 위치를 기억한다.
#[derive(Default)]
struct Input {
    last_input: Option<u32>,
    last_cursor: Option<(i32, i32)>,
}

#[cfg(windows)]
impl Input {
    /// 지난번 뒤로 키보드 입력이 있었나: 입력 시각은 바뀌었는데 마우스는 그대로.
    /// (마우스를 움직이지 않은 클릭·휠도 들어가지만, 글을 쓰려고 누르는 클릭이라 괜찮다.)
    fn typed(&mut self) -> bool {
        use windows::Win32::Foundation::POINT;
        use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
        use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
        let mut lii = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
        if !unsafe { GetLastInputInfo(&mut lii) }.as_bool() {
            return false;
        }
        let mut p = POINT::default();
        let cursor = unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y));
        let prev = self.last_input.replace(lii.dwTime);
        let moved = std::mem::replace(&mut self.last_cursor, cursor) != cursor;
        prev.is_some_and(|t| t != lii.dwTime) && !moved
    }
}

#[cfg(not(windows))]
impl Input {
    // 맥: 아직 없다.
    fn typed(&mut self) -> bool {
        let _ = (&self.last_input, &self.last_cursor);
        false
    }
}

/// 맨 앞 창의 보이는 상자 (화면 물리 픽셀). 이 앱 자신·바탕화면·작업 표시줄이면 없음.
#[cfg(windows)]
fn foreground_rect() -> Option<ScreenRect> {
    use windows::Win32::Foundation::RECT;
    use windows::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_EXTENDED_FRAME_BOUNDS};
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetForegroundWindow, GetWindowRect, GetWindowThreadProcessId};
    unsafe {
        let fg = GetForegroundWindow();
        if fg.is_invalid() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(fg, Some(&mut pid));
        if pid == std::process::id() {
            return None;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(fg, &mut buf).max(0) as usize;
        let class = String::from_utf16_lossy(&buf[..n]);
        if matches!(class.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd") {
            return None;
        }
        // GetWindowRect는 보이지 않는 크기 조절 테두리까지 넣으므로, 보이는 상자(DWM)를 먼저 쓴다.
        let mut r = RECT::default();
        if DwmGetWindowAttribute(fg, DWMWA_EXTENDED_FRAME_BOUNDS, &mut r as *mut RECT as *mut _, std::mem::size_of::<RECT>() as u32).is_err() {
            GetWindowRect(fg, &mut r).ok()?;
        }
        let (w, h) = (r.right - r.left, r.bottom - r.top);
        (w > 0 && h > 0).then_some((r.left, r.top, w, h))
    }
}

#[cfg(not(windows))]
fn foreground_rect() -> Option<ScreenRect> {
    None
}
