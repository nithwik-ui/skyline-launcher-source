use serde::Serialize;
use std::process::Child;
use std::sync::{
    Arc, Mutex,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Runtime};
use tokio::sync::Notify;

static BUSY: AtomicBool = AtomicBool::new(false);

pub(super) fn busy() -> bool {
    BUSY.load(Ordering::Acquire)
}

#[derive(Default)]
pub(super) struct Operation {
    cancelled: AtomicBool,
    wake: Notify,
}

const CANCELLED: &str = "Operation cancelled.";

impl Operation {
    pub(super) fn start(slot: &Mutex<Option<Arc<Self>>>) -> Result<Guard<'_>, String> {
        let mut current = slot
            .lock()
            .map_err(|_| "Skyline operation state is busy.")?;
        if current.is_some() {
            return Err("A Skyline operation is already running.".into());
        }
        let operation = Arc::new(Self::default());
        *current = Some(operation.clone());
        BUSY.store(true, Ordering::Release);
        Ok(Guard { slot, operation })
    }

    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.wake.notify_one();
    }

    pub(super) fn check(&self) -> Result<(), String> {
        if self.cancelled.load(Ordering::Acquire) {
            return Err(CANCELLED.into());
        }
        Ok(())
    }

    pub(super) async fn cancelled(&self) -> String {
        if self.check().is_ok() {
            self.wake.notified().await;
        }
        CANCELLED.into()
    }

    pub(super) fn check_child(&self, child: &mut Child) -> Result<(), String> {
        self.check().inspect_err(|_| stop_child(child))
    }
}

pub(super) fn stop_child(child: &mut Child) {
    crate::lifecycle::child::kill_group(child.id());
    let _ = child.kill();
    let _ = child.wait();
}

pub(super) struct Guard<'a> {
    slot: &'a Mutex<Option<Arc<Operation>>>,
    pub(super) operation: Arc<Operation>,
}

impl Drop for Guard<'_> {
    fn drop(&mut self) {
        if let Ok(mut current) = self.slot.lock() {
            *current = None;
            BUSY.store(false, Ordering::Release);
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress<'a> {
    message: &'a str,
    bytes: Option<u64>,
    total: Option<u64>,
    seconds: Option<f64>,
    step: Option<u8>,
}

pub(super) enum Update<'a> {
    Message(&'a str),
    Download {
        bytes: u64,
        total: u64,
        elapsed: Duration,
    },
    Launch {
        message: &'a str,
        step: u8,
    },
}

pub(super) fn emit<R: Runtime>(app: &AppHandle<R>, update: Update<'_>) {
    let mut progress = Progress {
        message: "",
        bytes: None,
        total: None,
        seconds: None,
        step: None,
    };
    match update {
        Update::Message(message) => progress.message = message,
        Update::Launch { message, step } => {
            progress.message = message;
            progress.step = Some(step);
        }
        Update::Download {
            bytes,
            total,
            elapsed,
        } => {
            progress.message = "Downloading Rust client…";
            progress.bytes = Some(bytes);
            progress.total = Some(total);
            if bytes > 0 && elapsed >= Duration::from_secs(1) {
                progress.seconds =
                    Some(elapsed.as_secs_f64() * (total - bytes) as f64 / bytes as f64);
            }
        }
    }
    let _ = app.emit("skyline-operation-progress", progress);
}
