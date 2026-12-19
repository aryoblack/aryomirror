pub mod ws_server;

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::Ordering;
use std::sync::Mutex;
use std::time::Instant;

use crate::core::{AppError, AppResult};
use crate::engine::scrcpy::control::ControlMessage;
use crate::engine::scrcpy::mp4_muxer::Mp4Muxer;
use crate::engine::scrcpy::session::{
    ActiveScrcpySession, RecordingSink, ScrcpySessionInfo, ScrcpySessionStats,
};

pub const LOOPBACK_BIND_HOST: &str = "127.0.0.1";
pub const DEFAULT_FRAME_QUEUE_CAPACITY: usize = 8;

/// Tracks active scrcpy streaming sessions and their cancellation tokens.
pub struct StreamRegistry {
    sessions: Mutex<HashMap<String, ActiveScrcpySession>>,
}

impl StreamRegistry {
    pub fn new() -> Self {
        Self {
            sessions: Mutex::new(HashMap::new()),
        }
    }

    pub fn insert(&self, session: ActiveScrcpySession) -> ScrcpySessionInfo {
        let info = session.info.clone();
        if let Ok(mut map) = self.sessions.lock() {
            map.insert(info.session_id.clone(), session);
        }
        info
    }

    pub fn stop(&self, session_id: &str) -> bool {
        if let Ok(mut map) = self.sessions.lock() {
            if let Some(sess) = map.remove(session_id) {
                sess.cancel_token.cancel();
                return true;
            }
        }
        false
    }

    pub fn send_control(&self, session_id: &str, msg: ControlMessage) -> AppResult<()> {
        let map = self
            .sessions
            .lock()
            .map_err(|_| AppError::Internal("Stream registry mutex poisoned".to_string()))?;
        let sess = map
            .get(session_id)
            .ok_or_else(|| AppError::NotFound(format!("Session '{}' not active", session_id)))?;
        let tx = sess.control_tx.as_ref().ok_or_else(|| {
            AppError::NotImplemented("Control channel is not enabled for this session".to_string())
        })?;
        tx.try_send(msg).map_err(|e| match e {
            tokio::sync::mpsc::error::TrySendError::Full(_) => {
                AppError::Internal("Control input queue is full".to_string())
            }
            tokio::sync::mpsc::error::TrySendError::Closed(_) => {
                sess.cancel_token.cancel();
                AppError::Internal(
                    "Control channel closed (session ended — click Stop then Start Mirroring again)"
                        .to_string(),
                )
            }
        })
    }

    pub fn start_recording(&self, session_id: &str, output_path: PathBuf) -> AppResult<()> {
        let map = self
            .sessions
            .lock()
            .map_err(|_| AppError::Internal("Stream registry mutex poisoned".to_string()))?;
        let sess = map
            .get(session_id)
            .ok_or_else(|| AppError::NotFound(format!("Session '{}' not active", session_id)))?;

        if let Some(parent) = output_path.parent() {
            std::fs::create_dir_all(parent)?;
        }

        let mut rec_guard = sess
            .recording_sink
            .lock()
            .map_err(|_| AppError::Internal("Recording mutex poisoned".to_string()))?;

        if rec_guard.is_some() {
            return Err(AppError::Validation(
                "Recording is already active for this session".to_string(),
            ));
        }

        let muxer = Mp4Muxer::create(&output_path, sess.info.width, sess.info.height)?;
        *rec_guard = Some(RecordingSink {
            file_path: output_path,
            muxer,
            bytes_written: 0,
            started_at: Instant::now(),
            wrote_config: false,
        });
        Ok(())
    }

    pub fn stop_recording(
        &self,
        session_id: &str,
    ) -> AppResult<(String, PathBuf, u64, i64, u32, u32)> {
        let map = self
            .sessions
            .lock()
            .map_err(|_| AppError::Internal("Stream registry mutex poisoned".to_string()))?;
        let sess = map
            .get(session_id)
            .ok_or_else(|| AppError::NotFound(format!("Session '{}' not active", session_id)))?;

        let mut rec_guard = sess
            .recording_sink
            .lock()
            .map_err(|_| AppError::Internal("Recording mutex poisoned".to_string()))?;

        let mut sink = rec_guard.take().ok_or_else(|| {
            AppError::NotFound("No active recording for this session".to_string())
        })?;
        let final_size = sink.muxer.finish()?;
        let duration_ms = sink.started_at.elapsed().as_millis() as i64;

        Ok((
            sess.info.serial.clone(),
            sink.file_path,
            final_size,
            duration_ms,
            sess.info.width,
            sess.info.height,
        ))
    }

    pub fn stats(&self, session_id: &str) -> Option<ScrcpySessionStats> {
        let map = self.sessions.lock().ok()?;
        let sess = map.get(session_id)?;
        Some(ScrcpySessionStats {
            session_id: sess.info.session_id.clone(),
            serial: sess.info.serial.clone(),
            packets_received: sess.packets_received.load(Ordering::Relaxed),
            bytes_received: sess.bytes_received.load(Ordering::Relaxed),
            active: !sess.cancel_token.is_cancelled(),
            last_error: sess.last_error.lock().ok().and_then(|g| g.clone()),
        })
    }

    pub fn active_count(&self) -> usize {
        self.sessions.lock().map(|m| m.len()).unwrap_or(0)
    }

    pub fn list_active(&self) -> Vec<ScrcpySessionInfo> {
        self.sessions
            .lock()
            .map(|mut m| {
                m.retain(|_, s| !s.cancel_token.is_cancelled());
                m.values().map(|s| s.info.clone()).collect()
            })
            .unwrap_or_default()
    }

    pub fn find_by_serial(&self, serial: &str) -> Option<ScrcpySessionInfo> {
        let mut map = self.sessions.lock().ok()?;
        map.retain(|_, s| !s.cancel_token.is_cancelled());
        map.values()
            .find(|s| {
                s.info.serial == serial
                    && s.control_tx.as_ref().map(|tx| !tx.is_closed()).unwrap_or(true)
            })
            .map(|s| s.info.clone())
    }

    pub fn cancel_all(&self) {
        if let Ok(mut map) = self.sessions.lock() {
            for (_, sess) in map.drain() {
                sess.cancel_token.cancel();
            }
        }
    }
}

impl Default for StreamRegistry {
    fn default() -> Self {
        Self::new()
    }
}
