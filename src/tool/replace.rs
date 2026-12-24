//! [`Replacement`] — the new content of a file, if it is new.

use {
    super::failure::Failure,
    crate::DocumentSink,
    async_fs_io::{AsyncFile, FsError, TempFile},
    std::{
        io,
        path::{Path, PathBuf},
        time::SystemTime,
    },
    tokio::io::{AsyncReadExt, AsyncSeekExt},
};

/// Compares the formatted document with the file that it is to replace. From
/// the first difference on it writes a new file beside the old one, which takes
/// its place only when the document is complete.
pub(super) struct Replacement {
    target:   PathBuf,
    mode:     Mode,
    /// The file as it was, if there was one.
    original: Option<(AsyncFile, Version)>,
    /// How many bytes of the original were the same so far.
    same:     u64,
    state:    State,
    buffer:   Vec<u8>,
}

/// Tells whether a file was written to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Version {
    length:   u64,
    /// Not every file system has it.
    modified: Option<SystemTime>,
}

impl Version {
    async fn of(path: &Path) -> Result<Self, FsError> {
        let metadata = async_fs_io::metadata(path).await?;
        Ok(Self {
            length:   metadata.len(),
            modified: metadata.modified().ok(),
        })
    }
}

/// What to do about a difference.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// Only find out whether there is one.
    Check,
    /// Replace the file.
    Write,
}

enum State {
    Same,
    Different(Option<TempFile>),
}

/// Whether the formatted document differs from the file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Outcome {
    Unchanged,
    Changed,
}

impl Replacement {
    pub(super) async fn open(
        target: PathBuf,
        mode: Mode,
    ) -> Result<Self, FsError> {
        Ok(Self {
            original: Some((
                AsyncFile::open(&target).await?,
                Version::of(&target).await?,
            )),
            target,
            mode,
            same: 0,
            state: State::Same,
            buffer: Vec::new(),
        })
    }

    /// The new content of a file that does not exist yet.
    pub(super) const fn create(target: PathBuf, mode: Mode) -> Self {
        Self {
            original: None,
            target,
            mode,
            same: 0,
            state: State::Same,
            buffer: Vec::new(),
        }
    }

    /// The document is complete: replace the file if it differs, provided
    /// that no other program changed it since [`Self::open`].
    pub(super) async fn commit(mut self) -> Result<Outcome, Failure> {
        if matches!(self.state, State::Same) {
            let is_same = match &self.original {
                Some((original, _)) => {
                    original.metadata().await?.len() == self.same
                },
                None => false,
            };
            if !is_same {
                self.diverge().await?;
            }
        }
        let State::Different(replacement) =
            std::mem::replace(&mut self.state, State::Same)
        else {
            return Ok(Outcome::Unchanged);
        };
        if let Some(replacement) = replacement {
            self.install(replacement).await?;
        }
        Ok(Outcome::Changed)
    }

    /// The document is not complete: remove what was written of it.
    pub(super) async fn discard(self) -> Result<(), FsError> {
        match self.state {
            State::Different(Some(replacement)) => replacement.remove().await,
            _ => Ok(()),
        }
    }

    async fn install(&self, mut replacement: TempFile) -> Result<(), Failure> {
        let result = self.prepare(&mut replacement).await;
        let path = replacement.persist();
        let result = match result {
            Ok(()) => {
                async_fs_io::rename(&path, &self.target)
                    .await
                    .map_err(Failure::from)
            },
            Err(failure) => Err(failure),
        };
        if result.is_err() {
            async_fs_io::remove_if_exists(&path).await?;
        }
        result
    }

    async fn prepare(&self, replacement: &mut TempFile) -> Result<(), Failure> {
        let file = replacement.file_mut()?;
        file.flush().await?;
        file.sync_all().await?;
        let Some((_, version)) = &self.original else {
            return if async_fs_io::try_exists(&self.target).await? {
                Err(Failure::MadeMeanwhile)
            } else {
                Ok(())
            };
        };
        let permissions =
            async_fs_io::metadata(&self.target).await?.permissions();
        async_fs_io::set_permissions(replacement.path(), permissions).await?;
        if Version::of(&self.target).await? != *version {
            return Err(Failure::ChangedMeanwhile);
        }
        Ok(())
    }

    /// Whether the original goes on with `part`.
    async fn matches(&mut self, part: &[u8]) -> io::Result<bool> {
        let Some((original, _)) = &mut self.original else {
            return Ok(false);
        };
        self.buffer.clear();
        let mut next = original.take(part.len() as u64);
        next.read_to_end(&mut self.buffer).await?;
        Ok(self.buffer == part)
    }

    /// Start the new file with the part that is the same.
    async fn diverge(&mut self) -> Result<(), FsError> {
        self.state = State::Different(None);
        if self.mode == Mode::Check {
            return Ok(());
        }
        let folder = self.target.parent().unwrap_or(Path::new("."));
        let mut replacement = TempFile::create(folder).await?;
        let copied = self.copy_same(replacement.file_mut()?).await;
        if let Err(error) = copied {
            let path = replacement.path().to_owned();
            replacement.remove().await?;
            let operation = async_fs_io::Operation::Write;
            return Err(FsError::io(operation, &path, error));
        }
        self.state = State::Different(Some(replacement));
        Ok(())
    }

    async fn copy_same(&mut self, target: &mut AsyncFile) -> io::Result<()> {
        let Some((original, _)) = &mut self.original else {
            return Ok(());
        };
        AsyncSeekExt::rewind(original).await?;
        let mut same = original.take(self.same);
        tokio::io::copy(&mut same, target).await?;
        Ok(())
    }
}

impl DocumentSink for Replacement {
    async fn write(&mut self, part: &[u8]) -> io::Result<()> {
        if matches!(self.state, State::Same) {
            if self.matches(part).await? {
                self.same += part.len() as u64;
                return Ok(());
            }
            self.diverge().await.map_err(io::Error::other)?;
        }
        match &mut self.state {
            State::Different(Some(replacement)) => {
                let file = replacement.file_mut().map_err(io::Error::other)?;
                file.write_all(part).await.map_err(io::Error::other)
            },
            _ => Ok(()),
        }
    }
}
