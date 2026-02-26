use crate::buffer::Buffer;

#[derive(Debug, Clone)]
pub struct Window {
    pub buffer_id: usize,
    pub cursor_x: usize,
    pub cursor_y: usize,
    pub row_offset: usize,
    pub col_offset: usize,
    pub wrap: bool,
    pub number: bool,
    pub relativenumber: bool,
}

impl Window {
    pub fn new(buffer_id: usize) -> Self {
        Self {
            buffer_id,
            cursor_x: 0,
            cursor_y: 0,
            row_offset: 0,
            col_offset: 0,
            wrap: false,
            number: false,
            relativenumber: false,
        }
    }

    pub fn clamp_to_buffer(&mut self, buffer: &Buffer) {
        if buffer.line_count() == 0 {
            self.cursor_x = 0;
            self.cursor_y = 0;
            return;
        }
        self.cursor_y = self.cursor_y.min(buffer.line_count() - 1);
        let max_x = buffer.line_len_chars(self.cursor_y);
        self.cursor_x = self.cursor_x.min(max_x);
    }
}
