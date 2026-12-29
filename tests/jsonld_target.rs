//! Converts the other formats to JSON-LD.

mod common;

use {
    common::{
        Folder,
        Ran,
        random::Random,
        remarks::dataset,
        turtle::{Canonical, Graph},
    },
    graphfmt::{FormatError, Syntax},
};

const SHOP: &str = r#"PREFIX : <http://e.x/shop#>
PREFIX geo: <http://e.x/geo#>
PREFIX unused: <http://e.x/unused#>
PREFIX xsd: <http://www.w3.org/2001/XMLSchema#>

:teapot a :Product ;
    :label "Theepot"@nl, "Teapot" ;
    :place <geo:52.1,4.9> ;
    :near geo:shop ;
    :price 40.50 ;
    :count 6 ;
    :sizes ( 1 "two" [ :size 3 ] ) ;
    :isSold false, "0"^^xsd:boolean ;
    :maker [ :name "Ada" ] ;
.
"#;

const SHOP_JSON: &str = r#"{
  "@context": {
    "geo1": "http://e.x/geo#",
    "ns": "http://e.x/shop#",
    "xsd": "http://www.w3.org/2001/XMLSchema#"
  },
  "@graph": [
    {
      "@id": "ns:teapot",
      "@type": "ns:Product",
      "ns:count": 6,
      "ns:isSold": [
        { "@value": "0", "@type": "xsd:boolean" },
        false
      ],
      "ns:label": [
        "Teapot",
        { "@value": "Theepot", "@language": "nl" }
      ],
      "ns:maker": {
        "ns:name": "Ada"
      },
      "ns:near": { "@id": "geo1:shop" },
      "ns:place": { "@id": "geo:52.1,4.9" },
      "ns:price": { "@value": "40.50", "@type": "xsd:decimal" },
      "ns:sizes": {
        "@list": [
          1,
          "two",
          {
            "ns:size": 3
          }
        ]
      }
    }
  ]
}
"#;

const PREFIX: &str = "PREFIX ex: <http://e.x/>\n\n";

async fn repository(files: &[(&str, &str)]) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    for (name, text) in files {
        folder.write(name, text).await;
    }
    folder
}

/// Convert `text`, which is TriG, with `more` arguments.
async fn json(text: &str, more: &[&str]) -> Ran {
    let folder = repository(&[("a.trig", text)]).await;
    let mut arguments = vec!["a.trig", "--output", "a.jsonld"];
    arguments.extend(more);
    let mut ran = folder.run(&arguments, "").await;
    // The source stays as it is.
    assert_eq!(folder.read("a.trig").await, text);
    let has_output = folder.names().await.contains(&"a.jsonld".to_owned());
    assert_eq!(has_output, ran.code == 0, "{ran:?}");
    if has_output {
        ran.output = folder.read("a.jsonld").await;
    }
    ran
}

#[tokio::test]
async fn a_document_becomes_json_ld() {
    let ran = json(SHOP, &[]).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert_eq!(ran.output, SHOP_JSON);
    let folder = repository(&[("a.jsonld", SHOP_JSON)]).await;
    for arguments in [
        // The new file is in its layout, and stays in step with its source.
        ["--check", "a.jsonld"].as_slice(),
        &["a.jsonld", "--output", "b.ttl"],
        &["--check", "b.ttl", "--output", "a.jsonld"],
    ] {
        let ran = folder.run(arguments, "").await;
        assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    }
    let made = Graph::read(&folder.read("b.ttl").await).await;
    let source = Graph::read(SHOP).await;
    assert_eq!(made.fingerprint(), source.fingerprint());
}

#[tokio::test]
async fn an_empty_document_and_standard_input() {
    let folder = repository(&[("a.ttl", "")]).await;
    let from = ["--syntax", "turtle", "--to", "json-ld"];
    let empty = folder.run(&from, "").await;
    assert_eq!((empty.code, empty.errors.as_str()), (0, ""));
    let same = folder.run(&["a.ttl", "--output", "a.json"], "").await;
    assert_eq!(same.code, 0, "{same:?}");
    // A `.json` file needs a keyword.
    assert_eq!(folder.read("a.json").await, empty.output);
    assert_eq!(
        folder.run(&["--check", "a.json"], "").await.code,
        0
    );
    let back = ["--syntax", "json-ld", "--to", "n-quads"];
    let back = folder.run(&back, &empty.output).await;
    assert_eq!((back.code, back.output.as_str()), (0, ""));
}

#[tokio::test]
async fn graphs_stand_beside_the_nodes() {
    let text = format!(
        "{PREFIX}_:n ex:p 1 .\nex:g {{ ex:a ex:p _:n . ex:b ex:p 2 }}\n_:h {{ \
         ex:a ex:p 3 }}\nex:z ex:p _:h .\n"
    );
    let expected = r#"{
  "@context": {
    "ex": "http://e.x/"
  },
  "@graph": [
    {
      "@id": "ex:g",
      "@graph": [
        {
          "@id": "ex:a",
          "ex:p": { "@id": "_:ce727ab0beebe497d" }
        },
        {
          "@id": "ex:b",
          "ex:p": 2
        }
      ]
    },
"#;
    let ran = json(&text, &[]).await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
    assert!(ran.output.starts_with(expected), "{}", ran.output);
    let files = [("a.trig", text.as_str()), ("b.jsonld", &ran.output)];
    let folder = repository(&files).await;
    for (from, to) in [("a.trig", "a.nq"), ("b.jsonld", "b.nq")] {
        assert_eq!(folder.run(&[from, "-o", to], "").await.code, 0);
    }
    assert_eq!(
        folder.read("a.nq").await,
        folder.read("b.nq").await
    );
}

/// Nothing gets lost on the way to JSON-LD and back, and what cannot go there
/// is what cannot go to N-Quads, and triple terms.
#[tokio::test]
async fn every_dataset_comes_back() {
    let formatter = Canonical::new();
    let (trig, quads, json) = (Syntax::TriG, Syntax::NQuads, Syntax::JsonLd);
    let (mut same, mut empty, mut terms) = (0, 0, 0);
    for seed in 0..300 {
        let (source, _) = dataset(&mut Random::new(seed));
        let source = formatter.without_comments(&source, trig).await;
        let direct = formatter.convert(&source, trig, quads).await;
        let made = match formatter.convert(&source, trig, json).await {
            Ok(made) => made,
            Err(FormatError::EmptyGraph { graph, syntax }) => {
                assert_eq!(syntax, json);
                let Err(FormatError::EmptyGraph { graph: other, .. }) = direct
                else {
                    panic!("{seed}: {source}");
                };
                assert_eq!(graph, other, "{seed}: {source}");
                empty += 1;
                continue;
            },
            Err(FormatError::JsonLd(error)) => {
                assert!(
                    error.to_string().contains("triple term"),
                    "{error}"
                );
                assert!(source.contains("<<"), "{seed}: {source}");
                terms += 1;
                continue;
            },
            Err(error) => panic!("{seed}: {error}\n{source}"),
        };
        let back = formatter.convert(&made, json, quads).await.unwrap();
        assert_eq!(back, direct.unwrap(), "{seed}: {source}\n{made}");
        same += 1;
    }
    assert!(
        same > 50 && empty > 10 && terms > 10,
        "{same} {empty} {terms}"
    );
}

#[tokio::test]
async fn what_json_ld_cannot_say_is_refused() {
    let cases = [
        (
            "ex:a ex:p <<( ex:b ex:q 1 )>> .\n",
            "JSON-LD 1.1 cannot write a triple term, here as a value of \
             <http://e.x/p>",
        ),
        (
            "ex:g { }\n",
            "the graph <http://e.x/g> has no statements, and JSON-LD cannot \
             say that a graph is empty",
        ),
    ];
    for (text, message) in cases {
        let ran = json(&format!("{PREFIX}{text}"), &[]).await;
        assert_eq!(ran.code, 4, "{ran:?}");
        assert_eq!(ran.errors, format!("a.trig: error: {message}\n"));
    }
}

#[tokio::test]
async fn comments_are_left_out_with_one_warning() {
    let text = format!(
        "{PREFIX}# Discontinued in 2025, but people still ask for it.\nex:a \
         ex:p 1 ; # one\n    # two\n    ex:q 2 .\n"
    );
    let warned = |line, words| {
        format!(
            "a.trig:{line}: warning: {words} left out, because JSON-LD has no \
             comments\n"
        )
    };
    let kept = json(&text, &["--keep-comments"]).await;
    assert_eq!(
        (kept.code, kept.errors),
        (0, warned(3, "3 comments are"))
    );
    assert!(!kept.output.contains("Discontinued"));
    let noted = json(&text, &[]).await;
    assert_eq!(noted.code, 0);
    assert!(
        noted.errors.starts_with(&warned(4, "2 comments are")),
        "{}",
        noted.errors
    );
    assert!(noted.output.contains("\"skos:editorialNote\": \"Disc"));
    let removed = json(&text, &["--remove-comments"]).await;
    assert_eq!((removed.code, removed.errors.as_str()), (0, ""));
    assert_eq!(removed.output, kept.output);
}

/// The comments are nowhere else then.
#[tokio::test]
async fn comments_are_not_lost_by_replacing_their_file() {
    let text = "# one\n<urn:a> <http://e.x/b> 1 .\n";
    let folder = repository(&[("a.ttl", text)]).await;
    let arguments = ["a.ttl", "--to", "json-ld", "--output", "a.ttl"];
    let refused = folder.run(&arguments, "").await;
    assert_eq!(refused.code, 4, "{refused:?}");
    let expected = "a.ttl:1:1: error: this comment would be lost, because \
                    JSON-LD has no comments, and this file would be replaced;";
    assert!(
        refused.errors.starts_with(expected),
        "{refused:?}"
    );
    assert_eq!(folder.read("a.ttl").await, text);
}

/// The content of an `.owl` file tells its format, for a conversion too.
#[tokio::test]
async fn an_owl_file_becomes_what_its_content_would() {
    let folder = repository(&[("a.ttl", SHOP)]).await;
    let to_xml = ["a.ttl", "--output", "a.rdf"];
    assert_eq!(folder.run(&to_xml, "").await.code, 0);
    let xml = folder.read("a.rdf").await;
    for (name, text) in [("a.ttl", SHOP), ("a.rdf", xml.as_str())] {
        folder.write("a.owl", text).await;
        let mut made = Vec::new();
        for (source, output) in [(name, "b.jsonld"), ("a.owl", "c.jsonld")] {
            let ran = folder.run(&[source, "--output", output], "").await;
            assert_eq!((ran.code, ran.errors.as_str()), (0, ""), "{name}");
            made.push(folder.read(output).await);
        }
        assert_eq!(made[0], made[1], "{name}");
        assert!(made[0].contains(":Product\",\n"), "{name}");
    }
}

/// Its axioms are more than a graph.
#[tokio::test]
async fn owl_functional_syntax_is_refused_both_ways() {
    let node = "{\"@id\": \"urn:a\", \"http://e.x/b\": 1}";
    let files = [("a.ofn", "Ontology()\n"), ("b.jsonld", node)];
    let folder = repository(&files).await;
    for (from, to) in [("a.ofn", "new.jsonld"), ("b.jsonld", "new.ofn")] {
        let ran = folder.run(&[from, "--output", to], "").await;
        assert_eq!(ran.code, 2, "{ran:?}");
        assert!(ran.errors.contains("cannot convert"), "{ran:?}");
        assert!(!folder.path(to).exists());
    }
}

/// JSON-LD that stays JSON-LD keeps its shape, which is no canonical form.
#[tokio::test]
async fn the_library_formats_no_json_ld_as_json_ld() {
    let syntaxes = (Syntax::JsonLd, Syntax::JsonLd);
    let refused = Canonical::new().refusal(syntaxes, None).await;
    assert!(matches!(
        refused,
        Some(FormatError::KeepsShape(Syntax::JsonLd))
    ));
}
