//! Web pages that are not in UTF-8. No character of them is ever replaced.

mod common;

use common::Folder;

/// "café 5 €" in windows-1252.
const TEXT: &[u8] = b"caf\xE9 5 \x80";
/// "café" in ISO-8859-1.
const LATIN: &[u8] = b"caf\xE9";
const BEFORE: &str =
    "<p prefix=\"e: http://e.x/\" about=\"e:a\" property=\"e:p\">";

/// A page in HTML with this in its head, and the text on line 3.
fn html(head: &str, text: &[u8]) -> Vec<u8> {
    let head = format!("<html><head>{head}<title>a</title></head><body>");
    let start = ["<!DOCTYPE html>", &head, BEFORE].join("\n");
    [start.as_bytes(), text, b"</p>\n</body></html>\n"].concat()
}

/// A page in XHTML with this first line, and the text on line 3.
fn xhtml(declaration: &str, text: &[u8]) -> Vec<u8> {
    let start = format!(
        "{declaration}\n<html xmlns=\"http://www.w3.org/1999/xhtml\">\
         <head><title>a</title></head><body>\n{BEFORE}"
    );
    [start.as_bytes(), text, b"</p>\n</body></html>\n"].concat()
}

/// Convert the page to Turtle: the exit code, the errors, and the new file.
async fn convert(name: &str, page: &[u8]) -> (i32, String, Option<String>) {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    let path = folder.path(name);
    async_fs_io::write_bytes(&path, page).await.unwrap();
    let ran = folder.run(&[name, "--output", "a.ttl"], "").await;
    let is_made = folder.names().await.contains(&"a.ttl".to_owned());
    let turtle = if is_made {
        Some(folder.read("a.ttl").await)
    } else {
        None
    };
    (ran.code, ran.errors, turtle)
}

async fn assert_text(name: &str, page: &[u8], text: &str) {
    let (code, errors, turtle) = convert(name, page).await;
    let shown = String::from_utf8_lossy(page);
    // The page stays as it is, so there is nothing to tell.
    assert_eq!((code, errors.as_str()), (0, ""), "{shown}");
    let turtle = turtle.unwrap();
    assert!(
        turtle.contains(&format!("\"{text}\"")),
        "{turtle}{shown}"
    );
}

/// The page is refused where the byte is that is no character, and the message
/// has these parts.
async fn assert_refused(name: &str, page: &[u8], parts: &[&str]) {
    let (code, errors, turtle) = convert(name, page).await;
    let shown = String::from_utf8_lossy(page);
    assert_eq!((code, turtle), (3, None), "{errors}{shown}");
    let column = BEFORE.len() + "caf".len() + 1;
    let place = format!("{name}:3:{column}: error: ");
    assert!(errors.starts_with(&place), "{errors}{shown}");
    for part in parts {
        assert!(errors.contains(part), "{errors}{shown}");
    }
}

/// In HTML, `ISO-8859-1` is another name for windows-1252, also in browsers.
/// See <https://encoding.spec.whatwg.org/#names-and-labels>.
#[tokio::test]
async fn html_is_in_the_encoding_that_its_head_names() {
    for name in ["ISO-8859-1", "iso-8859-1", "windows-1252"] {
        for head in [
            format!("<meta charset=\"{name}\">"),
            format!("<META CHARSET={name}>"),
            format!(
                "<meta http-equiv=\"Content-Type\" content=\"text/html; \
                 charset={name}\">"
            ),
        ] {
            let page = html(&head, TEXT);
            assert_text("a.html", &page, "caf\u{E9} 5 \u{20AC}").await;
        }
    }
}

/// In XML, `ISO-8859-1` is itself: it has no euro sign.
#[tokio::test]
async fn xhtml_is_in_the_encoding_that_its_first_line_names() {
    for (name, bytes, text) in [
        ("ISO-8859-1", LATIN, "caf\u{E9}"),
        ("windows-1252", TEXT, "caf\u{E9} 5 \u{20AC}"),
    ] {
        let first = format!("<?xml version=\"1.0\" encoding=\"{name}\"?>");
        assert_text("a.xhtml", &xhtml(&first, bytes), text).await;
    }
}

/// Without a name the encoding is not guessed.
#[tokio::test]
async fn a_page_that_names_no_encoding_is_in_utf_8() {
    let text = "caf\u{E9} 5 \u{20AC}";
    let first = "<?xml version=\"1.0\"?>";
    assert_text("a.html", &html("", text.as_bytes()), text).await;
    assert_text("a.xhtml", &xhtml(first, text.as_bytes()), text).await;
    for bytes in [LATIN, TEXT] {
        assert_refused("a.html", &html("", bytes), &["UTF-8"]).await;
        assert_refused("a.xhtml", &xhtml(first, bytes), &["UTF-8"]).await;
    }
}

#[tokio::test]
async fn a_wrong_byte_is_an_error_with_its_place() {
    let head = "<meta charset=\"utf-8\">";
    let first = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>";
    for bytes in [LATIN, TEXT] {
        assert_refused("a.html", &html(head, bytes), &["UTF-8"]).await;
        assert_refused("a.xhtml", &xhtml(first, bytes), &["UTF-8"]).await;
    }
}

/// HTML passes over a name that nobody knows, as browsers do. It does not guess
/// either: a byte that is not in UTF-8 is an error.
#[tokio::test]
async fn an_encoding_that_nobody_knows_is_never_guessed() {
    let page = html("<meta charset=\"x-unknown\">", LATIN);
    assert_refused("a.html", &page, &["UTF-8"]).await;
    let japanese = html("<meta charset=\"iso-2022-jp\">", b"a");
    let first = "<?xml version=\"1.0\" encoding=\"x-unknown\"?>";
    for (name, page, encoding) in [
        ("a.html", japanese, "iso-2022-jp"),
        ("a.xhtml", xhtml(first, LATIN), "x-unknown"),
    ] {
        let (code, errors, turtle) = convert(name, &page).await;
        assert_eq!((code, turtle), (3, None), "{errors}");
        let errors = errors.to_ascii_lowercase();
        assert!(errors.contains(encoding), "{errors}");
    }
}

/// The column counts characters, and not the bytes of the file.
#[tokio::test]
async fn other_errors_have_their_place_in_any_encoding() {
    // The address of the page is not known, so the last element is an error,
    // where it ends.
    let last = "</p><p about=\"b\" property=\"http://e.x/p\">c";
    let text = [&b"\xE9\xE9"[..], last.as_bytes()].concat();
    let head = "<meta charset=\"windows-1252\">";
    let first = "<?xml version=\"1.0\" encoding=\"windows-1252\"?>";
    let column = BEFORE.len() + 2 + last.len() + 1;
    for (name, page) in [
        ("a.html", html(head, &text)),
        ("a.xhtml", xhtml(first, &text)),
    ] {
        let (code, errors, turtle) = convert(name, &page).await;
        assert_eq!((code, turtle), (3, None), "{errors}");
        let place = format!("{name}:3:{column}: error: \"b\" is only a part");
        assert!(errors.starts_with(&place), "{errors}");
    }
}

/// The text of an editor is decoded already, whatever the page says.
#[cfg(feature = "lsp")]
#[tokio::test]
async fn an_editor_gives_text_that_is_decoded() {
    use {common::editor::Editor, serde_json::json};
    let text = "caf\u{E9} 5 \u{20AC}";
    let folder = Folder::new().await;
    let mut editor = Editor::plain(&folder).await;
    for name in ["UTF-8", "ISO-8859-1", "windows-1252", "UTF-16"] {
        let head = format!("<meta charset=\"{name}\">");
        let first = format!("<?xml version=\"1.0\" encoding=\"{name}\"?>");
        for (uri, page) in [
            ("untitled:/a.html", html(&head, text.as_bytes())),
            (
                "untitled:/a.xhtml",
                xhtml(&first, text.as_bytes()),
            ),
        ] {
            let params = json!({
                "uri": uri,
                "languageId": "html",
                "text": String::from_utf8(page).unwrap(),
                "syntax": "turtle",
            });
            let made = editor.ask("graphfmt/convert", params).await.unwrap();
            let turtle = made["text"].as_str().unwrap();
            assert!(
                turtle.contains(&format!("\"{text}\"")),
                "{name} {uri}: {turtle}"
            );
            assert_eq!(made["remarks"], json!([]), "{name} {uri}");
        }
    }
    editor.quit().await;
}
