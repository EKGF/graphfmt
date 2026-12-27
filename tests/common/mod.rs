//! What the integration tests share.
#![allow(dead_code, reason = "each test uses a part of it")]

pub mod editor;
pub mod facts;
pub mod fingerprint;
pub mod generate;
pub mod random;
pub mod remarks;
pub mod shuffle;
pub mod turtle;

use {
    async_fs_io::TempDir,
    graphfmt::{
        ChangeObserver,
        FiboFormatter,
        FormatBudget,
        FormatError,
        LiteralChange,
        WriterSink,
    },
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{
        path::{Path, PathBuf},
        process::{Output, Stdio},
        sync::Arc,
    },
    tokio::{io::AsyncWriteExt, process::Command},
};

/// The largest file that a test reads whole.
const MAX_BYTES: usize = 64 * 1024 * 1024;

/// A folder with files, and the command to run on them.
pub struct Folder(TempDir);

impl Folder {
    pub async fn new() -> Self {
        let root = std::env::temp_dir();
        let made = TempDir::create_private(root, "graphfmt-test").await;
        Self(made.unwrap())
    }

    pub fn path(&self, name: &str) -> PathBuf { self.0.path().join(name) }

    pub async fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.path(name);
        async_fs_io::write_bytes(&path, text.as_bytes())
            .await
            .unwrap();
        path
    }

    pub async fn read(&self, name: &str) -> String {
        read(&self.path(name)).await
    }

    /// The names of the files in the folder.
    pub async fn names(&self) -> Vec<String> {
        let root = self.0.path().to_owned();
        let mut entries =
            async_fs_io::DirectoryReader::open(&root).await.unwrap();
        let mut names = Vec::new();
        while let Some(entry) = entries.next().await.unwrap() {
            names.push(entry.name().to_str().unwrap().to_owned());
        }
        names.sort();
        names
    }

    /// Run the command in the folder.
    pub async fn run(&self, arguments: &[&str], input: &str) -> Ran {
        let mut child = Command::new(env!("CARGO_BIN_EXE_graphfmt"))
            .args(arguments)
            .current_dir(self.0.path())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        // The command may stop without reading its input.
        let _ = stdin.write_all(input.as_bytes()).await;
        drop(stdin);
        Ran::from(child.wait_with_output().await.unwrap())
    }
}

/// What the command did.
#[derive(Debug, PartialEq, Eq)]
pub struct Ran {
    pub code:   i32,
    pub output: String,
    pub errors: String,
}

impl From<Output> for Ran {
    fn from(output: Output) -> Self {
        Self {
            code:   output.status.code().unwrap(),
            output: String::from_utf8(output.stdout).unwrap(),
            errors: String::from_utf8(output.stderr).unwrap(),
        }
    }
}

pub async fn read(path: &Path) -> String {
    async_fs_io::read_string_bounded(path, MAX_BYTES)
        .await
        .unwrap()
}

/// Counts the changed literals.
#[derive(Default)]
pub struct Changes(pub usize);

impl ChangeObserver for Changes {
    fn literal_changed(
        &mut self,
        _: &LiteralChange,
    ) -> impl Future<Output = std::io::Result<()>> + Send {
        self.0 += 1;
        std::future::ready(Ok(()))
    }
}

/// The formatter as a library, for text in memory.
#[derive(Clone)]
pub struct Formatter(FiboFormatter);

impl Formatter {
    pub fn new() -> Self { Self::with_budget(FormatBudget::default()) }

    pub fn with_budget(budget: FormatBudget) -> Self {
        let sorter = SorterHandle::spawn(
            SorterConfig::from_fd_limit(256),
            64,
            Arc::new(StaticPressure::new(512 * 1024 * 1024, 0)),
            std::env::temp_dir(),
        );
        Self(FiboFormatter::new(sorter, budget))
    }

    /// The formatted text, and how many literals were changed.
    pub async fn format(
        &self,
        text: &str,
    ) -> Result<(String, usize), FormatError> {
        let mut sink = WriterSink(Vec::new());
        let mut changes = Changes::default();
        self.0
            .format(text.as_bytes(), None, &mut sink, &mut changes)
            .await?;
        Ok((String::from_utf8(sink.0).unwrap(), changes.0))
    }
}
