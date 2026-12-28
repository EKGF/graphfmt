//! RDF/XML files that are not in UTF-8.

mod common;

use common::{Folder, Ran};

const LAYOUTS: [&[&str]; 2] = [&[], &["--fibo"]];

/// An encoding, and how a file in it has its characters.
#[derive(Debug, Clone, Copy)]
enum Stored {
    Latin1,
    Windows1252,
    /// Little-endian, with a byte order mark.
    Utf16,
    Utf8,
}

impl Stored {
    /// With a text that needs the encoding.
    const ALL: [(Self, &str); 4] = [
        (Self::Latin1, "caf\u{E9}"),
        (Self::Windows1252, "5 \u{20AC}"),
        (Self::Utf16, "caf\u{E9} 5 \u{20AC} \u{1F600}"),
        (Self::Utf8, "caf\u{E9} 5 \u{20AC}"),
    ];

    const fn name(self) -> &'static str {
        match self {
            Self::Latin1 => "ISO-8859-1",
            Self::Windows1252 => "windows-1252",
            Self::Utf16 => "UTF-16",
            Self::Utf8 => "UTF-8",
        }
    }

    fn encode(self, text: &str) -> Vec<u8> {
        match self {
            Self::Latin1 => Self::single(text, |_| None),
            Self::Windows1252 => {
                Self::single(text, |it| (it == '\u{20AC}').then_some(0x80))
            },
            Self::Utf16 => {
                let mark = std::iter::once(0xFEFF);
                let units = mark.chain(text.encode_utf16());
                units.flat_map(u16::to_le_bytes).collect()
            },
            Self::Utf8 => text.as_bytes().to_vec(),
        }
    }

    fn single(text: &str, special: impl Fn(char) -> Option<u8>) -> Vec<u8> {
        text.chars()
            .map(|it| special(it).unwrap_or_else(|| u8::try_from(it).unwrap()))
            .collect()
    }

    /// Whether this is all that the command says: one line about the encoding,
    /// or nothing for UTF-8.
    fn is_told(self, errors: &str) -> bool {
        if matches!(self, Self::Utf8) {
            return errors.is_empty();
        }
        // The name of UTF-16 can have its byte order.
        let start = format!("a.rdf: note: the file is in {}", self.name());
        errors.starts_with(&start) &&
            errors.ends_with("; graphfmt writes UTF-8\n") &&
            errors.lines().count() == 1
    }

    /// A document with this text, which names this encoding.
    fn document(self, text: &str) -> String {
        format!(
            "<?xml version=\"1.0\" encoding=\"{}\"?>\n\
             <rdf:RDF xmlns:e=\"http://e.x/\" \
             xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
             <rdf:Description rdf:about=\"http://e.x/a\"><e:p>{text}</e:p>\
             </rdf:Description>\n</rdf:RDF>\n",
            self.name()
        )
    }
}

async fn store(folder: &Folder, name: &str, bytes: &[u8]) {
    let path = folder.path(name);
    async_fs_io::write_bytes(&path, bytes).await.unwrap();
}

async fn stored(folder: &Folder, name: &str) -> Vec<u8> {
    async_fs_io::read_bounded(&folder.path(name), 1 << 20)
        .await
        .unwrap()
}

/// The result is the same as for the same document in UTF-8, and says so.
#[tokio::test]
async fn a_file_in_any_encoding_becomes_utf_8() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for layout in LAYOUTS {
        for (encoding, text) in Stored::ALL {
            let context = format!("{encoding:?} {layout:?}");
            let bytes = encoding.encode(&encoding.document(text));
            store(&folder, "a.rdf", &bytes).await;
            folder.write("b.rdf", &Stored::Utf8.document(text)).await;

            let check = [layout, &["--check", "a.rdf"]].concat();
            let checked = folder.run(&check, "").await;
            assert_eq!(checked.code, 1, "{context}");
            assert_eq!(checked.output, "a.rdf\n", "{context}");
            assert!(
                encoding.is_told(&checked.errors),
                "{}",
                checked.errors
            );
            assert_eq!(stored(&folder, "a.rdf").await, bytes);

            let both = [layout, &["a.rdf", "b.rdf"]].concat();
            let ran = folder.run(&both, "").await;
            assert_eq!(ran.code, 0, "{context}: {}", ran.errors);
            assert!(encoding.is_told(&ran.errors), "{}", ran.errors);
            let formatted = folder.read("a.rdf").await;
            assert!(
                formatted.starts_with(
                    "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n"
                )
            );
            assert!(
                formatted.contains(&format!(">{text}</e:p>")),
                "{context}: {formatted}"
            );
            assert_eq!(formatted, folder.read("b.rdf").await, "{context}");

            let again = folder.run(&check, "").await;
            let nothing = Ran {
                code:   0,
                output: String::new(),
                errors: String::new(),
            };
            assert_eq!(again, nothing, "{context}");
        }
    }
}

#[tokio::test]
async fn a_file_in_any_encoding_is_converted() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (encoding, text) in Stored::ALL {
        let bytes = encoding.encode(&encoding.document(text));
        store(&folder, "a.rdf", &bytes).await;
        let ran = folder.run(&["a.rdf", "--output", "a.ttl"], "").await;
        assert_eq!(ran.code, 0, "{encoding:?}: {}", ran.errors);
        assert!(encoding.is_told(&ran.errors), "{}", ran.errors);
        let turtle = folder.read("a.ttl").await;
        assert!(
            turtle.contains(&format!("\"{text}\"")),
            "{turtle}"
        );
        assert_eq!(stored(&folder, "a.rdf").await, bytes);
        async_fs_io::remove_file(&folder.path("a.ttl"))
            .await
            .unwrap();
    }
}

/// The columns count characters, and not the bytes of the file.
#[tokio::test]
async fn errors_have_their_place_in_any_encoding() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (encoding, text) in Stored::ALL {
        let before = "<rdf:Description rdf:about=\"http://e.x/a\"><e:p>";
        let after = "</e:p>";
        let document = encoding.document(text);
        let document = document.replace(after, "</e:p><wrong/>");
        let characters = [before, text, after].concat().chars().count();
        store(&folder, "a.rdf", &encoding.encode(&document)).await;
        for layout in LAYOUTS {
            let ran = folder.run(&[layout, &["a.rdf"]].concat(), "").await;
            let place = format!("a.rdf:3:{}: error: ", characters + 1);
            assert_eq!(ran.code, 3, "{encoding:?}: {}", ran.errors);
            assert!(ran.errors.starts_with(&place), "{}", ran.errors);
        }
    }
}

/// What is no character in the encoding of the file is never replaced.
#[tokio::test]
async fn wrong_bytes_are_an_error_with_their_place() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let before = "<rdf:Description rdf:about=\"http://e.x/a\"><e:p>\u{E9}";
    let column = before.chars().count() + 1;
    // A byte of Latin-1 in UTF-8, and half of a character in UTF-16.
    for (encoding, wrong) in
        [(Stored::Utf8, &b"\xE9"[..]), (Stored::Utf16, b"\x00\xD8")]
    {
        let document = encoding.document("\u{E9}|");
        let (start, end) = document.split_once('|').unwrap();
        let mut bytes = encoding.encode(start);
        let offset = bytes.len();
        bytes.extend(wrong);
        // The rest has no mark of its own.
        let rest = encoding.encode(end);
        let mark = if matches!(encoding, Stored::Utf16) {
            2
        } else {
            0
        };
        bytes.extend(&rest[mark..]);
        store(&folder, "a.rdf", &bytes).await;
        for layout in LAYOUTS {
            let ran = folder.run(&[layout, &["a.rdf"]].concat(), "").await;
            assert_eq!(ran.code, 3, "{encoding:?}: {}", ran.errors);
            let place = format!("a.rdf:3:{column}: error: invalid UTF-");
            assert!(ran.errors.starts_with(&place), "{}", ran.errors);
            let at = format!("at line 3, byte {offset}\n");
            assert!(ran.errors.ends_with(&at), "{}", ran.errors);
            assert_eq!(stored(&folder, "a.rdf").await, bytes);
        }
    }
}

#[tokio::test]
async fn an_unknown_encoding_is_refused() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let document = Stored::Utf8.document("a").replace("UTF-8", "UTF-7");
    folder.write("a.rdf", &document).await;
    let ran = folder.run(&["a.rdf"], "").await;
    let errors = "a.rdf:1:1: error: unsupported character encoding UTF-7\n";
    assert_eq!((ran.code, ran.errors.as_str()), (3, errors));
    assert_eq!(folder.read("a.rdf").await, document);
}

/// An editor sends text. The encoding that this names is no longer the one
/// that it is in, but can be the one in which the editor saves it. The new text
/// would name UTF-8, so that file would be broken.
#[cfg(feature = "lsp")]
#[tokio::test]
async fn an_editor_formats_only_what_it_can_save() {
    use {
        common::editor::{Editor, Units},
        serde_json::json,
    };
    let units = Units::Utf16;
    for (layout, uri) in [
        ("canonical", "untitled:/a/b.rdf"),
        ("canonical", "untitled:/a/b.owl"),
        ("fibo", "untitled:/a/b.rdf"),
    ] {
        for (encoding, text) in Stored::ALL {
            let folder = Folder::new().await;
            folder.write(".git", "").await;
            let settings = json!({ "layout": layout });
            let mut editor = Editor::start(&folder, settings, units).await;
            let document = encoding.document(text);
            editor.open(uri, "xml", &document).await;
            // It can be read, so nothing is marked as an error.
            assert_eq!(editor.errors(uri, 1).await, [json!(null); 0]);

            let edits = editor.edits(uri).await;
            if matches!(encoding, Stored::Utf8) {
                let formatted =
                    units.apply(&document, &edits.unwrap().unwrap());
                assert!(formatted.contains(text), "{formatted}");
            } else {
                let error = edits.unwrap_err();
                let message = error["message"].as_str().unwrap();
                let start = format!(
                    "the first line names the encoding {}, ",
                    encoding.name()
                );
                assert!(message.starts_with(&start), "{message}");
                let shown = editor.texts("window/showMessage");
                assert_eq!(shown, [format!("graphfmt: {uri}: {message}")]);
            }
            editor.quit().await;
        }
    }
}

/// A file in UTF-16 does not have to name its encoding, so only the file tells
/// that the editor will save it in that. The content of an `.owl` file tells
/// its format first, which changes nothing here.
#[cfg(feature = "lsp")]
#[tokio::test]
async fn an_editor_does_not_name_utf_8_in_a_file_in_utf_16() {
    use common::editor::{Editor, Units};
    let units = Units::Utf16;
    let named = Stored::Utf8.document("caf\u{E9}");
    let (_, unnamed) = named.split_once('\n').unwrap();
    let little = Stored::Utf16.encode(unnamed);
    let big = little.chunks(2).flat_map(|it| [it[1], it[0]]);
    let big = big.collect::<Vec<u8>>();
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let mut editor = Editor::plain(&folder).await;
    for name in ["a.rdf", "a.owl"] {
        let path = folder.path(name).to_str().unwrap().replace('\\', "/");
        let uri = format!("file:///{}", path.trim_start_matches('/'));
        editor.open(&uri, "xml", unnamed).await;
        // No file yet.
        assert!(editor.format(&uri).await.is_ok());
        for bytes in [&little, &big] {
            store(&folder, name, bytes).await;
            let error = editor.edits(&uri).await.unwrap_err();
            let message = error["message"].as_str().unwrap();
            assert!(
                message.starts_with("the file is in UTF-16, "),
                "{message}"
            );
            let shown = editor.texts("window/showMessage");
            assert!(
                shown.last().unwrap().ends_with(message),
                "{shown:?}"
            );
        }
        // The advice helps.
        for text in [unnamed, ""] {
            folder.write(name, text).await;
            let edits = editor.format(&uri).await.unwrap();
            let formatted = units.apply(unnamed, &edits);
            assert!(
                formatted.contains("encoding=\"UTF-8\""),
                "{formatted}"
            );
        }
    }
    editor.quit().await;
}

/// The command reads the start of an `.owl` file twice, but tells it once.
#[tokio::test]
async fn an_owl_file_in_utf_16_is_told_once() {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let named = Stored::Utf16.document("caf\u{E9}");
    let (_, unnamed) = named.split_once('\n').unwrap();
    for text in [&named, unnamed] {
        store(&folder, "a.owl", &Stored::Utf16.encode(text)).await;
        let told =
            "a.owl: note: the file is in UTF-16LE; graphfmt writes UTF-8\n";
        for expected in [told, ""] {
            let ran = folder.run(&["a.owl"], "").await;
            assert_eq!((ran.code, ran.errors.as_str()), (0, expected));
        }
        let formatted = folder.read("a.owl").await;
        assert!(
            formatted.contains(">caf\u{E9}</e:p>"),
            "{formatted}"
        );
    }
}

/// A conversion makes a new document, which an editor saves in UTF-8.
#[cfg(feature = "lsp")]
#[tokio::test]
async fn an_editor_converts_every_encoding() {
    use {common::editor::Editor, serde_json::json};
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    for (encoding, text) in Stored::ALL {
        let params = json!({
            "uri": "untitled:/a/b.rdf",
            "languageId": "xml",
            "text": encoding.document(text),
            "syntax": "turtle",
        });
        let made = editor.ask("graphfmt/convert", params).await.unwrap();
        let turtle = made["text"].as_str().unwrap();
        assert!(
            turtle.contains(&format!("\"{text}\"")),
            "{turtle}"
        );
        assert_eq!(made["remarks"], json!([]));
    }
    editor.quit().await;
}
