use crate::types::Location;

pub struct LineIndex {
    line_starts: Vec<usize>,
}

impl LineIndex {
    pub fn new(source: &str) -> Self {
        let mut line_starts = vec![0usize];
        let bytes = source.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            match bytes[i] {
                b'\r' => {
                    if i + 1 < bytes.len() && bytes[i + 1] == b'\n' {
                        i += 2;
                    } else {
                        i += 1;
                    }
                    line_starts.push(i);
                }
                b'\n' => {
                    i += 1;
                    line_starts.push(i);
                }
                _ => i += 1,
            }
        }
        Self { line_starts }
    }

    pub fn line_count_zero_based_eof(&self) -> usize {
        self.line_starts.len().saturating_sub(1)
    }

    pub fn line_col(&self, source: &str, offset: usize) -> (usize, usize) {
        let off = offset.min(source.len());
        let idx = match self.line_starts.binary_search(&off) {
            Ok(i) => i,
            Err(i) => i.saturating_sub(1),
        };
        let line_start = self.line_starts[idx];
        let slice = &source[line_start..off];
        let col = if slice.is_ascii() {
            slice.len() + 1
        } else {
            slice.encode_utf16().count() + 1
        };
        (idx + 1, col)
    }

    pub fn byte_range_to_location(
        &self,
        source: &str,
        start: usize,
        end: usize,
        file: &str,
    ) -> Location {
        let (start_line, start_column) = self.line_col(source, start);
        let (end_line, end_column) = self.line_col(source, end);
        Location {
            file: file.to_string(),
            start_line,
            start_column,
            end_line,
            end_column,
        }
    }
}
