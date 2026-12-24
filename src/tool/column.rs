//! [`Place`] — line and column of an error.

use {
    async_fs_io::{AsyncFile, FsError},
    rdf_xml_codec::DocumentPosition,
    std::{fmt, num::NonZeroU64},
    tokio::io::AsyncReadExt,
};

/// A line and a column in characters, both counted from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    line:   NonZeroU64,
    column: u64,
}

impl Place {
    const PART: usize = 16 * 1024;

    /// Find the column of `position` by reading `source` up to there again.
    pub(super) async fn locate(
        source: &mut AsyncFile,
        position: DocumentPosition,
    ) -> Result<Self, FsError> {
        source.seek(std::io::SeekFrom::Start(0)).await?;
        let mut column = 1;
        let mut part = source.take(position.byte_offset());
        let mut buffer = vec![0; Self::PART];
        loop {
            let count = part
                .read(&mut buffer)
                .await
                .map_err(|error| Self::failed(part.get_ref(), error))?;
            if count == 0 {
                return Ok(Self { line: position.line(), column });
            }
            for byte in &buffer[..count] {
                match byte {
                    b'\n' => column = 1,
                    // The other bytes of a character do not count.
                    0x80..=0xBF => {},
                    _ => column += 1,
                }
            }
        }
    }

    fn failed(source: &AsyncFile, error: std::io::Error) -> FsError {
        let path = source.path().unwrap_or(std::path::Path::new(""));
        FsError::io(async_fs_io::Operation::Read, path, error)
    }
}

impl fmt::Display for Place {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}:{}", self.line, self.column)
    }
}
