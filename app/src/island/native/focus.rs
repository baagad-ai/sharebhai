#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Nothing,
    Take,
    Give(isize),
    Escape,
}

#[derive(Default)]
pub struct Focus {
    previous: Option<isize>,
    held: bool,
}

impl Focus {
    pub fn clicked_in_strip(&mut self, foreground: isize, own: isize) -> Step {
        if self.held {
            return Step::Nothing;
        }
        self.held = true;
        self.previous = (foreground != 0 && foreground != own).then_some(foreground);
        Step::Take
    }

    pub fn strip_closed(&mut self) -> Step {
        if !self.held {
            return Step::Nothing;
        }
        self.held = false;
        match self.previous.take() {
            Some(window) => Step::Give(window),
            None => Step::Nothing,
        }
    }

    pub fn lost(&mut self) {
        self.held = false;
        self.previous = None;
    }

    pub fn escape(&self, strip_open: bool, box_open: bool) -> Step {
        if self.held && strip_open && !box_open {
            Step::Escape
        } else {
            Step::Nothing
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hovering_never_takes_focus_only_a_click_does() {
        let mut f = Focus::default();
        assert_eq!(f.escape(true, false), Step::Nothing);
        assert_eq!(f.clicked_in_strip(500, 9), Step::Take);
        assert_eq!(f.escape(true, false), Step::Escape);
    }

    #[test]
    fn escape_closes_the_strip_only_after_a_click_and_never_over_a_text_box() {
        let mut f = Focus::default();
        f.clicked_in_strip(500, 9);
        assert_eq!(f.escape(true, false), Step::Escape);
        assert_eq!(f.escape(true, true), Step::Nothing);
        assert_eq!(f.escape(false, false), Step::Nothing);
    }

    #[test]
    fn closing_the_strip_gives_focus_back_to_the_window_that_had_it() {
        let mut f = Focus::default();
        f.clicked_in_strip(500, 9);
        assert_eq!(f.strip_closed(), Step::Give(500));
        assert_eq!(f.strip_closed(), Step::Nothing);
    }

    #[test]
    fn a_second_click_does_not_overwrite_the_window_to_return_to() {
        let mut f = Focus::default();
        f.clicked_in_strip(500, 9);
        assert_eq!(f.clicked_in_strip(9, 9), Step::Nothing);
        assert_eq!(f.strip_closed(), Step::Give(500));
    }

    #[test]
    fn nothing_is_given_back_when_our_own_window_was_in_front() {
        let mut f = Focus::default();
        f.clicked_in_strip(9, 9);
        assert_eq!(f.strip_closed(), Step::Nothing);
    }

    #[test]
    fn losing_focus_to_another_window_forgets_it_and_hands_nothing_back() {
        let mut f = Focus::default();
        f.clicked_in_strip(500, 9);
        f.lost();
        assert_eq!(f.escape(true, false), Step::Nothing);
        assert_eq!(f.strip_closed(), Step::Nothing);
    }
}
