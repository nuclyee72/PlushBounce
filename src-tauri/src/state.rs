//! 앱 전역 상태. 설정의 단일 원본은 여기의 `config`다.

use crate::config::Config;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};

/// 되돌리기 기록에 남기는 최대 단계 수.
const HISTORY_MAX: usize = 100;
/// 이 시간 안에 이어진 변경(슬라이더 끌기, 화면에서 끌기)은 한 단계로 묶는다.
const HISTORY_MERGE: Duration = Duration::from_millis(800);

/// 설정 되돌리기/다시 하기 기록 (앱을 끄면 사라진다).
#[derive(Default)]
pub struct History {
    undo: Vec<Config>,
    redo: Vec<Config>,
    last: Option<Instant>,
}

impl History {
    /// `before`에서 다른 설정으로 바뀌었다. 바로 앞의 변경과 이어지면 같은 단계로 묶는다.
    pub fn record(&mut self, before: &Config) {
        let now = Instant::now();
        let merge = self.last.is_some_and(|t| now.duration_since(t) < HISTORY_MERGE) && !self.undo.is_empty();
        if !merge {
            self.undo.push(before.clone());
            if self.undo.len() > HISTORY_MAX {
                self.undo.remove(0);
            }
        }
        self.redo.clear();
        self.last = Some(now);
    }

    /// 되돌릴 설정을 꺼내고, 지금 설정을 다시 하기 쪽에 둔다.
    pub fn undo(&mut self, current: &Config) -> Option<Config> {
        let prev = self.undo.pop()?;
        self.redo.push(current.clone());
        self.last = None;
        Some(prev)
    }

    pub fn redo(&mut self, current: &Config) -> Option<Config> {
        let next = self.redo.pop()?;
        self.undo.push(current.clone());
        self.last = None;
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[derive(Serialize, Clone, Debug, Default)]
#[serde(rename_all = "camelCase")]
pub struct Runtime {
    pub edit_mode: bool,
    pub audio_error: Option<String>,
    pub display_error: Option<String>,
    pub can_undo: bool,
    pub can_redo: bool,
}

#[derive(Serialize, Clone)]
pub struct ConfigChanged {
    pub config: Config,
    pub origin: String,
}

pub struct AppState {
    pub config: Mutex<Config>,
    pub runtime: Mutex<Runtime>,
    /// 오디오 관련 설정이 바뀔 때마다 증가한다.
    pub audio_version: AtomicU64,
    /// 저장해야 할 변경이 있는가.
    pub dirty: AtomicBool,
    pub control_visible: AtomicBool,
    pub stage_seq: AtomicU32,
    pub stage_label: Mutex<String>,
    /// 선택한 모니터의 작업 영역 아래쪽 끝 / 화면 높이.
    pub work_bottom: Mutex<f32>,
    pub config_file: PathBuf,
    pub images_dir: PathBuf,
    pub history: Mutex<History>,
    /// 설정에서 빠진 이미지 파일들. 되돌리기로 다시 쓰일 수 있어서 바로 지우지 않고, 앱을 끌 때
    /// 그때의 설정이 쓰지 않는 것만 지운다.
    pub trash: Mutex<Vec<String>>,
}

pub type Shared = Arc<AppState>;

/// 다른 스레드가 panic해도 잠금은 계속 쓸 수 있게 한다.
pub fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn config(&self) -> Config {
        lock(&self.config).clone()
    }

    pub fn runtime(&self) -> Runtime {
        lock(&self.runtime).clone()
    }

    pub fn update_runtime(&self, app: &AppHandle, f: impl FnOnce(&mut Runtime)) {
        let snapshot = {
            let mut r = lock(&self.runtime);
            f(&mut r);
            r.clone()
        };
        let _ = app.emit("runtime-changed", snapshot);
    }

    pub fn broadcast_config(&self, app: &AppHandle, origin: &str) {
        self.dirty.store(true, Ordering::Release);
        let _ = app.emit("config-changed", ConfigChanged { config: self.config(), origin: origin.to_string() });
    }

    /// 설정에서 빠진 이미지 파일을 나중에 지우도록 적어 둔다.
    pub fn discard_image(&self, file: &str) {
        lock(&self.trash).push(file.to_string());
    }

    /// 적어 둔 이미지 중 지금 설정이 쓰지 않는 것을 지운다 (앱을 끌 때).
    pub fn empty_trash(&self) {
        let cfg = self.config();
        let files = std::mem::take(&mut *lock(&self.trash));
        for f in files {
            let used = cfg.dolls.iter().any(|d| d.image == f)
                || matches!(&cfg.display.background, crate::config::Background::Image { path } if *path == f);
            if !used {
                crate::images::remove_file(&self.images_dir, &f);
            }
        }
    }

    pub fn save_now(&self) {
        self.dirty.store(false, Ordering::Release);
        let cfg = self.config();
        if let Err(e) = cfg.save(&self.config_file) {
            eprintln!("config save failed: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg(scale: f32) -> Config {
        let mut c = Config::default_with(0.95);
        c.display.global_scale = scale;
        c
    }

    #[test]
    fn undo_and_redo_walk_the_history() {
        let mut h = History::default();
        h.record(&cfg(1.0)); // 1.0 → 2.0
        h.last = None; // 묶지 않게 (시간이 지난 것처럼)
        h.record(&cfg(2.0)); // 2.0 → 3.0
        let back = h.undo(&cfg(3.0)).unwrap();
        assert_eq!(back.display.global_scale, 2.0);
        let back = h.undo(&back).unwrap();
        assert_eq!(back.display.global_scale, 1.0);
        assert!(h.undo(&back).is_none());
        let fwd = h.redo(&back).unwrap();
        assert_eq!(fwd.display.global_scale, 2.0);
        assert!(h.can_undo() && h.can_redo());
        // 새로 바꾸면 다시 하기는 사라진다.
        h.record(&fwd);
        assert!(!h.can_redo());
    }

    #[test]
    fn quick_successive_changes_are_one_step() {
        // 슬라이더를 끄는 동안의 변경들은 한 단계로: 되돌리면 끌기 전으로 간다.
        let mut h = History::default();
        for s in [1.0, 1.1, 1.2, 1.3] {
            h.record(&cfg(s));
        }
        assert_eq!(h.undo(&cfg(1.4)).unwrap().display.global_scale, 1.0);
        assert!(!h.can_undo());
    }
}
