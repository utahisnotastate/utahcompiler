#[derive(Debug, Clone)]
pub struct SourceMap {
    pub file: String,
    pub lines: Vec<String>,
}

impl SourceMap {
    pub fn new(file: impl Into<String>, source: &str) -> Self {
        Self {
            file: file.into(),
            lines: source.lines().map(String::from).collect(),
        }
    }

    pub fn line_col(&self, offset: usize) -> (usize, usize) {
        let mut pos = 0usize;
        for (i, line) in self.lines.iter().enumerate() {
            let next = pos + line.len() + 1;
            if offset < next {
                return (i + 1, offset - pos + 1);
            }
            pos = next;
        }
        (self.lines.len(), 1)
    }
}
