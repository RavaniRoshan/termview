use std::io::{self, Write};

use crate::error::Error;

/// Enforce a hard cap on encoded bytes written to a sink.
pub struct LimitedWriter<W: Write> {
    inner: W,
    written: usize,
    max: usize,
}

impl<W: Write> LimitedWriter<W> {
    pub fn new(inner: W, max: usize) -> Self {
        Self {
            inner,
            written: 0,
            max,
        }
    }

    pub fn written(&self) -> usize {
        self.written
    }

    pub fn into_inner(self) -> W {
        self.inner
    }

    fn limit_error(&self) -> io::Error {
        io::Error::other(Error::limit(format!(
            "encoded output exceeded --max-output-bytes ({})",
            self.max
        )))
    }
}

impl<W: Write> Write for LimitedWriter<W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        let remaining = self.max.saturating_sub(self.written);
        if remaining == 0 {
            return Err(self.limit_error());
        }
        let n = buf.len().min(remaining);
        self.inner.write_all(&buf[..n])?;
        self.written += n;
        if n < buf.len() {
            return Err(self.limit_error());
        }
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}
