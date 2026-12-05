const LIMIT: usize = 128;

#[derive(Default)]
pub struct History {
    past: Vec<String>,
    future: Vec<String>,
}

impl History {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn record(&mut self, before: &str, after: &str) -> bool {
        if before == after {
            return false;
        }

        self.past.push(before.to_owned());
        self.future.clear();

        if self.past.len() > LIMIT {
            let overflow = self.past.len() - LIMIT;
            self.past.drain(0..overflow);
        }

        true
    }

    pub fn undo(&mut self, current: &str) -> Option<String> {
        let previous = self.past.pop()?;
        self.future.push(current.to_owned());
        Some(previous)
    }

    pub fn redo(&mut self, current: &str) -> Option<String> {
        let next = self.future.pop()?;
        self.past.push(current.to_owned());
        Some(next)
    }

    pub fn can_undo(&self) -> bool {
        !self.past.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unchanged_state_is_not_recorded() {
        let mut history = History::new();

        assert!(!history.record("a", "a"));
        assert!(!history.can_undo());
        assert!(history.record("a", "b"));
        assert!(history.can_undo());
    }

    #[test]
    fn undo_and_redo_walk_the_steps() {
        let mut history = History::new();
        history.record("one", "two");
        history.record("two", "three");

        assert_eq!(history.undo("three").as_deref(), Some("two"));
        assert_eq!(history.undo("two").as_deref(), Some("one"));
        assert!(history.undo("one").is_none());

        assert_eq!(history.redo("one").as_deref(), Some("two"));
        assert_eq!(history.redo("two").as_deref(), Some("three"));
        assert!(history.redo("three").is_none());
    }

    #[test]
    fn a_new_record_drops_the_redo_trail() {
        let mut history = History::new();
        history.record("one", "two");
        history.undo("two");
        assert!(history.can_redo());

        history.record("one", "other");
        assert!(!history.can_redo());
    }

    #[test]
    fn the_trail_keeps_only_the_last_steps() {
        let mut history = History::new();

        for step in 0..LIMIT + 20 {
            history.record(&step.to_string(), &(step + 1).to_string());
        }

        assert_eq!(history.past.len(), LIMIT);
        assert_eq!(history.past[0], 20.to_string());
    }
}
