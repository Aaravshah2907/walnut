//! A single-line text input: the state (text and cursor) and the editing operations.
//! Positions are counted in `char`s. (Perfect handling of every emoji sequence needs grapheme
//! clusters: see the `unicode-segmentation` crate. Chars are right for amounts, dates and names.)

use unicode_width::UnicodeWidthChar;

// ANCHOR: input
#[derive(Debug, Clone, Default, PartialEq)]
pub struct InputState {
    value: String,
    /// cursor position in chars (0..=len)
    cursor: usize,
}

impl InputState {
    pub fn new(value: &str) -> InputState {
        InputState { value: value.to_string(), cursor: value.chars().count() }
    }

    pub fn value(&self) -> &str {
        &self.value
    }

    pub fn set(&mut self, value: &str) {
        *self = InputState::new(value);
    }

    pub fn clear(&mut self) {
        *self = InputState::default();
    }

    fn byte_index(&self, chars: usize) -> usize {
        self.value.char_indices().nth(chars).map_or(self.value.len(), |(i, _)| i)
    }

    pub fn len_chars(&self) -> usize {
        self.value.chars().count()
    }

    pub fn insert(&mut self, c: char) {
        let at = self.byte_index(self.cursor);
        self.value.insert(at, c);
        self.cursor += 1;
    }

    pub fn backspace(&mut self) {
        if self.cursor > 0 {
            self.cursor -= 1;
            let at = self.byte_index(self.cursor);
            self.value.remove(at);
        }
    }

    pub fn delete(&mut self) {
        if self.cursor < self.len_chars() {
            let at = self.byte_index(self.cursor);
            self.value.remove(at);
        }
    }

    pub fn left(&mut self) {
        self.cursor = self.cursor.saturating_sub(1);
    }

    pub fn right(&mut self) {
        self.cursor = (self.cursor + 1).min(self.len_chars());
    }

    pub fn home(&mut self) {
        self.cursor = 0;
    }

    pub fn end(&mut self) {
        self.cursor = self.len_chars();
    }

    /// Delete the word before the cursor (Ctrl-W).
    pub fn delete_word_back(&mut self) {
        while self.cursor > 0 && self.char_before().is_some_and(char::is_whitespace) {
            self.backspace();
        }
        while self.cursor > 0 && self.char_before().is_some_and(|c| !c.is_whitespace()) {
            self.backspace();
        }
    }

    fn char_before(&self) -> Option<char> {
        self.value.chars().nth(self.cursor.checked_sub(1)?)
    }

    /// The slice of text to draw in `width` columns and the cursor's column inside it.
    /// When the text is longer than the box it scrolls so the cursor stays visible.
    pub fn view(&self, width: usize) -> (String, usize) {
        let chars: Vec<char> = self.value.chars().collect();
        let col = |range: &[char]| range.iter().map(|c| c.width().unwrap_or(0)).sum::<usize>();
        let mut start = 0;
        while col(&chars[start..self.cursor]) >= width.max(1) {
            start += 1;
        }
        let mut shown = String::new();
        let mut used = 0;
        for c in &chars[start..] {
            let w = c.width().unwrap_or(0);
            if used + w > width {
                break;
            }
            shown.push(*c);
            used += w;
        }
        (shown, col(&chars[start..self.cursor]))
    }
}
// ANCHOR_END: input

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_at_the_cursor() {
        let mut i = InputState::new("héllo");
        assert_eq!(i.len_chars(), 5);
        i.left();
        i.left();
        i.insert('X');
        assert_eq!(i.value(), "hélXlo");
        i.backspace();
        i.home();
        i.delete();
        assert_eq!(i.value(), "éllo");
        i.end();
        i.insert('!');
        assert_eq!(i.value(), "éllo!");
    }

    #[test]
    fn ctrl_w_deletes_a_word() {
        let mut i = InputState::new("Blue Bottle  ");
        i.delete_word_back();
        assert_eq!(i.value(), "Blue ");
    }

    #[test]
    fn long_text_scrolls_to_keep_the_cursor_visible() {
        let mut i = InputState::new("abcdefghij");
        let (shown, col) = i.view(4);
        assert_eq!((shown.as_str(), col), ("hij", 3));
        i.home();
        assert_eq!(i.view(4), ("abcd".to_string(), 0));
    }

    #[test]
    fn wide_characters_take_two_columns() {
        let i = InputState::new("a🍕");
        assert_eq!(i.view(10), ("a🍕".to_string(), 3));
    }
}
