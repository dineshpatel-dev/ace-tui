use ratatui::layout::Rect;

#[derive(Clone, Debug)]
pub struct FocusRing<T: Copy + Eq> {
    order: Vec<T>,
    current: usize,
}

impl<T: Copy + Eq> FocusRing<T> {
    pub fn new(order: Vec<T>) -> Self {
        assert!(!order.is_empty(), "focus ring must not be empty");
        Self { order, current: 0 }
    }

    pub fn current(&self) -> T {
        self.order[self.current]
    }

    pub fn set(&mut self, target: T) {
        if let Some(i) = self.order.iter().position(|x| *x == target) {
            self.current = i;
        }
    }

    pub fn next(&mut self) -> T {
        self.current = (self.current + 1) % self.order.len();
        self.current()
    }

    pub fn prev(&mut self) -> T {
        self.current = if self.current == 0 {
            self.order.len() - 1
        } else {
            self.current - 1
        };
        self.current()
    }

    pub fn is_focused(&self, target: T) -> bool {
        self.current() == target
    }

    pub fn focus_at(&mut self, x: u16, y: u16, targets: &[(T, Rect)]) -> Option<T> {
        for (target, rect) in targets {
            if rect_contains(*rect, x, y) {
                self.set(*target);
                return Some(*target);
            }
        }
        None
    }
}

fn rect_contains(rect: Rect, x: u16, y: u16) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

pub fn list_row_index_from_click(
    outer: Rect,
    x: u16,
    y: u16,
    total_rows: usize,
    scroll: usize,
) -> Option<usize> {
    if outer.width < 3 || outer.height < 3 {
        return None;
    }

    let inner = Rect::new(
        outer.x.saturating_add(1),
        outer.y.saturating_add(1),
        outer.width.saturating_sub(2),
        outer.height.saturating_sub(2),
    );

    if x < inner.x || x >= inner.x + inner.width || y < inner.y || y >= inner.y + inner.height {
        return None;
    }

    let row = (y - inner.y) as usize;
    let idx = scroll.saturating_add(row);
    if idx < total_rows { Some(idx) } else { None }
}
