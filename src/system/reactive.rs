use std::collections::VecDeque;

#[derive(Clone, Debug, Default)]
pub struct EventBus<E: Clone> {
    subscribers: Vec<Option<VecDeque<E>>>,
}

impl<E: Clone> EventBus<E> {
    pub fn new() -> Self {
        Self {
            subscribers: Vec::new(),
        }
    }

    pub fn subscribe(&mut self) -> usize {
        let id = self.subscribers.len();
        self.subscribers.push(Some(VecDeque::new()));
        id
    }

    pub fn unsubscribe(&mut self, id: usize) {
        if let Some(slot) = self.subscribers.get_mut(id) {
            *slot = None;
        }
    }

    pub fn publish(&mut self, event: E) {
        for queue in self.subscribers.iter_mut().flatten() {
            queue.push_back(event.clone());
        }
    }

    pub fn pop(&mut self, id: usize) -> Option<E> {
        self.subscribers
            .get_mut(id)
            .and_then(Option::as_mut)
            .and_then(VecDeque::pop_front)
    }

    pub fn drain(&mut self, id: usize) -> Vec<E> {
        if let Some(Some(queue)) = self.subscribers.get_mut(id) {
            queue.drain(..).collect()
        } else {
            Vec::new()
        }
    }
}
