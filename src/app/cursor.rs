/// Functions for cursor movement and text editing
#[derive(Clone)]
pub struct CursorEditor {
    pub position: usize,
    pub text: String,
}

impl CursorEditor {
    pub fn new() -> Self {
        Self {
            position: 0,
            text: String::new(),
        }
    }

    pub fn move_left(&mut self) {
        if self.position > 0 {
            self.position -= 1;
        }
    }

    pub fn move_right(&mut self) {
        if self.position < self.text.len() {
            self.position += 1;
        }
    }

    pub fn insert_char(&mut self, c: char) {
        self.text.insert(self.position, c);
        self.position += 1;
    }

    pub fn delete_char(&mut self) {
        if self.position < self.text.len() {
            self.text.remove(self.position);
        }
    }

    pub fn backspace(&mut self) {
        if self.position > 0 {
            self.position -= 1;
            self.text.remove(self.position);
        }
    }

    pub fn clear(&mut self) {
        self.text.clear();
        self.position = 0;
    }

    pub fn replace_text(&mut self, new_text: &str) {
        self.text = new_text.to_string();
        self.position = self.text.len();
    }
}
