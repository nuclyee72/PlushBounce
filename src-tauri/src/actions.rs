//! 트레이·단축키·command가 함께 쓰는 동작들.

use crate::config::{BandId, React, Config, Doll, Manual, Mode, Source};
use crate::images;
use crate::state::{lock, Shared};
use crate::window::{stage, tray};
use std::path::Path;
use std::sync::atomic::Ordering;
use tauri::{AppHandle, Manager};

pub fn open_control(app: &AppHandle, state: &Shared) {
    state.control_visible.store(true, Ordering::Relaxed);
    if let Some(w) = app.get_webview_window("control") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

/// 편집 모드는 펫 모드에서만 켤 수 있다. 끌 때 설정을 저장한다.
pub fn set_edit_mode(app: &AppHandle, state: &Shared, on: bool) {
    let on = on && lock(&state.config).display.mode == Mode::Pet;
    if lock(&state.runtime).edit_mode != on {
        state.update_runtime(app, |r| r.edit_mode = on);
    }
    stage::apply_edit(app, state);
    tray::sync(app, state);
    if !on {
        state.save_now();
    }
}

pub fn toggle_edit_mode(app: &AppHandle, state: &Shared) {
    let on = !lock(&state.runtime).edit_mode;
    set_edit_mode(app, state, on);
}

/// 새 설정을 적용·저장·브로드캐스트한다. 모드나 모니터가 바뀌면 stage 창을 다시 만든다.
/// 창을 만들 수 있으므로 메인 스레드에서 직접 부르지 않는다.
/// 바뀐 것은 되돌리기 기록에 남긴다.
pub fn apply_config(app: &AppHandle, state: &Shared, new: Config, origin: &str) -> Config {
    apply(app, state, new, origin, true)
}

fn apply(app: &AppHandle, state: &Shared, mut new: Config, origin: &str, record: bool) -> Config {
    let (rebuild, audio_changed) = {
        let mut cur = lock(&state.config);
        new.normalize();
        if record && *cur != new {
            lock(&state.history).record(&cur);
        }
        let rebuild = cur.display.mode != new.display.mode || cur.display.monitor != new.display.monitor;
        let audio_changed = cur.audio != new.audio;
        *cur = new;
        (rebuild, audio_changed)
    };
    sync_history_flags(app, state);
    if audio_changed {
        state.audio_version.fetch_add(1, Ordering::AcqRel);
    }
    state.broadcast_config(app, origin);
    if rebuild {
        stage::rebuild(app, state);
        tray::sync(app, state);
    }
    state.config()
}

/// 되돌리기(`forward` = false) / 다시 하기(true). 할 것이 없으면 지금 설정을 그대로 돌려준다.
pub fn step_history(app: &AppHandle, state: &Shared, forward: bool) -> Config {
    let cur = state.config();
    let target = {
        let mut h = lock(&state.history);
        if forward {
            h.redo(&cur)
        } else {
            h.undo(&cur)
        }
    };
    match target {
        Some(cfg) => apply(app, state, cfg, "rust", false),
        None => cur,
    }
}

/// 되돌리기/다시 하기 버튼을 켜고 끄도록 창들에 알린다 (바뀌었을 때만).
fn sync_history_flags(app: &AppHandle, state: &Shared) {
    let (u, r) = {
        let h = lock(&state.history);
        (h.can_undo(), h.can_redo())
    };
    let changed = {
        let rt = lock(&state.runtime);
        rt.can_undo != u || rt.can_redo != r
    };
    if changed {
        state.update_runtime(app, |rt| {
            rt.can_undo = u;
            rt.can_redo = r;
        });
    }
}

/// 이미지들을 인형으로 추가한다. (새 설정, 열지 못한 파일 수)를 돌려준다.
pub fn add_dolls(app: &AppHandle, state: &Shared, paths: &[String]) -> (Config, usize) {
    let mut cfg = state.config();
    let mut order = cfg.dolls.iter().map(|d| d.order + 1).max().unwrap_or(0);
    let mut failed = 0;
    for p in paths {
        let id = images::new_id();
        match images::import(Path::new(p), &state.images_dir, &id) {
            Ok((image, aspect)) => {
                cfg.dolls.push(Doll {
                    id,
                    image,
                    aspect,
                    order,
                    flip: false,
                    visible: true,
                    band: BandId::Full,
                    react: React::Beat,
                    x: 0.5,
                    y: 0.8,
                    scale: 0.2,
                    size: 1.0,
                    line: String::new(),
                    at: None,
                    group: None,
                    action: None,
                    manual: Manual::default(),
                });
                order += 1;
            }
            Err(_) => failed += 1,
        }
    }
    (apply_config(app, state, cfg, "rust"), failed)
}

/// 실행 인자 처리: 이미지 경로는 인형으로 추가, `--mode=pet|wallpaper`, `--edit=on|off`,
/// `--source=system|<실행 파일 이름>[,<실행 파일 이름>…]`.
/// 이미 실행 중일 때 다시 실행하면 그 인자가 여기로 온다. 창을 만들 수 있어 별도 스레드에서 돈다.
pub fn handle_args(app: &AppHandle, state: &Shared, args: Vec<String>) {
    let (app, state) = (app.clone(), state.clone());
    std::thread::spawn(move || {
        let is_image = |a: &String| images::is_supported(a) && Path::new(a).is_file();
        let images: Vec<String> = args.iter().skip(1).filter(|a| is_image(a)).cloned().collect();
        if !images.is_empty() {
            add_dolls(&app, &state, &images);
        }
        for a in &args {
            match a.as_str() {
                "--mode=pet" | "--mode=wallpaper" => {
                    let mut cfg = state.config();
                    cfg.display.mode = if a.ends_with("pet") { Mode::Pet } else { Mode::Wallpaper };
                    apply_config(&app, &state, cfg, "rust");
                }
                "--source=system" => {
                    let mut cfg = state.config();
                    cfg.audio.source = Source::System;
                    apply_config(&app, &state, cfg, "rust");
                }
                s if s.starts_with("--source=") => {
                    // 쉼표로 여러 앱을 줄 수 있다: --source=chrome.exe,spotify.exe
                    let names = s["--source=".len()..].split(',').map(|n| n.trim().to_string()).collect();
                    let mut cfg = state.config();
                    cfg.audio.source = Source::Apps { names };
                    apply_config(&app, &state, cfg, "rust");
                }
                "--edit=on" => set_edit_mode(&app, &state, true),
                "--edit=off" => set_edit_mode(&app, &state, false),
                _ => {}
            }
        }
    });
}

pub fn toggle_mode(app: &AppHandle, state: &Shared) {
    let (app, state) = (app.clone(), state.clone());
    std::thread::spawn(move || {
        let mut cfg = state.config();
        cfg.display.mode = if cfg.display.mode == Mode::Pet { Mode::Wallpaper } else { Mode::Pet };
        apply_config(&app, &state, cfg, "rust");
    });
}

/// 앱이 끝나기 직전의 정리. 보통 끝날 때(RunEvent::Exit)와 업데이트 설치 직전에 부른다.
pub fn shutdown(app: &AppHandle, state: &Shared) {
    crate::window::control::save_if_dirty();
    // 바탕화면 모드였다면 창을 먼저 떼고 바탕화면을 다시 그리게 한다 (검게 남지 않도록).
    if let Some(stage) = stage::current(app, state) {
        let _ = stage.destroy();
    }
    crate::window::wallpaper::detached(&state.config_file);
    if lock(&state.runtime).edit_mode || state.dirty.load(Ordering::Acquire) {
        state.save_now();
    }
    // 지운 인형·배경의 이미지 중 끝까지 쓰이지 않은 것을 지운다 (되돌리기를 위해 남겨 두었던 것).
    state.empty_trash();
}

pub fn quit(app: &AppHandle, state: &Shared) {
    state.save_now();
    app.exit(0);
}
