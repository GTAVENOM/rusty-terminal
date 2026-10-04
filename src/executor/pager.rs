use std::io::{self, IsTerminal, Write};
use std::process::{Command, Stdio};

pub struct Pager {
    enabled: bool,
}

impl Pager {
    pub fn new(enabled: bool) -> Self {
        Self { enabled }
    }

    /// Retrieves the terminal height in lines (rows), defaulting to 24 if undetectable.
    pub fn terminal_height() -> usize {
        termimad::crossterm::terminal::size()
            .map(|(_cols, rows)| rows as usize)
            .unwrap_or(24)
    }

    /// Determines if output should be piped through a pager given line count, height, and TTY status.
    pub fn should_paginate_with_height(
        &self,
        line_count: usize,
        term_height: usize,
        is_tty: bool,
    ) -> bool {
        if !self.enabled || !is_tty {
            return false;
        }
        // If line count exceeds the usable terminal height (leaving margin for headers/cards)
        let threshold = term_height.saturating_sub(4).max(1);
        line_count > threshold
    }

    /// Determines if output should be piped through a pager for the current terminal environment.
    pub fn should_paginate(&self, line_count: usize) -> bool {
        let is_tty = io::stdout().is_terminal();
        let height = Self::terminal_height();
        self.should_paginate_with_height(line_count, height, is_tty)
    }

    /// Counts lines in a byte buffer.
    pub fn count_lines(content: &[u8]) -> usize {
        if content.is_empty() {
            return 0;
        }
        let newlines = content.iter().filter(|&&b| b == b'\n').count();
        if content.ends_with(b"\n") {
            newlines
        } else {
            newlines + 1
        }
    }

    /// Displays the given content either through the pager (if long) or directly to stdout.
    pub fn display(&self, content: &[u8]) -> io::Result<()> {
        let line_count = Self::count_lines(content);
        if self.should_paginate(line_count) {
            if self.run_pager(content).is_err() {
                // If running pager fails (e.g. less missing or broken pipe), fallback to direct stdout
                let mut out = io::stdout();
                out.write_all(content)?;
                out.flush()?;
            }
        } else {
            let mut out = io::stdout();
            out.write_all(content)?;
            out.flush()?;
        }
        Ok(())
    }

    /// Spawns the pager ($PAGER or `less -R`) and writes `content` to its stdin.
    fn run_pager(&self, content: &[u8]) -> io::Result<()> {
        let pager_env = std::env::var("PAGER").unwrap_or_default();
        let (executable, args) = if !pager_env.trim().is_empty() {
            let parts: Vec<String> = pager_env.split_whitespace().map(|s| s.to_string()).collect();
            (parts[0].clone(), parts[1..].to_vec())
        } else {
            ("less".to_string(), vec!["-R".to_string()])
        };

        let mut child = Command::new(&executable)
            .args(&args)
            .stdin(Stdio::piped())
            .stdout(Stdio::inherit())
            .stderr(Stdio::inherit())
            .spawn()?;

        if let Some(mut stdin) = child.stdin.take() {
            // Write to pager stdin. Ignore BrokenPipe if user quits pager with 'q' early
            match stdin.write_all(content) {
                Ok(_) => {}
                Err(err) if err.kind() == io::ErrorKind::BrokenPipe => {}
                Err(err) => return Err(err),
            }
            let _ = stdin.flush();
            drop(stdin);
        }

        let _ = child.wait()?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_count_lines_empty() {
        assert_eq!(Pager::count_lines(b""), 0);
    }

    #[test]
    fn test_count_lines_single_line_with_newline() {
        assert_eq!(Pager::count_lines(b"hello world\n"), 1);
    }

    #[test]
    fn test_count_lines_single_line_no_newline() {
        assert_eq!(Pager::count_lines(b"hello world"), 1);
    }

    #[test]
    fn test_count_lines_multiple_lines() {
        assert_eq!(Pager::count_lines(b"line 1\nline 2\nline 3\n"), 3);
        assert_eq!(Pager::count_lines(b"line 1\nline 2\nline 3"), 3);
    }

    #[test]
    fn test_should_paginate_disabled() {
        let pager = Pager::new(false);
        assert!(!pager.should_paginate_with_height(100, 24, true));
    }

    #[test]
    fn test_should_paginate_not_tty() {
        let pager = Pager::new(true);
        assert!(!pager.should_paginate_with_height(100, 24, false));
    }

    #[test]
    fn test_should_paginate_short_output() {
        let pager = Pager::new(true);
        // Terminal height 24, threshold = 20. 5 lines should NOT paginate
        assert!(!pager.should_paginate_with_height(5, 24, true));
        assert!(!pager.should_paginate_with_height(20, 24, true));
    }

    #[test]
    fn test_should_paginate_long_output() {
        let pager = Pager::new(true);
        // Terminal height 24, threshold = 20. 21 lines SHOULD paginate
        assert!(pager.should_paginate_with_height(21, 24, true));
        assert!(pager.should_paginate_with_height(100, 24, true));
    }
}
