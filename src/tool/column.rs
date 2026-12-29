//! [`Place`] — line and column of an error.

use {
    crate::{Syntax, formats::rdfa},
    async_fs_io::{AsyncFile, FsError},
    rdf_xml_codec::DocumentPosition,
    std::{fmt, io::SeekFrom, num::NonZeroU64},
    tokio::io::ReadBuf,
    xml_input::{CharacterEncoding, ReadError, Utf8Source},
};

/// A line and a column in characters, both counted from one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Place {
    line:   NonZeroU64,
    column: u64,
}

impl Place {
    const PART: usize = 16 * 1024;

    /// Find the column of `position` by reading `source` up to there again. The
    /// position counts the bytes of the file, whatever encoding it is in.
    pub(super) async fn locate(
        source: &mut AsyncFile,
        syntax: Syntax,
        position: DocumentPosition,
    ) -> Result<Self, FsError> {
        source.seek(SeekFrom::Start(0)).await?;
        let encoding = match syntax {
            // As their XML declaration says.
            Syntax::RdfXml | Syntax::Xhtml => None,
            Syntax::Html => {
                let encoding = rdfa::html_encoding(&mut *source).await;
                source.seek(SeekFrom::Start(0)).await?;
                // By its name, because that codec can have another version of
                // xml-input, with a type of its own.
                let known = encoding.and_then(|it| it.name().parse().ok());
                Some(known.unwrap_or(CharacterEncoding::UTF_8))
            },
            _ => Some(CharacterEncoding::UTF_8),
        };
        let mut text = Utf8Source::new(source, position.byte_offset());
        if let Some(encoding) = encoding {
            text = text.with_encoding(encoding);
        }
        let mut column = 1;
        let mut buffer = vec![0; Self::PART];
        loop {
            let mut part = ReadBuf::new(&mut buffer);
            let read = std::future::poll_fn(|context| {
                text.poll_read(context, &mut part)
            });
            match read.await {
                Ok(()) if !part.filled().is_empty() => {},
                // What is wrong comes right after the text so far.
                Ok(()) | Err(ReadError::Encoding(_)) => {
                    return Ok(Self { line: position.line(), column });
                },
                Err(ReadError::Io(error)) => {
                    return Err(Self::failed(text.into_inner(), error));
                },
            }
            for byte in part.filled() {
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
