//! Files that start with a byte order mark, as some editors on Windows write
//! them.

mod common;

use common::{Folder, Ran};

const MARK: &str = "\u{FEFF}";
const DOCUMENTS: [(&str, &str, &str); 2] = [
    (
        "design.ttl",
        include_str!("fixtures/form1/in/design.ttl"),
        include_str!("fixtures/form1/out/design.ttl"),
    ),
    (
        "entities.rdf",
        include_str!("fixtures/form1/in/entities.rdf"),
        include_str!("fixtures/form1/out/entities.rdf"),
    ),
];

#[tokio::test]
async fn a_file_with_a_mark_gets_the_canonical_bytes_without_it() {
    for (name, input, formatted) in DOCUMENTS {
        for text in [input, formatted] {
            let folder = Folder::new().await;
            let marked = format!("{MARK}{text}");
            folder.write(name, &marked).await;

            let checked = folder.run(&["--check", name], "").await;
            assert_eq!(checked.code, 1, "{}", checked.errors);
            assert_eq!(checked.output, format!("{name}\n"));
            assert_eq!(folder.read(name).await, marked);

            let ran = folder.run(&[name], "").await;
            assert_eq!(ran.code, 0, "{}", ran.errors);
            assert_eq!(folder.read(name).await, formatted);
            assert_eq!(folder.run(&["--check", name], "").await.code, 0);
        }
    }
}

#[tokio::test]
async fn an_error_in_a_file_with_a_mark_has_its_place() {
    let folder = Folder::new().await;
    for (text, place) in [
        (
            "<urn:a> <urn:b> 1 .\n<urn:a> <urn:b> ] .\n",
            "2:17",
        ),
        // The mark is the first character of the first line.
        ("<urn:a> <urn:b> ] .\n", "1:18"),
    ] {
        let marked = format!("{MARK}{text}");
        folder.write("a.ttl", &marked).await;
        let ran = folder.run(&["a.ttl"], "").await;
        let errors = format!("a.ttl:{place}: error: expected an object\n");
        let expected = Ran { code: 3, output: String::new(), errors };
        assert_eq!(ran, expected);
        assert_eq!(folder.read("a.ttl").await, marked);
    }
}
