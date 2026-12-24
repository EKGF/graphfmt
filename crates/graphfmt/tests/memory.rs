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

#[tokio::test(flavor = "multi_thread")]
#[ignore = "takes minutes, and needs a release build"]
async fn a_large_document_is_sorted_on_disk() {
    let folder = Folder::new().await;
    let path = folder.write("large.rdf", &document()).await;
    let mut child = Command::new(env!("CARGO_BIN_EXE_graphfmt"))
        .args(["--fibo"])
        .arg(&path)
        .stdin(Stdio::null())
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
    println!("peak resident memory: {} MiB", peak / 1024);
    assert!(status.success());
    assert!(peak < CEILING_KIB, "{peak} KiB");
    assert_eq!(folder.names().await, ["large.rdf"]);
}
