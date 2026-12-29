//! `graphfmt namespaces` and `--override-prefixes`.

mod common;

use common::{Folder, Ran};

const SHOP: &str = "http://shop.example/terms#";
const PETS: &str = "http://pets.example/terms#";

fn ran(code: i32, output: &str, errors: &str) -> Ran {
    Ran {
        code,
        output: output.to_owned(),
        errors: errors.to_owned(),
    }
}

/// What messages call the `.namespaces` file in `folder`.
fn below(folder: &str) -> String {
    let path = std::path::Path::new(folder).join(".namespaces");
    path.display().to_string()
}

/// A folder that is the root of a repository.
async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        if let Some((parent, _)) = name.rsplit_once('/') {
            let parent = folder.path(parent);
            async_fs_io::ensure_dir(parent).await.unwrap();
        }
        folder.write(name, text).await;
    }
    folder
}

/// A document that uses one term, with `prefix` for its namespace.
fn document(prefix: &str, namespace: &str) -> String {
    format!(
        "PREFIX {prefix}: <{namespace}>\n<urn:a> {prefix}:name 1 ; a \
         <http://www.w3.org/2002/07/owl#Thing> .\n"
    )
}

#[tokio::test]
async fn a_new_file_has_what_the_documents_use() {
    let shop = document("shop", SHOP);
    let folder = repository(&[
        ("a.ttl", &shop),
        ("deep/b.rdf", &format!(
            "<rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
             xmlns:pets=\"{PETS}\"><rdf:Description rdf:about=\"{PETS}Dog\"/>\
             <pets:Dog rdf:about=\"urn:rex\"/></rdf:RDF>"
        )),
        ("deep/c.ttl", "<http://new.example/stock#a> a \
          <http://www.w3.org/2004/02/skos/core#Concept> ; \
          <http://www.w3.org/2000/01/rdf-schema#seeAlso> \
          <http://page.example/x/y> .\n"),
        // These formats have namespaces too, but the command does not read them.
        ("d.jsonld", "{\"@context\": {\"json\": \"http://json.example/terms#\"}, \
          \"@id\": \"json:a\", \"json:name\": 1}"),
        ("e.n3", "@prefix n3: <http://n3.example/terms#> .\nn3:a n3:name 1 ."),
        ("pom.xml", "<project/>"),
        ("page.html", "<p about=\"urn:a\" property=\"urn:x:p\">x</p>"),
    ])
    .await;
    let notes = format!(
        ".namespaces: note: add 'pets:' for <{PETS}>\n\
         .namespaces: note: add 'shop:' for <{SHOP}>\n\
         .namespaces: note: add 'stock:' for <http://new.example/stock#>, \
         for which no file declares a prefix\n"
    );
    let check = folder.run(&["namespaces", "--check"], "").await;
    assert_eq!(check, ran(1, ".namespaces\n", &notes));
    assert!(!folder.names().await.contains(&".namespaces".to_owned()));
    assert_eq!(
        folder.run(&["namespaces"], "").await,
        ran(0, "", &notes)
    );
    assert_eq!(
        folder.read(".namespaces").await,
        format!("pets {PETS}\nshop {SHOP}\nstock http://new.example/stock#\n")
    );
    for arguments in [&["namespaces"][..], &["namespaces", "--check", "."]] {
        assert_eq!(folder.run(arguments, "").await, ran(0, "", ""));
    }
}

#[tokio::test]
async fn lines_stay_as_they_are_unless_pruned() {
    let old = format!(
        "# ours\r\nshop\t{SHOP}\r\n\r\nold http://old.example/#\r\n\
         link http://link.example/\r\n!vendor/\r\n"
    );
    let folder = repository(&[
        (".namespaces", &old),
        ("a.ttl", &document("shop", SHOP)),
        ("b.ttl", &document("pets", PETS)),
        ("c.ttl", "<urn:a> <http://www.w3.org/2000/01/rdf-schema#seeAlso> \
          <http://link.example/a> .\n"),
        ("vendor/bad.ttl", "this is not Turtle"),
    ])
    .await;
    let added = format!(".namespaces: note: add 'pets:' for <{PETS}>\n");
    assert_eq!(
        folder.run(&["namespaces"], "").await,
        ran(0, "", &added)
    );
    let new = format!("{old}pets {PETS}\r\n");
    assert_eq!(folder.read(".namespaces").await, new);
    let removed =
        ".namespaces: note: remove 'old:' for <http://old.example/#>, unused\n";
    let prune = ["namespaces", "--prune", "--check"];
    assert_eq!(
        folder.run(&prune, "").await,
        ran(1, ".namespaces\n", removed)
    );
    assert_eq!(folder.read(".namespaces").await, new);
    assert_eq!(
        folder.run(&prune[..2], "").await,
        ran(0, "", removed)
    );
    assert_eq!(
        folder.read(".namespaces").await,
        new.replace("old http://old.example/#\r\n", "")
    );
}

#[tokio::test]
async fn conflicts_are_left_to_a_person() {
    let folder = repository(&[
        (".namespaces", "taken http://taken.example/#\n"),
        ("a.ttl", &document("shop", SHOP)),
        ("b.ttl", &document("store", SHOP)),
        ("c.ttl", &document("ex", "http://one.example/#")),
        ("d.ttl", &document("ex", "http://two.example/#")),
        ("e.ttl", &document("taken", PETS)),
        ("f.ttl", &document("s", "https://schema.org/")),
    ])
    .await;
    let ran = folder.run(&["namespaces"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (0, ""));
    assert_eq!(
        ran.errors,
        format!(
            ".namespaces: warning: <{SHOP}> has several prefixes: 'shop:' in \
             a.ttl, 'store:' in b.ttl\n\
             .namespaces: warning: 'ex:' stands for several namespaces: \
             <http://one.example/#> in c.ttl, <http://two.example/#> in \
             d.ttl\n\
             .namespaces: warning: 'taken:' stands for \
             <http://taken.example/#> in a .namespaces file, but for \
             <{PETS}> in e.ttl\n\
             .namespaces: warning: <https://schema.org/> is almost \
             <http://schema.org/>; they differ in: http or https\n\
             .namespaces: note: add 's:' for <https://schema.org/>\n"
        )
    );
    assert_eq!(
        folder.read(".namespaces").await,
        "taken http://taken.example/#\ns https://schema.org/\n"
    );
}

#[tokio::test]
async fn files_above_and_below_count() {
    let shop = document("shop", SHOP);
    let folder = repository(&[
        (".namespaces", &format!("shop {SHOP}\n")),
        ("sub/a.ttl", &shop),
        ("sub/deep/.namespaces", &format!("pets {PETS}\n")),
        ("sub/deep/b.ttl", &document("pets", PETS)),
    ])
    .await;
    let nothing = folder.run(&["namespaces", "sub"], "").await;
    assert_eq!(nothing, ran(0, "", ""));
    assert!(!folder.path("sub/.namespaces").exists());
    // Outside `deep` nothing has it.
    folder.write("sub/c.ttl", &document("pets", PETS)).await;
    let name = below("sub");
    let added = format!("{name}: note: add 'pets:' for <{PETS}>\n");
    assert_eq!(
        folder.run(&["namespaces", "sub"], "").await,
        ran(0, "", &added)
    );
}

#[tokio::test]
async fn what_git_ignores_is_not_read() {
    let bad = "this is not Turtle";
    let folder = repository(&[
        (".gitignore", "/build/\n*.tmp.ttl\n"),
        ("build/a.ttl", bad),
        ("sub/a.tmp.ttl", bad),
        ("sub/.gitignore", "!keep.tmp.ttl\n"),
        ("sub/keep.tmp.ttl", &document("shop", SHOP)),
        (".hidden/a.ttl", bad),
    ])
    .await;
    let added = format!(".namespaces: note: add 'shop:' for <{SHOP}>\n");
    assert_eq!(
        folder.run(&["namespaces", "--check"], "").await,
        ran(1, ".namespaces\n", &added)
    );
    let check = folder.run(&["namespaces", "--check", "sub"], "").await;
    assert_eq!(check.output, format!("{}\n", below("sub")));
}

#[tokio::test]
async fn nothing_is_written_when_a_file_cannot_be_read() {
    let folder = repository(&[
        ("a.ttl", &document("shop", SHOP)),
        ("b.ttl", "this is not Turtle"),
    ])
    .await;
    let failed = folder.run(&["namespaces"], "").await;
    assert_eq!((failed.code, failed.output.as_str()), (3, ""));
    assert!(failed.errors.starts_with("b.ttl:1:1: error: "));
    assert!(failed.errors.ends_with(
        ".namespaces: error: not updated, because not every file could be \
         read\n"
    ));
    assert!(!folder.path(".namespaces").exists());
    folder.write(".namespaces", "shop\n").await;
    assert_eq!(folder.run(&["namespaces"], "").await.code, 3);
    assert_eq!(
        folder.run(&["namespaces", "a.ttl"], "").await.code,
        5
    );
    assert_eq!(
        folder.run(&["namespaces", "none"], "").await.code,
        5
    );
    let usage = folder.run(&["namespaces", "--fibo"], "").await;
    assert_eq!(usage.code, 2);
}

#[tokio::test]
async fn a_project_can_override_prefixes() {
    let text = format!(
        "PREFIX ex: <{PETS}>\nPREFIX s: <{SHOP}>\n<urn:a> ex:name 1 ; s:name \
         2 .\n"
    );
    let folder = repository(&[
        (
            ".namespaces",
            &format!("shop {SHOP}\nex http://ex.example/#\n!vendor/\n"),
        ),
        ("a.ttl", &text),
        ("b.ttl", &text),
        ("vendor/a.ttl", &text),
    ])
    .await;
    assert_eq!(folder.run(&["b.ttl"], "").await.code, 0);
    let own = "\n<urn:a>\n    ex:name 1 ;\n    s:name 2 ;\n.\n";
    assert!(folder.read("b.ttl").await.ends_with(own));

    let reports = format!(
        "a.ttl: note: 's:' becomes 'shop:' for <{SHOP}>\n\
         a.ttl: warning: prefix 'ex:' stays with <http://ex.example/#> (the \
         nearest project table); <{PETS}> (the document) gets 'pets:'\n\
         a.ttl: warning: no prefix is declared for <{PETS}>; it gets \
         'pets:'\n"
    );
    let check = ["--override-prefixes", "--check", "a.ttl"];
    assert_eq!(
        folder.run(&check, "").await,
        ran(1, "a.ttl\n", &reports)
    );
    let write = ["--override-prefixes", "a.ttl", "vendor/a.ttl"];
    let written = folder.run(&write, "").await;
    assert_eq!((written.code, written.output.as_str()), (0, ""));
    assert!(written.errors.starts_with(&reports));
    assert_eq!(
        folder.read("a.ttl").await,
        format!(
            "PREFIX pets: <{PETS}>\nPREFIX shop: <{SHOP}>\n\n<urn:a>\n    \
             pets:name 1 ;\n    shop:name 2 ;\n.\n"
        )
    );
    assert_eq!(folder.read("vendor/a.ttl").await, text);
    // What is written is stable.
    assert_eq!(folder.run(&check, "").await, ran(0, "", ""));
    let fibo = ["--fibo", "--override-prefixes", "a.rdf"];
    assert_eq!(folder.run(&fibo, "").await.code, 2);
}
