//! The prefixes of a document in the functional syntax of OWL.

mod common;

use common::{Folder, Ran};

async fn repository(namespaces: &str, text: &str) -> Folder {
    let folder = Folder::new().await;
    folder.write(".git", "").await;
    if !namespaces.is_empty() {
        folder.write(".namespaces", namespaces).await;
    }
    folder.write("a.ofn", text).await;
    folder
}

/// Format `text` with these `.namespaces`, and check that a second run changes
/// and says nothing. Returns the new document and what was reported.
async fn formatted(
    (namespaces, text): (&str, &str),
    options: &[&str],
) -> (String, String) {
    let folder = repository(namespaces, text).await;
    let arguments = [options, &["a.ofn"]].concat();
    let ran = folder.run(&arguments, "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let output = folder.read("a.ofn").await;
    let again = folder.run(&arguments, "").await;
    let nothing = Ran {
        code:   0,
        output: String::new(),
        errors: String::new(),
    };
    assert_eq!(again, nothing);
    assert_eq!(folder.read("a.ofn").await, output);
    (output, ran.errors)
}

#[tokio::test]
async fn a_prefix_comes_from_the_first_source_that_has_one() {
    let text = "Prefix(own:=<http://own.x/>)\nPrefix(no:=<http://no.x/>)\n\
        Ontology(<http://o.x/o>\nSubClassOf(own:A <http://project.x/B>)\n\
        SubClassOf(own:A <http://www.w3.org/2004/02/skos/core#Concept>)\n\
        SubClassOf(own:A <http://new.x/stock/C>)\n)\n";
    let project = "project http://project.x/\nmine http://own.x/\n";
    let (output, errors) = formatted((project, text), &[]).await;
    assert_eq!(
        output,
        "Prefix(own:=<http://own.x/>)\nPrefix(project:=<http://project.x/>)\n\
         Prefix(skos:=<http://www.w3.org/2004/02/skos/core#>)\n\
         Prefix(stock:=<http://new.x/stock/>)\n\nOntology(<http://o.x/o>\n\n\
         SubClassOf(own:A stock:C)\nSubClassOf(own:A project:B)\n\
         SubClassOf(own:A skos:Concept)\n)\n"
    );
    assert_eq!(
        errors,
        "a.ofn: warning: no prefix is declared for <http://new.x/stock/>; it \
         gets 'stock:'\n"
    );
}

#[tokio::test]
async fn a_project_can_override_the_prefixes_of_the_file() {
    let text = "Prefix(s:=<http://shop.x/>) # ours\n# the pets\n\
        Prefix(ex:=<http://pets.x/terms#>)\n\
        Ontology(<http://o.x/o>\nSubClassOf(s:A ex:B)\n)\n";
    let project = "shop http://shop.x/\nex http://ex.x/#\n";
    let (output, errors) =
        formatted((project, text), &["--override-prefixes"]).await;
    assert_eq!(
        output,
        "# the pets\nPrefix(pets:=<http://pets.x/terms#>)\n\
         Prefix(shop:=<http://shop.x/>) # ours\n\nOntology(<http://o.x/o>\n\n\
         SubClassOf(shop:A pets:B)\n)\n"
    );
    assert_eq!(
        errors,
        "a.ofn: note: 's:' becomes 'shop:' for <http://shop.x/>\na.ofn: \
         warning: prefix 'ex:' stays with <http://ex.x/#> (the nearest \
         project table); <http://pets.x/terms#> (the document) gets \
         'pets:'\na.ofn: warning: no prefix is declared for \
         <http://pets.x/terms#>; it gets 'pets:'\n"
    );
}

/// The value of an annotation is a link, and so is the ontology where an
/// annotation is about it.
#[tokio::test]
async fn a_link_gets_a_prefix_only_if_one_is_declared() {
    let axioms = "\n\nAnnotationAssertion(rdfs:seeAlso ex:A \
                  PAGE)\nAnnotationAssertion(rdfs:comment ONTOLOGY \
                  \"about\")\n)\n";
    let document = |prefixes: &str, page: &str, ontology: &str| {
        let axioms = axioms.replace("PAGE", page).replace("ONTOLOGY", ontology);
        format!(
            "Prefix(ex:=<http://e.x/>)\n{prefixes}\nOntology(<http://o.x/o>\
             {axioms}"
        )
    };
    let whole = document("", "<http://page.x/p>", "<http://o.x/o>");
    let (output, errors) = formatted(("", &whole), &[]).await;
    assert_eq!(errors, "");
    assert!(!output.contains("Prefix(o:"), "{output}");
    assert!(output.contains("<http://page.x/p>"), "{output}");

    let project = "o http://o.x/\npage http://page.x/\n";
    let (output, errors) = formatted((project, &whole), &[]).await;
    assert_eq!(errors, "");
    let prefixes = "Prefix(o:=<http://o.x/>)\nPrefix(page:=<http://page.x/>)\n";
    assert!(output.contains(prefixes), "{output}");
    assert!(
        output.contains("rdfs:seeAlso ex:A page:p"),
        "{output}"
    );
    assert!(output.contains("rdfs:comment o:o"), "{output}");
}

/// What a person wrote stays, also when the prefix goes away. If a namespace
/// has two prefixes, one stays.
#[tokio::test]
async fn the_comments_of_a_prefix_that_goes_away_stay() {
    let text = "# top\nPrefix(no:=<http://no.x/>) # not used\n\
        Prefix(b:=<http://e.x/>) # the second\n\
        Prefix(a:=<http://e.x/>) # the first\n\
        Ontology(<http://o.x/o>\nSubClassOf(b:A a:B)\n)\n";
    let (output, errors) = formatted(("", text), &[]).await;
    assert_eq!(errors, "");
    assert_eq!(output.matches("Prefix(").count(), 1, "{output}");
    assert!(output.contains("SubClassOf(a:A a:B)"), "{output}");
    for comment in
        ["# top\n", "# not used\n", "# the second\n", "# the first\n"]
    {
        assert_eq!(output.matches(comment).count(), 1, "{output}");
    }
}

/// OWL 2 gives four prefixes their namespace. A table that says something else
/// about one of them does not count, and neither does another prefix for one
/// of these namespaces.
#[tokio::test]
async fn the_prefixes_of_owl_are_not_declared() {
    let text = "Prefix(xs:=<http://www.w3.org/2001/XMLSchema#>)\n\
        Prefix(ex:=<http://e.x/>)\nOntology(<http://o.x/o>\n\
        DataPropertyRange(ex:p xs:date)\nSubClassOf(ex:A <http://my.x/owl#B>)\n\
        )\n";
    let project =
        "owl http://my.x/owl#\nxs http://www.w3.org/2001/XMLSchema#\n";
    let options = ["--override-prefixes"];
    let (output, _) = formatted((project, text), &options).await;
    assert!(!output.contains("Prefix(owl:"), "{output}");
    assert!(!output.contains("Prefix(xs:"), "{output}");
    assert!(
        output.contains("DataPropertyRange(ex:p xsd:date)"),
        "{output}"
    );
    assert!(
        !output.contains("<http://my.x/owl#B>"),
        "{output}"
    );
}

/// This syntax has no codes in names. A name that needs one is written in
/// full, and its namespace gets no prefix.
#[tokio::test]
async fn a_name_that_cannot_have_a_prefix_stays_whole() {
    let text = "Prefix(ex:=<http://e.x/>)\n\nOntology(<http://o.x/o>\n\n\
        SubClassOf(ex:A <http://long.x/a%20b>)\n\
        SubClassOf(ex:A <http://long.x/a:b>)\n)\n";
    let (output, errors) = formatted(("", text), &[]).await;
    assert_eq!((output.as_str(), errors.as_str()), (text, ""));
}

/// Dublin Core has two namespaces, and `dc` is the well-known prefix of the
/// older one. BFO uses it for the other one, and declares a prefix for each.
#[tokio::test]
async fn a_file_that_declares_all_its_prefixes_is_in_order() {
    let text = "Prefix(dc:=<http://purl.org/dc/terms/>)\n\
        Prefix(ex:=<http://e.x/>)\n\
        Prefix(dc11:=<http://purl.org/dc/elements/1.1/>)\n\n\
        Ontology(<http://o.x/o>\n\n\
        AnnotationAssertion(dc:title ex:A \"A\")\n\
        AnnotationAssertion(dc11:title ex:A \"A\")\n)\n";
    let (output, errors) = formatted(("", text), &[]).await;
    assert_eq!(errors, "");
    for prefix in ["Prefix(dc:=", "Prefix(dc11:=", "Prefix(ex:="] {
        assert!(output.contains(prefix), "{output}");
    }
}

#[tokio::test]
async fn two_namespaces_that_are_almost_equal_are_reported() {
    let text = "Prefix(a:=<http://e.x/terms#>)\nPrefix(b:=<https://e.x/terms#>)\
        \n\nOntology(<http://o.x/o>\n\nSubClassOf(a:A b:B)\n)\n";
    let folder = repository("", text).await;
    let ran = folder.run(&["--check", "a.ofn"], "").await;
    assert_eq!((ran.code, ran.output.as_str()), (1, ""));
    assert!(
        ran.errors.contains("http or https"),
        "{}",
        ran.errors
    );
}

/// `graphfmt namespaces` reads these files too, whatever their name.
#[tokio::test]
async fn the_survey_finds_their_namespaces() {
    let text = "Prefix(shop:=<http://shop.x/>)\nPrefix(no:=<http://no.x/>)\n\
        Ontology(<http://o.x/o>\nImport(<http://i.x/i>)\n\
        SubClassOf(shop:A <http://pets.x/terms/B>)\n\
        AnnotationAssertion(rdfs:seeAlso shop:A <http://page.x/p>)\n)\n";
    let folder = repository("old http://old.x/\n", text).await;
    let ran = folder.run(&["namespaces", "--prune"], "").await;
    assert_eq!(ran.code, 0, "{}", ran.errors);
    let table = folder.read(".namespaces").await;
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines, [
        "pets http://pets.x/terms/",
        "shop http://shop.x/"
    ]);
    folder.write("b.owl", text).await;
    let ran = folder.run(&["namespaces", "--prune", "--check"], "").await;
    assert_eq!((ran.code, ran.errors.as_str()), (0, ""));
}
