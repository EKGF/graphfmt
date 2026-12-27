//! An editor that speaks to `graphfmt lsp`, without the protocol library.

use {
    super::Folder,
    serde_json::{Value, json},
    std::{collections::VecDeque, process::Stdio, time::Duration},
    tokio::{
        io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader},
        process::{Child, ChildStdin, ChildStdout, Command},
    },
};

/// In what the editor counts the characters of a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Units {
    Utf8,
    Utf16,
}

/// An editor with the language server that it started.
pub struct Editor {
    child:    Child,
    input:    Option<ChildStdin>,
    output:   BufReader<ChildStdout>,
    last_id:  i64,
    /// What the server sent while the editor waited for something else.
    pub sent: VecDeque<Value>,
    /// The answer to `initialize`.
    pub is:   Value,
}

impl Editor {
    /// Longer than any test needs on a busy machine.
    const PATIENCE: Duration = Duration::from_mins(2);

    pub fn spawn(folder: &Folder) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_graphfmt"))
            .arg("lsp")
            .current_dir(folder.path(""))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .unwrap();
        let input = child.stdin.take();
        let output = BufReader::new(child.stdout.take().unwrap());
        let (sent, is) = (VecDeque::new(), Value::Null);
        Self { child, input, output, last_id: 0, sent, is }
    }

    /// Start the server with these settings.
    pub async fn start(folder: &Folder, settings: Value, units: Units) -> Self {
        let mut editor = Self::spawn(folder);
        let encodings = match units {
            Units::Utf8 => json!(["utf-16", "utf-8"]),
            Units::Utf16 => json!(["utf-16"]),
        };
        let answer = editor
            .ask(
                "initialize",
                json!({
                    "processId": null,
                    "rootUri": null,
                    "capabilities": {
                        "general": { "positionEncodings": encodings },
                    },
                    "initializationOptions": settings,
                }),
            )
            .await;
        editor.is = answer.unwrap();
        editor.tell("initialized", json!({})).await;
        editor
    }

    pub async fn plain(folder: &Folder) -> Self {
        Self::start(folder, Value::Null, Units::Utf16).await
    }

    pub async fn send(&mut self, message: &Value) {
        let body = message.to_string();
        let head = format!("Content-Length: {}\r\n\r\n", body.len());
        let input = self.input.as_mut().unwrap();
        input.write_all(head.as_bytes()).await.unwrap();
        input.write_all(body.as_bytes()).await.unwrap();
        input.flush().await.unwrap();
    }

    pub async fn tell(&mut self, method: &str, params: Value) {
        let message =
            json!({ "jsonrpc": "2.0", "method": method, "params": params });
        self.send(&message).await;
    }

    /// Send a request, and return its id.
    pub async fn request(&mut self, method: &str, params: Value) -> i64 {
        self.last_id += 1;
        let id = self.last_id;
        self.send(&json!({
            "jsonrpc": "2.0", "id": id, "method": method, "params": params,
        }))
        .await;
        id
    }

    pub async fn ask(
        &mut self,
        method: &str,
        params: Value,
    ) -> Result<Value, Value> {
        let id = self.request(method, params).await;
        self.answer(id).await
    }

    /// The answer to a request.
    pub async fn answer(&mut self, id: i64) -> Result<Value, Value> {
        let answer = self.until(|message| message["id"] == id).await;
        match answer.get("error") {
            Some(error) => Err(error.clone()),
            None => Ok(answer["result"].clone()),
        }
    }

    /// The first message like this. What comes before it stays in `sent`.
    pub async fn until(&mut self, is_it: impl Fn(&Value) -> bool) -> Value {
        if let Some(at) = self.sent.iter().position(&is_it) {
            return self.sent.remove(at).unwrap();
        }
        loop {
            let read = tokio::time::timeout(Self::PATIENCE, self.read());
            let message = read.await.expect("the server does not answer");
            if is_it(&message) {
                return message;
            }
            self.sent.push_back(message);
        }
    }

    async fn read(&mut self) -> Value {
        let mut length = 0;
        loop {
            let mut line = String::new();
            self.output.read_line(&mut line).await.unwrap();
            assert!(line.ends_with("\r\n"), "not a head: {line:?}");
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            let (name, value) = line.split_once(": ").unwrap();
            if name == "Content-Length" {
                length = value.parse().unwrap();
            }
        }
        let mut body = vec![0; length];
        self.output.read_exact(&mut body).await.unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    pub async fn open(&mut self, uri: &str, language: &str, text: &str) {
        let document = json!({
            "uri": uri, "languageId": language, "version": 1, "text": text,
        });
        let params = json!({ "textDocument": document });
        self.tell("textDocument/didOpen", params).await;
    }

    pub async fn change(&mut self, uri: &str, version: i32, changes: Value) {
        let document = json!({ "uri": uri, "version": version });
        let params =
            json!({ "textDocument": document, "contentChanges": changes });
        self.tell("textDocument/didChange", params).await;
    }

    pub fn format_params(uri: &str) -> Value {
        json!({
            "textDocument": { "uri": uri },
            "options": { "tabSize": 2, "insertSpaces": true },
        })
    }

    /// Ask for the edits that format a document. The server has to know it.
    pub async fn format(&mut self, uri: &str) -> Result<Vec<Value>, Value> {
        let edits = self.edits(uri).await?;
        Ok(edits.expect("the document is left alone"))
    }

    /// Ask for the edits that format a document, or `None` if the server
    /// leaves it alone.
    pub async fn edits(
        &mut self,
        uri: &str,
    ) -> Result<Option<Vec<Value>>, Value> {
        let params = Self::format_params(uri);
        let answer = self.ask("textDocument/formatting", params).await;
        // Messages about it can come after the answer, but before the next.
        self.ask("graphfmt/unknown", Value::Null).await.unwrap_err();
        Ok(match answer? {
            Value::Array(edits) => Some(edits),
            Value::Null => None,
            other => panic!("not edits: {other}"),
        })
    }

    /// The errors in a version of a document.
    pub async fn errors(&mut self, uri: &str, version: i32) -> Vec<Value> {
        let message = self
            .until(|message| {
                message["method"] == "textDocument/publishDiagnostics" &&
                    message["params"]["uri"] == uri &&
                    message["params"]["version"] == version
            })
            .await;
        message["params"]["diagnostics"].as_array().unwrap().clone()
    }

    /// The texts of the messages of one kind that came so far.
    pub fn texts(&self, method: &str) -> Vec<String> {
        self.sent
            .iter()
            .filter(|message| message["method"] == method)
            .map(|message| {
                message["params"]["message"].as_str().unwrap().to_owned()
            })
            .collect()
    }

    /// Close the input of the server.
    pub fn hang_up(&mut self) { self.input = None; }

    /// The exit code, and what is on standard error. The input can still be
    /// open.
    pub async fn ended(&mut self) -> (i32, String) {
        let ended = tokio::time::timeout(Self::PATIENCE, self.child.wait());
        let status = ended.await.expect("the server does not end").unwrap();
        let mut errors = String::new();
        let mut output = self.child.stderr.take().unwrap();
        output.read_to_string(&mut errors).await.unwrap();
        (status.code().unwrap(), errors)
    }

    pub async fn quit(mut self) {
        assert_eq!(
            self.ask("shutdown", Value::Null).await,
            Ok(Value::Null)
        );
        self.leave().await;
    }

    /// Exit after `shutdown`, whose answer was the last message.
    pub async fn leave(mut self) {
        self.tell("exit", Value::Null).await;
        assert_eq!(self.ended().await, (0, String::new()));
        let mut rest = Vec::new();
        self.output.read_to_end(&mut rest).await.unwrap();
        assert_eq!(rest, b"", "nothing may follow");
    }
}

impl Units {
    /// The text after the edits, from the last one to the first.
    pub fn apply(self, text: &str, edits: &[Value]) -> String {
        let mut text = text.to_owned();
        let mut limit = text.len();
        for edit in edits.iter().rev() {
            let start = self.offset(&text, &edit["range"]["start"]);
            let end = self.offset(&text, &edit["range"]["end"]);
            assert!(start <= end && end <= limit, "{edits:?}");
            limit = start;
            text.replace_range(start..end, edit["newText"].as_str().unwrap());
        }
        text
    }

    /// The line and the column of a position, as the command counts them.
    pub fn place(self, text: &str, position: &Value) -> (usize, usize) {
        let before = &text[..self.offset(text, position)];
        let start = before.rfind(['\n', '\r']).map_or(0, |at| at + 1);
        let line = position["line"].as_u64().unwrap();
        let line = usize::try_from(line).unwrap() + 1;
        (line, before[start..].chars().count() + 1)
    }

    fn offset(self, text: &str, position: &Value) -> usize {
        let line = position["line"].as_u64().unwrap();
        let mut start = 0;
        for _ in 0..line {
            let end = text[start..].find(['\n', '\r']).unwrap();
            let is_pair = text[start + end..].starts_with("\r\n");
            start += end + if is_pair { 2 } else { 1 };
        }
        let mut left = position["character"].as_u64().unwrap();
        for (at, character) in text[start..].char_indices() {
            if left == 0 {
                return start + at;
            }
            assert!(!matches!(character, '\n' | '\r'), "past the end");
            left -= match self {
                Self::Utf8 => character.len_utf8(),
                Self::Utf16 => character.len_utf16(),
            } as u64;
        }
        assert_eq!(left, 0);
        text.len()
    }
}
