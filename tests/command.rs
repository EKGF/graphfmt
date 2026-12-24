//! The command line: files, standard streams and exit codes.

mod common;

use {
    common::{Folder, Ran},
    std::fmt::Write as _,
};

const INPUT: &str = include_str!("fixtures/in/restrictions.rdf");
const FORMATTED: &str = include_str!("fixtures/out/restrictions.rdf");
const CHANGED_LITERALS: &str = include_str!("fixtures/in/lits.rdf");
const REFUSED: &str = include_str!("fixtures/refused/names.rdf");
const NOT_XML: &str =
    "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n  \
     <!-- é --></b>";

#[tokio::test]
async fn a_file_is_replaced_in_place() {
    let folder = Folder::new().await;
    folder.write("a.rdf", INPUT).await;
    folder.write("b.rdf", FORMATTED).await;
    let ran = folder.run(&["--fibo", "a.rdf", "b.rdf"], "").await;
    let quiet = Ran {
        code:   0,
        output: String::new(),
        errors: String::new(),
    };
    assert_eq!(ran, quiet);
    assert_eq!(folder.read("a.rdf").await, FORMATTED);
    assert_eq!(folder.read("b.rdf").await, FORMATTED);
    assert_eq!(folder.names().await, ["a.rdf", "b.rdf"]);
}

#[tokio::test]
async fn a_formatted_file_is_not_written() {
    let folder = Folder::new().await;
    let path = folder.write("a.rdf", FORMATTED).await;
    let modified = async || {
        async_fs_io::metadata(&path)
            .await
            .unwrap()
            .modified()
            .unwrap()
    };
    let before = modified().await;
    assert_eq!(folder.run(&["--fibo", "a.rdf"], "").await.code, 0);
    assert_eq!(modified().await, before);
}

/// The new content can be a beginning of the old one, or the other way
/// around.
#[tokio::test]
async fn a_difference_at_the_end_is_found() {
    let folder = Folder::new().await;
    folder.write("longer.rdf", &format!("{FORMATTED}\n")).await;
    let ran = folder.run(&["--fibo", "--check", "longer.rdf"], "").await;
    assert_eq!(
        (ran.code, ran.output.as_str()),
        (1, "longer.rdf\n")
    );
    assert_eq!(
        folder.run(&["--fibo", "longer.rdf"], "").await.code,
        0
    );
    assert_eq!(folder.read("longer.rdf").await, FORMATTED);
}

#[tokio::test]
async fn check_lists_files_and_writes_nothing() {
    let folder = Folder::new().await;
    folder.write("a.rdf", INPUT).await;
    folder.write("b.rdf", FORMATTED).await;
    let ran = folder
        .run(&["--fibo", "--check", "a.rdf", "b.rdf"], "")
        .await;
    assert_eq!((ran.code, ran.output.as_str()), (1, "a.rdf\n"));
    assert_eq!(folder.read("a.rdf").await, INPUT);
    assert_eq!(
        folder.run(&["--fibo", "--check", "b.rdf"], "").await.code,
        0
    );
}

#[tokio::test]
async fn standard_input_goes_to_standard_output() {
    let folder = Folder::new().await;
    for arguments in [&["--fibo"][..], &["--fibo", "-"]] {
        let ran = folder.run(arguments, INPUT).await;
        assert_eq!((ran.code, ran.output.as_str()), (0, FORMATTED));
    }
    let ran = folder.run(&["--fibo", "--check"], INPUT).await;
    assert_eq!((ran.code, ran.output.as_str()), (1, "<stdin>\n"));
    let ran = folder.run(&["--fibo", "--check"], FORMATTED).await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
}

#[tokio::test]
async fn changed_literals_are_reported() {
    let ran = Folder::new().await.run(&["--fibo"], CHANGED_LITERALS).await;
    assert_eq!(ran.code, 0);
    assert!(
        ran.errors.contains(
            "<stdin>: note: <http://e.x/A> \
             <http://www.w3.org/2000/01/rdf-schema#label>: put the region of \
             its language in upper case: \"y\"@en-gb -> \"y\"@en-GB\n"
        ),
        "{}",
        ran.errors
    );
}

#[tokio::test]
async fn usage_errors_have_code_2() {
    let folder = Folder::new().await;
    folder.write("a.rdf", INPUT).await;
    folder.write("a.txt", INPUT).await;
    for (arguments, message) in [
        (&["a.rdf"][..], "not available for RDF/XML yet"),
        (&["a.txt"], "does not tell the syntax"),
        (&[], "standard input has no file name"),
        (
            &["--fibo", "-", "a.rdf"],
            "cannot be used with files",
        ),
        (
            &["--fibo", "--syntax", "turtle"],
            "cannot be used with",
        ),
        (&["--unknown"], "unexpected argument"),
    ] {
        let ran = folder.run(arguments, INPUT).await;
        assert_eq!(
            (ran.code, ran.output.as_str()),
            (2, ""),
            "{arguments:?}"
        );
        assert!(ran.errors.contains(message), "{}", ran.errors);
    }
    assert_eq!(folder.read("a.rdf").await, INPUT);
}

#[tokio::test]
async fn a_syntax_error_has_code_3_and_a_place() {
    let folder = Folder::new().await;
    folder.write("a.rdf", NOT_XML).await;
    let ran = folder.run(&["--fibo", "a.rdf"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (3, ""));
    assert!(
        ran.errors.starts_with("a.rdf:2:"),
        "{}",
        ran.errors
    );
    assert_eq!(folder.read("a.rdf").await, NOT_XML);
}

#[tokio::test]
async fn a_failure_leaves_the_file_and_nothing_else() {
    let folder = Folder::new().await;
    folder.write("a.rdf", REFUSED).await;
    let ran = folder.run(&["--fibo", "a.rdf"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (4, ""));
    assert_eq!(folder.read("a.rdf").await, REFUSED);
    assert_eq!(folder.names().await, ["a.rdf"]);
    let ran = folder.run(&["--fibo"], REFUSED).await;
    assert_eq!((ran.code, ran.output.as_str()), (4, ""));
}

/// The failure comes after a part of the new file was written.
#[tokio::test]
async fn a_late_failure_leaves_the_file_and_nothing_else() {
    let mut text = INPUT.replace("</rdf:RDF>", "");
    for n in 0..5000 {
        writeln!(
            text,
            "<rdf:Description rdf:about=\"http://e.x/o#n{n}\"><rdfs:label>a \
             label that is long enough</rdfs:label></rdf:Description>"
        )
        .unwrap();
    }
    text.push_str(
        "<rdf:Description rdf:about=\"http://e.x/zzz\"><rdf:type \
         rdf:resource=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\
         Description\"/></rdf:Description></rdf:RDF>",
    );
    let folder = Folder::new().await;
    folder.write("a.rdf", &text).await;
    let ran = folder.run(&["--fibo", "a.rdf"], "").await;
    assert_eq!(ran.code, 4, "{}", ran.errors);
    assert_eq!(folder.read("a.rdf").await, text);
    assert_eq!(folder.names().await, ["a.rdf"]);
}

#[tokio::test]
async fn files_that_cannot_be_read_have_code_5() {
    let folder = Folder::new().await;
    let ran = folder.run(&["--fibo", "missing.rdf"], "").await;
    assert_eq!(ran.code, 5);
    assert!(
        ran.errors.contains("missing.rdf"),
        "{}",
        ran.errors
    );
    assert_eq!(folder.run(&["--fibo", "."], "").await.code, 5);
}

#[tokio::test]
async fn an_exhausted_budget_has_code_6() {
    let nested = 600;
    let text = format!(
        "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:x=\"http://e.x/\"><rdf:Description \
         rdf:about=\"http://e.x/a\">{}{}</rdf:Description></rdf:RDF>",
        "<x:p><rdf:Description>".repeat(nested),
        "</rdf:Description></x:p>".repeat(nested),
    );
    let ran = Folder::new().await.run(&["--fibo"], &text).await;
    assert_eq!(
        (ran.code, ran.output.as_str()),
        (6, ""),
        "{}",
        ran.errors
    );
}

/// Every file is processed; the first failure decides the exit code.
#[tokio::test]
async fn all_failures_are_reported() {
    let folder = Folder::new().await;
    folder.write("change.rdf", INPUT).await;
    folder.write("form.rdf", REFUSED).await;
    folder.write("syntax.rdf", NOT_XML).await;
    folder.write("last.rdf", INPUT).await;
    let files = [
        "change.rdf",
        "form.rdf",
        "missing.rdf",
        "syntax.rdf",
        "last.rdf",
    ];
    let mut arguments = vec!["--fibo", "--check"];
    arguments.extend(files);
    let ran = folder.run(&arguments, "").await;
    assert_eq!(ran.output, "change.rdf\nlast.rdf\n");
    assert_eq!(ran.code, 4);
    for name in ["form.rdf", "missing.rdf", "syntax.rdf"] {
        let count = ran.errors.lines().filter(|it| it.starts_with(name));
        assert_eq!(count.count(), 1, "{}", ran.errors);
    }
    arguments.remove(1);
    assert_eq!(folder.run(&arguments, "").await.code, 4);
    assert_eq!(folder.read("last.rdf").await, FORMATTED);
}

#[cfg(unix)]
#[tokio::test]
async fn links_and_permissions_stay() {
    let folder = Folder::new().await;
    let path = folder.write("a.rdf", INPUT).await;
    let mut permissions =
        async_fs_io::metadata(&path).await.unwrap().permissions();
    permissions.set_readonly(true);
    async_fs_io::set_permissions(&path, permissions)
        .await
        .unwrap();
    let linked = std::process::Command::new("ln")
        .args(["-s", "a.rdf"])
        .arg(folder.path("link.rdf"))
        .status();
    assert!(linked.unwrap().success());
    assert_eq!(
        folder.run(&["--fibo", "link.rdf"], "").await.code,
        0
    );
    let link = async_fs_io::symlink_metadata(folder.path("link.rdf")).await;
    assert!(link.unwrap().is_symlink());
    assert_eq!(folder.read("a.rdf").await, FORMATTED);
    let metadata = async_fs_io::metadata(&path).await.unwrap();
    assert!(metadata.permissions().readonly());
}
