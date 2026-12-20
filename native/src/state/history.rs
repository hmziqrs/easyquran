#[derive(Debug)]
pub struct History<T> {
    undo: Vec<T>,
    redo: Vec<T>,
    limit: usize,
}

impl<T: Clone> History<T> {
    pub fn new(limit: usize) -> Self {
        Self {
            undo: Vec::new(),
            redo: Vec::new(),
            limit,
        }
    }

    pub fn push(&mut self, state: T) {
        self.undo.push(state);
        if self.undo.len() > self.limit {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: T) -> Option<T> {
        let state = self.undo.pop()?;
        self.redo.push(current);
        Some(state)
    }

    pub fn redo(&mut self, current: T) -> Option<T> {
        let state = self.redo.pop()?;
        self.undo.push(current);
        Some(state)
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undo_redo_and_limit_order_states() {
        let mut history = History::new(2);
        assert!(!history.can_undo());
        history.push(1);
        history.push(2);
        history.push(3);
        assert_eq!(history.undo(4), Some(3));
        assert_eq!(history.undo(3), Some(2));
        assert_eq!(history.undo(2), None);
        assert_eq!(history.redo(2), Some(3));
        assert!(history.can_redo());
        assert_eq!(history.redo(3), Some(4));
        assert!(!history.can_redo());
        history.push(5);
        assert_eq!(history.redo(5), None);
    }
}
