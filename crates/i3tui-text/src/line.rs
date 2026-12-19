//! The one bounded line reader, for anything that reads lines from a
//! source it doesn't trust: a feed, a log, a program's output.

use std::io::{self, BufRead, Read};

/// What [`read_line`] read.
#[derive(Debug, PartialEq, Eq)]
pub enum LineRead {
    /// The reader is done.
    End,
    /// A line, its newline included when it had one.
    Line,
    /// A line past the cap, read past and dropped.
    TooLong,
}

/// The next line of `reader` into `line`, never more than `most` bytes
/// held, so a source that never sends a newline can't fill the memory.
pub fn read_line(
    reader: &mut dyn BufRead,
    line: &mut Vec<u8>,
    most: usize,
) -> io::Result<LineRead> {
    line.clear();
    if Read::take(&mut *reader, most as u64 + 1).read_until(b'\n', line)? == 0 {
        return Ok(LineRead::End);
    }
    // A line just at the cap ends in its newline and reads. Past it, the
    // rest of the line is still to come.
    if line.len() > most && line.last() != Some(&b'\n') {
        line.clear();
        skip_line(reader)?;
        return Ok(LineRead::TooLong);
    }
    Ok(LineRead::Line)
}

/// Reads past the rest of a line, holding none of it.
fn skip_line(reader: &mut dyn BufRead) -> io::Result<()> {
    loop {
        let buf = reader.fill_buf()?;
        if buf.is_empty() {
            return Ok(());
        }
        if let Some(at) = buf.iter().position(|b| *b == b'\n') {
            reader.consume(at + 1);
            return Ok(());
        }
        let n = buf.len();
        reader.consume(n);
    }
}

#[cfg(test)]
mod tests {
    use super::{LineRead, read_line};
    use std::io::{BufReader, Read};

    #[test]
    fn a_line_past_the_cap_is_dropped_and_the_next_reads() {
        let endless = std::io::repeat(b'a').take(100).chain(&b"\nok\n"[..]);
        let mut reader = BufReader::with_capacity(8, endless);
        let mut line = Vec::new();
        assert_eq!(
            read_line(&mut reader, &mut line, 10).ok(),
            Some(LineRead::TooLong)
        );
        assert_eq!(line, b"");
        assert_eq!(
            read_line(&mut reader, &mut line, 10).ok(),
            Some(LineRead::Line)
        );
        assert_eq!(line, b"ok\n");
        assert_eq!(
            read_line(&mut reader, &mut line, 10).ok(),
            Some(LineRead::End)
        );
    }
}
