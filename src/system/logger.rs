use std::cell::RefCell;
use std::sync::Arc;

pub trait UiLogger: Send + Sync {
    fn log(&self, message: &str);
}

pub type SharedUiLogger = Arc<dyn UiLogger>;

thread_local! {
    static CURRENT_UI_LOGGER: RefCell<Option<SharedUiLogger>> = RefCell::new(None);
}

pub struct UiLoggerGuard {
    previous: Option<SharedUiLogger>,
}

impl Drop for UiLoggerGuard {
    fn drop(&mut self) {
        CURRENT_UI_LOGGER.with(|slot| {
            *slot.borrow_mut() = self.previous.take();
        });
    }
}

pub fn push_ui_logger(logger: Option<SharedUiLogger>) -> UiLoggerGuard {
    let previous = CURRENT_UI_LOGGER.with(|slot| {
        let mut slot = slot.borrow_mut();
        std::mem::replace(&mut *slot, logger)
    });
    UiLoggerGuard { previous }
}

pub fn current_ui_logger() -> Option<SharedUiLogger> {
    CURRENT_UI_LOGGER.with(|slot| slot.borrow().clone())
}

pub fn log_with_current_ui_logger(message: impl AsRef<str>) {
    if let Some(logger) = current_ui_logger() {
        logger.log(message.as_ref());
    }
}
