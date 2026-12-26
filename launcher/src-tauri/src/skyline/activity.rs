//! Native game activity is separate from Fenek's Java process tracker.
use std::sync::atomic::{AtomicUsize, Ordering};

static ACTIVE: AtomicUsize = AtomicUsize::new(0);

pub(super) struct GameActivity {
    running: bool,
}

impl GameActivity {
    /// Hold from before launch preparation until the process monitor takes over.
    pub(super) fn preparing() -> Self {
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        Self { running: false }
    }

    /// Acquire before spawning the monitor so there is no unprotected handoff.
    pub(super) fn running() -> Self {
        ACTIVE.fetch_add(1, Ordering::SeqCst);
        crate::download::quiet::shared().set_native_game(true);
        Self { running: true }
    }
}

impl Drop for GameActivity {
    fn drop(&mut self) {
        if self.running {
            crate::download::quiet::shared().set_native_game(false);
        }
        ACTIVE.fetch_sub(1, Ordering::SeqCst);
    }
}

pub(super) fn busy() -> bool {
    ACTIVE.load(Ordering::SeqCst) > 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preparation_and_process_handoff_never_allow_an_update() {
        assert!(!busy());
        let preparation = GameActivity::preparing();
        assert!(busy());
        let process = GameActivity::running();
        drop(preparation);
        assert!(busy(), "launch completion does not mean the game exited");
        drop(process);
        assert!(!busy());
    }
}
