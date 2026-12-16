use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{watch, Mutex as AsyncMutex};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::adb::{validate_serial, AdbRunner};

use super::scrcpy::{prepare_scrcpy_session, run_scrcpy_stream};
use super::screencap_fallback::run_screencap_fallback;
use super::{
    PreviewError, PreviewMode, PreviewStateEvent, PreviewStateKind, StartPreviewRequest,
    StartPreviewResult,
};

pub type PreviewStateCallback = Arc<dyn Fn(PreviewStateEvent) + Send + Sync + 'static>;
/// Delivers packed binary frame bytes (18-byte LE header + raw H.264/PNG payload).
pub type PreviewFrameCallback = Arc<dyn Fn(Vec<u8>) + Send + Sync + 'static>;

const REPLACE_STOP_TIMEOUT: Duration = Duration::from_secs(3);

struct ActiveSession {
    id: String,
    cancel_tx: watch::Sender<bool>,
    task: Option<JoinHandle<()>>,
}

#[derive(Clone, Default)]
pub struct PreviewManager {
    active: Arc<Mutex<Option<ActiveSession>>>,
    start_lock: Arc<AsyncMutex<()>>,
}

impl PreviewManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Returns the currently active preview session ID, if any.
    pub fn active_session_id(&self) -> Option<String> {
        self.active
            .lock()
            .ok()
            .and_then(|guard| guard.as_ref().map(|s| s.id.clone()))
    }

    /// Starts a live screen preview session, stopping any prior session first.
    /// Defaults to `PreviewMode::Scrcpy` and automatically falls back to `screencap_fallback`
    /// if `scrcpy-server.jar` is missing or startup handshake fails.
    pub async fn start_session(
        &self,
        runner: AdbRunner,
        resource_dir: Option<PathBuf>,
        serial: String,
        request: StartPreviewRequest,
        on_state: PreviewStateCallback,
        on_frame: PreviewFrameCallback,
    ) -> Result<StartPreviewResult, PreviewError> {
        let clean_serial = validate_serial(&serial)?;
        let _start_guard = self.start_lock.lock().await;

        // Stop any previous session and give its cleanup a brief chance to finish.
        self.stop_session_and_wait(None, REPLACE_STOP_TIMEOUT).await;

        let session_id = Uuid::new_v4().to_string();
        let (cancel_tx, mut cancel_rx) = watch::channel(false);

        // Register session immediately so a concurrent `stop_session` cancels startup cleanly.
        self.store_active(ActiveSession {
            id: session_id.clone(),
            cancel_tx: cancel_tx.clone(),
            task: None,
        });

        let requested_mode = request.mode.unwrap_or(PreviewMode::Scrcpy);
        on_state(PreviewStateEvent {
            session_id: session_id.clone(),
            state: PreviewStateKind::Starting,
            fps: None,
            message: Some(match requested_mode {
                PreviewMode::Scrcpy => "Starting scrcpy H.264 preview...".to_string(),
                PreviewMode::ScreencapFallback => {
                    "Starting PNG screencap fallback preview...".to_string()
                }
            }),
        });

        match requested_mode {
            PreviewMode::Scrcpy => {
                match prepare_scrcpy_session(
                    &runner,
                    resource_dir.as_deref(),
                    &clean_serial,
                    &request,
                    &mut cancel_rx,
                )
                .await
                {
                    Ok(mut prepared) => {
                        if *cancel_rx.borrow() {
                            prepared.cleanup().await;
                            self.clear_if_matches(&session_id);
                            return Err(PreviewError::ScrcpyFailed(
                                "Preview cancelled during startup.".to_string(),
                            ));
                        }

                        let active_ref = Arc::clone(&self.active);
                        let sid = session_id.clone();
                        let handle = tokio::spawn(async move {
                            run_scrcpy_stream(prepared, sid.clone(), cancel_rx, on_state, on_frame)
                                .await;
                            clear_slot_if_matches(&active_ref, &sid);
                        });
                        self.attach_task_if_matches(&session_id, handle);

                        Ok(StartPreviewResult {
                            session_id,
                            active_mode: PreviewMode::Scrcpy,
                        })
                    }
                    Err(err) => {
                        if *cancel_rx.borrow() {
                            self.clear_if_matches(&session_id);
                            return Err(err);
                        }

                        on_state(PreviewStateEvent {
                            session_id: session_id.clone(),
                            state: PreviewStateKind::Fallback,
                            fps: None,
                            message: Some(format!("Using PNG screencap fallback: {err}")),
                        });

                        let active_ref = Arc::clone(&self.active);
                        let sid = session_id.clone();
                        let max_fps = request.max_fps;
                        let handle = tokio::spawn(async move {
                            run_screencap_fallback(
                                runner,
                                clean_serial,
                                sid.clone(),
                                max_fps,
                                cancel_rx,
                                on_state,
                                on_frame,
                            )
                            .await;
                            clear_slot_if_matches(&active_ref, &sid);
                        });
                        self.attach_task_if_matches(&session_id, handle);

                        Ok(StartPreviewResult {
                            session_id,
                            active_mode: PreviewMode::ScreencapFallback,
                        })
                    }
                }
            }
            PreviewMode::ScreencapFallback => {
                on_state(PreviewStateEvent {
                    session_id: session_id.clone(),
                    state: PreviewStateKind::Fallback,
                    fps: None,
                    message: Some("PNG screencap fallback mode selected.".to_string()),
                });

                let active_ref = Arc::clone(&self.active);
                let sid = session_id.clone();
                let max_fps = request.max_fps;
                let handle = tokio::spawn(async move {
                    run_screencap_fallback(
                        runner,
                        clean_serial,
                        sid.clone(),
                        max_fps,
                        cancel_rx,
                        on_state,
                        on_frame,
                    )
                    .await;
                    clear_slot_if_matches(&active_ref, &sid);
                });
                self.attach_task_if_matches(&session_id, handle);

                Ok(StartPreviewResult {
                    session_id,
                    active_mode: PreviewMode::ScreencapFallback,
                })
            }
        }
    }

    /// Signals the active preview session (matching `session_id` if provided) to stop.
    /// Returns `true` if a matching session was found and cancelled.
    pub fn stop_session(&self, session_id: Option<&str>) -> bool {
        let session = self.take_matching(session_id);
        if let Some(s) = session {
            let _ = s.cancel_tx.send(true);
            true
        } else {
            false
        }
    }

    /// Signals the matching active session to stop and awaits its completion up to `timeout`.
    pub async fn stop_session_and_wait(&self, session_id: Option<&str>, timeout: Duration) -> bool {
        let Some(mut session) = self.take_matching(session_id) else {
            return false;
        };

        let _ = session.cancel_tx.send(true);
        if let Some(handle) = session.task.take() {
            let _ = tokio::time::timeout(timeout, handle).await;
        }
        true
    }

    fn store_active(&self, session: ActiveSession) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(prev) = guard.replace(session) {
                let _ = prev.cancel_tx.send(true);
            }
        }
    }

    fn take_matching(&self, session_id: Option<&str>) -> Option<ActiveSession> {
        let mut guard = self.active.lock().ok()?;
        match session_id {
            None => guard.take(),
            Some(target) => {
                if guard.as_ref().is_some_and(|s| s.id == target) {
                    guard.take()
                } else {
                    None
                }
            }
        }
    }

    fn attach_task_if_matches(&self, session_id: &str, handle: JoinHandle<()>) {
        if let Ok(mut guard) = self.active.lock() {
            if let Some(active) = guard.as_mut() {
                if active.id == session_id {
                    active.task = Some(handle);
                    return;
                }
            }
        }
        // Session was already stopped/replaced before task attached; abort cleanly.
        handle.abort();
    }

    fn clear_if_matches(&self, session_id: &str) {
        clear_slot_if_matches(&self.active, session_id);
    }
}

fn clear_slot_if_matches(active: &Arc<Mutex<Option<ActiveSession>>>, session_id: &str) {
    if let Ok(mut guard) = active.lock() {
        if guard.as_ref().is_some_and(|s| s.id == session_id) {
            *guard = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn insert_dummy_session(manager: &PreviewManager, id: &str) -> watch::Receiver<bool> {
        let (cancel_tx, cancel_rx) = watch::channel(false);
        let mut rx_for_task = cancel_rx.clone();
        let handle = tokio::spawn(async move {
            while !*rx_for_task.borrow() {
                if rx_for_task.changed().await.is_err() {
                    break;
                }
            }
        });
        manager.store_active(ActiveSession {
            id: id.to_string(),
            cancel_tx,
            task: Some(handle),
        });
        cancel_rx
    }

    #[tokio::test]
    async fn stop_session_respects_session_id() {
        let manager = PreviewManager::new();
        let rx = insert_dummy_session(&manager, "session-a");

        assert_eq!(manager.active_session_id().as_deref(), Some("session-a"));
        assert!(!manager.stop_session(Some("session-other")));
        assert!(!*rx.borrow());
        assert_eq!(manager.active_session_id().as_deref(), Some("session-a"));

        assert!(manager.stop_session(Some("session-a")));
        assert!(*rx.borrow());
        assert_eq!(manager.active_session_id(), None);
        assert!(!manager.stop_session(None));
    }

    #[tokio::test]
    async fn store_active_cancels_previous_session() {
        let manager = PreviewManager::new();
        let rx1 = insert_dummy_session(&manager, "session-1");
        let rx2 = insert_dummy_session(&manager, "session-2");

        assert!(*rx1.borrow());
        assert!(!*rx2.borrow());
        assert_eq!(manager.active_session_id().as_deref(), Some("session-2"));

        assert!(
            manager
                .stop_session_and_wait(None, Duration::from_secs(1))
                .await
        );
        assert!(*rx2.borrow());
        assert_eq!(manager.active_session_id(), None);
    }

    #[tokio::test]
    async fn stop_session_none_stops_whatever_is_active() {
        let manager = PreviewManager::new();
        let rx = insert_dummy_session(&manager, "session-x");

        assert!(manager.stop_session(None));
        assert!(*rx.borrow());
        assert_eq!(manager.active_session_id(), None);
    }

    #[test]
    fn clear_if_matches_only_clears_matching_id() {
        let manager = PreviewManager::new();
        let (tx, _rx) = watch::channel(false);
        manager.store_active(ActiveSession {
            id: "keep-me".into(),
            cancel_tx: tx,
            task: None,
        });

        manager.clear_if_matches("other");
        assert_eq!(manager.active_session_id().as_deref(), Some("keep-me"));

        manager.clear_if_matches("keep-me");
        assert_eq!(manager.active_session_id(), None);
    }
}
