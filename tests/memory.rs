//! The memory of the command does not grow with the document.
#![cfg(unix)]

mod common;

use {
    common::{Folder, random::Random},
    std::{fmt::Write as _, process::Stdio, time::Duration},
    tokio::process::Command,
};

/// The sorts may take 256 MiB. The process also holds what the allocator has
/// not returned, the buffers of the merges and one subject.
const CEILING_KIB: u64 = 1536 * 1024;
const SUBJECTS: usize = 300_000;

fn document() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "<rdf:RDF \
         xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\" \
         xmlns:rdfs=\"http://www.w3.org/2000/01/rdf-schema#\" \
         xmlns:x=\"http://e.x/\">\n",
    );
    for id in ids {
        writeln!(
            text,
            "<rdfs:Class rdf:about=\"http://e.x/c{id}\">\
             <rdfs:label>class number {id}</rdfs:label>\
             <rdfs:subClassOf rdf:resource=\"http://e.x/c{}\"/>\
             <x:p rdf:parseType=\"Resource\"><x:q>{}</x:q>\
             <x:r rdf:parseType=\"Resource\"><x:q>{id}</x:q></x:r></x:p>\
             </rdfs:Class>",
            id / 2,
            id % 50,
        )
        .unwrap();
    }
    text.push_str("</rdf:RDF>\n");
    text
}

/// The same kind of document in Turtle, with links to as many namespaces as
/// there are subjects, and three comments for each.
fn turtle() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "@prefix rdfs: <http://www.w3.org/2000/01/rdf-schema#> .\n\
         @prefix x: <http://e.x/> .\n",
    );
    for id in ids {
        writeln!(
            text,
            "# about number {id}\n\
             x:c{id} a rdfs:Class ; # a class\n rdfs:label \"class number {id}\" ;\n\
             rdfs:subClassOf x:c{} ; rdfs:seeAlso <http://l.x/{id}/doc> ;\n\
             x:p [ x:q {} ; x:r [ x:q {id} ] ] ; x:s _:s{} .\n\
             _:s{} x:t {id} .\n# {id}\n\n",
            id / 2,
            id % 50,
            id / 3,
            id / 3,
        )
        .unwrap();
    }
    text
}

/// An ontology with as many classes, and an individual without a name for each.
fn functional() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "Prefix(rdfs:=<http://www.w3.org/2000/01/rdf-schema#>)\n\
         Prefix(x:=<http://e.x/>)\nOntology(<http://e.x/o>\n",
    );
    for id in ids {
        writeln!(
            text,
            "# about number {id}\nAnnotationAssertion(rdfs:label x:c{id} \
             \"class number {id}\")\nSubClassOf(x:c{id} ObjectUnionOf(x:c{} \
             x:c{})) # a class\nClassAssertion(x:c{id} \
             _:s{id})\nObjectPropertyAssertion(x:p _:s{id} \
             _:s{})\nDeclaration(Class(x:c{id}))",
            id / 2,
            id / 3,
            id / 7 * 7,
        )
        .unwrap();
    }
    text.push_str(")\n");
    text
}

/// The same in OWL/XML.
fn owl_xml() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "<Ontology xmlns=\"http://www.w3.org/2002/07/owl#\" \
         xml:base=\"http://e.x/o\" ontologyIRI=\"http://e.x/o\">\n",
    );
    for id in ids {
        writeln!(
            text,
            "<!-- about number {id} --><AnnotationAssertion>\
             <AnnotationProperty \
             IRI=\"http://www.w3.org/2000/01/rdf-schema#label\"/>\
             <IRI>#c{id}</IRI><Literal>class number {id}</Literal>\
             </AnnotationAssertion>\n<SubClassOf><Class IRI=\"#c{id}\"/>\
             <ObjectUnionOf><Class IRI=\"#c{}\"/><Class IRI=\"#c{}\"/>\
             </ObjectUnionOf></SubClassOf> <!-- a class -->\n\
             <ClassAssertion><Class IRI=\"#c{id}\"/><AnonymousIndividual \
             nodeID=\"s{id}\"/></ClassAssertion>\n\
             <ObjectPropertyAssertion><ObjectProperty IRI=\"#p\"/>\
             <AnonymousIndividual nodeID=\"s{id}\"/><AnonymousIndividual \
             nodeID=\"s{}\"/></ObjectPropertyAssertion>\n<Declaration>\
             <Class IRI=\"#c{id}\"/></Declaration>",
            id / 2,
            id / 3,
            id / 7 * 7,
        )
        .unwrap();
    }
    text.push_str("</Ontology>\n");
    text
}

/// The same in Manchester syntax.
fn manchester() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "Prefix: x: <http://e.x/>\nOntology: <http://e.x/o>\nObjectProperty: \
         x:p\n",
    );
    for id in ids {
        writeln!(
            text,
            "# about number {id}\nClass: x:c{id}\n    Annotations: rdfs:label \
             \"class number {id}\"\n    SubClassOf: x:c{} or x:c{} # a \
             class\nIndividual: _:s{id}\n    Types: x:c{id}\n    Facts: x:p \
             _:s{}",
            id / 2,
            id / 3,
            id / 7 * 7,
        )
        .unwrap();
    }
    text
}

/// The same in OWL/JSON, with a line for each axiom.
fn owl_json() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from(
        "{\"owlJson\":\"1\",\"prefixes\":{\"x\":\"http://e.x/\"},\
         \"ontology\":\"<http://e.x/o>\"}\n",
    );
    for id in ids {
        writeln!(
            text,
            "{{\"AnnotationAssertion\":[\"rdfs:label\",\"x:c{id}\",{{\"\
             Literal\":[\"class number \
             {id}\"]}}]}}\n{{\"SubClassOf\":[\"x:c{id}\",{{\"ObjectUnionOf\":\
             [\"x:c{}\",\"x:c{}\"]}}]}}\n{{\"ClassAssertion\":[\"x:c{id}\",\"\
             _:s{id}\"]}}\n{{\"ObjectPropertyAssertion\":[\"x:p\",\"_:s{id}\",\
             \"_:s{}\"]}}\n{{\"Class\":\"x:c{id}\"}}",
            id / 2,
            id / 3,
            id / 7 * 7,
        )
        .unwrap();
    }
    text
}

async fn resident_kib(id: u32) -> Option<u64> {
    let id = id.to_string();
    let output = Command::new("ps")
        .args(["-o", "rss=", "-p", &id])
        .output()
        .await;
    String::from_utf8(output.unwrap().stdout)
        .unwrap()
        .trim()
        .parse()
        .ok()
}

/// Format `document` in place, and return the largest memory in KiB.
async fn peak(name: &str, document: &str, arguments: &[&str]) -> u64 {
    let folder = Folder::new().await;
    let peak = peak_in(&folder, name, document, arguments).await;
    assert_eq!(folder.names().await, [name]);
    peak
}

async fn peak_in(
    folder: &Folder,
    name: &str,
    document: &str,
    arguments: &[&str],
) -> u64 {
    let path = folder.write(name, document).await;
    let mut child = Command::new(env!("CARGO_BIN_EXE_graphfmt"))
        .args(arguments)
        .arg(&path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .spawn()
        .unwrap();
    let id = child.id().unwrap();
    let mut peak = 0;
    let status = loop {
        peak = peak.max(resident_kib(id).await.unwrap_or(0));
        let wait = Duration::from_millis(50);
        if let Ok(status) = tokio::time::timeout(wait, child.wait()).await {
            break status.unwrap();
        }
    };
    println!(
        "{name}: peak resident memory: {} MiB",
        peak / 1024
    );
    assert!(status.success());
    peak
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_document_is_sorted_on_disk() {
    let peak = peak("large.rdf", &document(), &["--fibo"]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_document_in_form_1_is_sorted_on_disk() {
    let peak = peak("large.rdf", &document(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_turtle_document_is_sorted_on_disk() {
    let peak = peak("large.ttl", &turtle(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_ontology_is_sorted_on_disk() {
    let peak = peak("large.ofn", &functional(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_ontology_in_xml_is_sorted_on_disk() {
    let peak = peak("large.owx", &owl_xml(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_ontology_in_frames_is_sorted_on_disk() {
    let peak = peak("large.omn", &manchester(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_ontology_in_json_is_sorted_on_disk() {
    let peak = peak("large.owjl", &owl_json(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// Notation3 keeps the order of the author, so nothing is sorted. The document
/// has one statement with many others in it.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_notation3_document_is_streamed() {
    const CEILING_KIB: u64 = 64 * 1024;
    let mut text = String::from("@prefix : <http://e.x/> .\n:a :says {\n");
    for id in 0..4 * SUBJECTS {
        writeln!(
            text,
            "# about number {id}\n{{ ?x :parent :p{id} . ?x a :Person }} => \
             {{ :p{id} :child ?x }}.\n:p{id} a :Person ; :age {id} ; :knows ( \
             :p1 [ :likes {id} ] ) .",
        )
        .unwrap();
    }
    text.push_str("} .\n");
    let peak = peak("large.n3", &text, &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// The same statements in many named graphs. Three graphs share each node.
fn trig() -> String {
    let turtle = turtle();
    let (head, body) = turtle.split_once("# about").unwrap();
    let mut text = head.to_owned();
    for (at, part) in body.split("# about").enumerate() {
        let graph = at % 1000;
        writeln!(
            text,
            "# graph {at}\nGRAPH x:g{graph} {{\n# about{part}}}\n"
        )
        .unwrap();
    }
    text
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_dataset_is_sorted_on_disk() {
    let peak = peak("large.trig", &trig(), &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// No subject comes between the graphs, so the text has to go to disk after
/// each graph too. The long names make much text of few graphs.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn many_empty_graphs_are_not_kept_in_memory() {
    const CEILING_KIB: u64 = 512 * 1024;
    let long = "long".repeat(500);
    let mut text = String::new();
    for id in 0..SUBJECTS {
        writeln!(text, "<http://e.x/{long}/{id}/> {{}}").unwrap();
    }
    let peak = peak("graphs.trig", &text, &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// The same statements in N-Quads, in a thousand graphs, with a comment on
/// each subject. Every blank node needs a label.
fn quads() -> String {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::new();
    for id in ids {
        let (one, graph) = (format!("<http://e.x/c{id}>"), id % 1000);
        let graph = format!("<http://e.x/g{graph}> .");
        let half = id / 2;
        writeln!(
            text,
            "# about number {id}\n\
             {one} <http://e.x/label> \"class number {id}\" {graph}\n\
             {one} <http://e.x/below> <http://e.x/c{half}> {graph} # below\n\
             {one} <http://e.x/see> <http://l.x/{id}/doc> {graph}\n\
             {one} <http://e.x/p> _:a{id} {graph}\n\
             _:a{id} <http://e.x/q> \"{}\" {graph}\n\
             _:a{id} <http://e.x/r> _:b{id} {graph}\n\
             _:b{id} <http://e.x/q> \"{id}\" {graph}\n\
             {one} <http://e.x/s> _:s{} {graph}\n\
             _:s{} <http://e.x/t> \"{id}\" .",
            id % 50,
            id / 3,
            id / 3,
        )
        .unwrap();
    }
    text
}

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn many_lines_are_sorted_on_disk() {
    let quads = quads();
    let peak_of_quads = peak("large.nq", &quads, &[]).await;
    assert!(peak_of_quads < CEILING_KIB, "{peak_of_quads} KiB");
    let to = ["--to", "trig", "--output", "-"];
    let peak = peak("large.nq", &quads, &to).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// The nodes of the graph are in the opposite order, and one of them has more
/// members than fit in memory, so two sorts work at the same time.
///
/// Measured on Linux for such documents of 200 to 1550 MB: about 130 MiB while
/// one sort takes its rows, 160 to 206 MiB with the second one, and no more
/// while the text is written and compared. macOS keeps more of the memory that
/// was freed: 370 MiB for the document here.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_json_ld_graph_is_sorted_on_disk() {
    const CEILING_KIB: u64 =
        if cfg!(target_os = "macos") { 384 } else { 256 } * 1024;
    let mut text = String::from("{\"@graph\": [\n");
    for id in (0..4 * SUBJECTS).rev() {
        writeln!(
            text,
            "{{\"name\": \"Number {id}\", \"knows\": [{{\"b\": {id}, \"a\": \
             1}}], \"@id\": \"urn:n:{id:09}\"}},",
        )
        .unwrap();
    }
    text.push_str("{\"@id\": \"urn:n:long\"");
    for id in (0..4 * SUBJECTS).rev() {
        write!(text, ",\n\"urn:p:{id:09}\": {id}").unwrap();
    }
    text.push_str("}], \"@context\": {\"@vocab\": \"urn:v:\"}}");
    let peak = peak("large.jsonld", &text, &[]).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
}

/// The context comes after the graph, so the reader needs help to read the
/// graph in parts.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_json_ld_document_is_converted_on_disk() {
    let mut ids: Vec<_> = (0..SUBJECTS).collect();
    Random::new(1).shuffle(&mut ids);
    let mut text = String::from("{\"@graph\": [{}");
    for id in ids {
        write!(
            text,
            ",\n{{\"@id\": \"x:c{id}\", \"label\": \"class number {id}\", \
             \"up\": {{\"@id\": \"x:c{}\"}}, \"p\": [{{\"q\": {}, \"r\": \
             {{\"q\": {id}}}}}, {{\"@list\": [1, \"x\"]}}]}}",
            id / 2,
            id % 50,
        )
        .unwrap();
    }
    text.push_str(
        "],\n\"@context\": {\"x\": \"http://e.x/\", \"@vocab\": \"x:\"}}\n",
    );
    let folder = Folder::new().await;
    let output = folder.path("large.ttl");
    let output = ["--output", output.to_str().unwrap()];
    let peak = peak_in(&folder, "large.jsonld", &text, &output).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
    let made = folder.read("large.ttl").await;
    assert_eq!(made.matches("x:label").count(), SUBJECTS);
}

/// Everything is written, and then put in the layout.
#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_document_becomes_json_ld_on_disk() {
    let folder = Folder::new().await;
    let output = folder.path("large.jsonld");
    let output = ["--keep-comments", "--output", output.to_str().unwrap()];
    let peak = peak_in(&folder, "large.ttl", &turtle(), &output).await;
    assert!(peak < CEILING_KIB, "{peak} KiB");
    let made = async_fs_io::metadata(&folder.path("large.jsonld")).await;
    let bytes = usize::try_from(made.unwrap().len()).unwrap();
    assert!(bytes > 200 * SUBJECTS, "{bytes}");
}
