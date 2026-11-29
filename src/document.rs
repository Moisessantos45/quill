use std::path::PathBuf;

#[derive(Default)]
pub struct Document {
    pub path: Option<PathBuf>,
    pub text: String,
    pub dirty: bool,
    pub stats: Stats,
    pub version: u64,
}

#[derive(Clone, Copy, Default, PartialEq)]
pub struct Stats {
    pub lines: usize,
    pub paragraphs: usize,
    pub words: usize,
    pub chars: usize,
}

impl Document {
    pub fn open(path: PathBuf) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(&path)?;
        let mut d = Self { path: Some(path), text, dirty: false, stats: Stats::default(), version: 0 };
        d.refresh();
        Ok(d)
    }

    pub fn save(&mut self) -> std::io::Result<()> {
        if let Some(p) = &self.path {
            std::fs::write(p, &self.text)?;
            self.dirty = false;
        }
        Ok(())
    }

    pub fn save_as(&mut self, path: PathBuf) -> std::io::Result<()> {
        self.path = Some(path);
        self.save()
    }

    pub fn name(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "Sin título.md".into())
    }

    pub fn touch(&mut self) {
        self.dirty = true;
        self.refresh();
    }

    pub fn refresh(&mut self) {
        self.stats = self.compute_stats();
        self.version += 1;
    }

    fn compute_stats(&self) -> Stats {
        let mut paragraphs = 0;
        let mut in_par = false;
        for l in self.text.lines() {
            if l.trim().is_empty() {
                in_par = false;
            } else if !in_par {
                in_par = true;
                paragraphs += 1;
            }
        }
        Stats {
            paragraphs,
            lines: if self.text.is_empty() { 0 } else { self.text.lines().count().max(1) },
            words: self.text.split_whitespace().count(),
            chars: self.text.chars().count(),
        }
    }
}
