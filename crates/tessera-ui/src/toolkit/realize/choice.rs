// SPDX-License-Identifier: GPL-3.0-or-later
//! What a drop-down shows and how narrow it may be.

pub struct ChoiceDisplay<'a> {
    pub placeholder: Option<&'a str>,
    pub selected: usize,
}

impl<'a> ChoiceDisplay<'a> {
    pub const fn new(title: &'a str, selected: Option<usize>) -> Self {
        match selected {
            Some(selected) => Self {
                placeholder: None,
                selected,
            },
            None => Self {
                placeholder: Some(title),
                selected: 0,
            },
        }
    }

    pub fn offset(&self) -> usize {
        usize::from(self.placeholder.is_some())
    }

    pub const fn edit(index: usize, offset: usize) -> Option<usize> {
        index.checked_sub(offset)
    }
}

pub const fn gtk_choice_minimum(
    captionless: bool,
    selected: Option<usize>,
) -> (bool, i32, Option<i32>) {
    if selected.is_none() {
        (false, -1, Some(130))
    } else if captionless {
        (false, -1, None)
    } else {
        (true, crate::toolkit::layout::VALUE_TEXT_MIN_CHARS, None)
    }
}
