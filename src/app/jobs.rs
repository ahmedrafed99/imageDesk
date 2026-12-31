//! Slow work (decoding, converting) on a thread so the window stays responsive.

use std::sync::mpsc::{Receiver, TryRecvError, channel};

use eframe::egui;

pub struct Job<T>(Receiver<T>);

impl<T: Send + 'static> Job<T> {
    pub fn spawn(ctx: &egui::Context, work: impl FnOnce() -> T + Send + 'static) -> Self {
        let (sender, receiver) = channel();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            // The receiver is gone if a newer job replaced this one.
            let _ = sender.send(work());
            ctx.request_repaint();
        });
        Self(receiver)
    }
}

/// Takes the result out of `slot` once it is ready. A job that died without a
/// result is dropped too, and reported as `Some(None)`.
pub fn poll<T>(slot: &mut Option<Job<T>>) -> Option<Option<T>> {
    let result = match slot.as_ref()?.0.try_recv() {
        Ok(value) => Some(value),
        Err(TryRecvError::Disconnected) => None,
        Err(TryRecvError::Empty) => return None,
    };
    *slot = None;
    Some(result)
}
