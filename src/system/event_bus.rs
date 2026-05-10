use crate::traits::UiAction;

#[derive(Default)]
pub struct EventBus {
    queue: Vec<UiAction>,
}

impl EventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn publish(&mut self, action: UiAction) {
        self.queue.push(action);
    }

    pub fn drain(&mut self) -> Vec<UiAction> {
        std::mem::take(&mut self.queue)
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}
