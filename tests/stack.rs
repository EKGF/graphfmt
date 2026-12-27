//! The input does not decide how much stack the formatters need.

mod common;

use {
    common::{Formatter, turtle::Canonical},
    graphfmt::{ExitCode, Syntax},
    std::fmt::Write as _,
};

/// Below the smallest main thread, the 1 MiB of Windows. The tests need up to
/// 517 KiB in a debug build and 141 KiB in a release build, measured on Linux,
/// macOS and Windows. A debug build needs most of it for a file with three
/// statements as well, for the frames of its asynchronous functions.
const STACK: usize = if cfg!(debug_assertions) { 640 } else { 192 } * 1024;

fn on_a_small_stack<T: Send + 'static>(
    work: impl Future<Output = T> + Send + 'static,
) -> T {
    let run = move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        runtime.block_on(Box::pin(work))
    };
    let thread = std::thread::Builder::new().stack_size(STACK);
    thread.spawn(run).unwrap().join().unwrap()
}

/// Two values with the same content, so that all of it is compared.
fn turtle(open: &str, close: &str, levels: usize) -> String {
    let (open, close) = (open.repeat(levels), close.repeat(levels));
    format!("<urn:a> <urn:b> {open}1{close} , {open}1{close} .")
}

fn rdf_xml(open: &str, close: &str, levels: usize) -> String {
    let (open, close) = (open.repeat(levels), close.repeat(levels));
    let value = format!("{open}<ex:p>1</ex:p>{close}");
    format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:ex=\"http://e.x/\"><rdf:Description rdf:about=\"urn:a\">\
         {value}{value}</rdf:Description></rdf:RDF>"
    )
}

#[test]
fn turtle_in_form_1() {
    for (open, close) in [
        ("[ <urn:b> 1 ; <urn:c> ", " ]"),
        ("( 1 ", " )"),
        ("( ", " 1 )"),
    ] {
        let written = turtle(open, close, 500);
        let refused = turtle(open, close, 5_000);
        on_a_small_stack(async move {
            let formatter = Canonical::new();
            formatter.format(&written).await.unwrap();
            let error = formatter.format(&refused).await.unwrap_err();
            assert_eq!(error.exit_code(), ExitCode::Budget, "{error}");
        });
    }
    // Blank nodes that say the same, in a ring. All of it has to be walked
    // along to tell them apart.
    let ring = |length: usize| {
        let mut text = String::new();
        for n in 0..length {
            let next = (n + 1) % length;
            writeln!(text, "_:n{n} <urn:b> _:n{next} .").unwrap();
        }
        text
    };
    on_a_small_stack(async move {
        let formatter = Canonical::new();
        formatter.format(&ring(200)).await.unwrap();
        let error = formatter.format(&ring(300)).await.unwrap_err();
        assert_eq!(error.exit_code(), ExitCode::Budget, "{error}");
    });
}

/// Lines, and every other format to lines and back. Each format has readers
/// and writers of its own.
#[test]
fn from_and_to_lines() {
    for syntax in [
        Syntax::Turtle,
        Syntax::TriG,
        Syntax::RdfXml,
        Syntax::NTriples,
    ] {
        let text = turtle("[ <http://e.x/b> 1 ; <http://e.x/c> ", " ]", 100)
            .replace("urn:", "http://e.x/");
        on_a_small_stack(async move {
            let formatter = Canonical::new();
            let (turtle, lines) = (Syntax::Turtle, Syntax::NQuads);
            let text = formatter.convert(&text, turtle, syntax).await.unwrap();
            let made = formatter.convert(&text, syntax, lines).await.unwrap();
            let again = formatter.convert(&made, lines, lines).await.unwrap();
            assert_eq!(made, again);
            let back = formatter.convert(&made, lines, syntax).await.unwrap();
            assert_eq!(back, text);
        });
    }
}

#[test]
fn the_layout_of_fibo() {
    for (open, close) in [
        (
            "<ex:p rdf:parseType=\"Resource\">",
            "<ex:q>1</ex:q></ex:p>",
        ),
        (
            "<ex:p><rdf:Description><ex:q>1</ex:q>",
            "</rdf:Description></ex:p>",
        ),
    ] {
        let written = rdf_xml(open, close, 500);
        let refused = rdf_xml(open, close, 2_000);
        on_a_small_stack(async move {
            let formatter = Formatter::new();
            formatter.format(&written).await.unwrap();
            let error = formatter.format(&refused).await.unwrap_err();
            assert_eq!(error.exit_code(), ExitCode::Budget, "{error}");
        });
    }
}
