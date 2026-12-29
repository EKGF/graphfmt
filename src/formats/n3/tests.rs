//! The proof finds a wrong code, however it came into the new text.

use {
    super::{
        header::Header,
        proof::Proof,
        renames::Renames,
        split::Split,
        survey::Survey,
        value::Value,
    },
    crate::{FormatBudget, FormatError},
};

/// Whether the proof takes `after` for the new form of `before`.
async fn is_proven(before: &str, after: &str) -> bool {
    let budget = FormatBudget::default();
    let names = Renames::default();
    let split = |text, moves| Split::new(text, &budget, &names, true, moves);
    let survey = Survey::new(budget.name_bytes());
    let mut first = split(before.as_bytes(), true).with_survey(survey);
    while first.next().await.unwrap().is_some() {}
    let (mut header, _) = first.finish();
    let moves = !header.is_empty();
    if !moves {
        header = Header::new(0);
    }
    let proof = Proof::new(
        split(before.as_bytes(), moves),
        split(after.as_bytes(), moves),
    );
    match proof.check(&header).await {
        Ok(()) => true,
        Err(FormatError::Changed { .. }) => false,
        Err(error) => panic!("{error}"),
    }
}

#[tokio::test]
async fn a_code_says_the_same_as_its_character() {
    for (before, after) in [
        (
            "<a> <b> \"x\u{200B}\" .",
            "<a> <b> \"x\\u200B\" .",
        ),
        (
            "<a> <b> \"x\u{200B}\" .",
            "<a> <b> \"x\\U0000200b\" .",
        ),
        ("<a> <b> '\u{8}\u{C}' .", "<a> <b> '\\b\\f' ."),
        ("<a> <b> <c\u{2060}> .", "<a> <b> <c\\u2060> ."),
        (
            "@prefix p: <urn:\u{200B}> . p:a <b> 1 .",
            "@prefix p: <urn:\\u200B> . p:a <b> 1 .",
        ),
        // In a formula it is no declaration of the document.
        (
            "<a> <b> { @base <urn:\u{200B}> . } .",
            "<a> <b> { @base <urn:\\u200B> . } .",
        ),
    ] {
        assert!(is_proven(before, before).await, "{before}");
        assert!(is_proven(before, after).await, "{after}");
    }
}

#[tokio::test]
async fn a_difference_in_a_value_is_found() {
    for (before, others) in [
        ("<a> <b> \"x\u{200B}y\" .", vec![
            // Another character, none, two, and one in another place.
            "<a> <b> \"x\\u200Cy\" .",
            "<a> <b> \"xy\" .",
            "<a> <b> \"x\\u200B\\u200By\" .",
            "<a> <b> \"xy\\u200B\" .",
            // No code, but a backslash and letters.
            "<a> <b> \"x\\\\u200By\" .",
            // Other quotes.
            "<a> <b> 'x\\u200By' .",
            // An IRI instead of a string.
            "<a> <b> <x\\u200By> .",
        ]),
        ("<a> <b> <c\u{200B}> .", vec![
            "<a> <b> <c\\u2060> .",
            "<a> <b> <c> .",
            "<a> <b> \"c\\u200B\" .",
        ]),
        ("<a> <b> \"x\" .", vec!["<a> <b> \"x\\u200B\" ."]),
        ("<a> <b> \"\\n\" .", vec!["<a> <b> \"\\u000A\" ."]),
        // Only strings and IRIs can have codes.
        ("<a> <b> 1 . # x\u{200B}", vec![
            "<a> <b> 1 . # x\\u200B",
        ]),
        ("@prefix p: <urn:\u{200B}> . <a> <b> 1 .", vec![
            "@prefix p: <urn:\\u2060> . <a> <b> 1 .",
            "@prefix p: <urn:> . <a> <b> 1 .",
        ]),
        (
            "@base <http://e.x/\u{200B}/> . <a> <b> 1 .",
            vec!["@base <http://e.x/\\u2060/> . <a> <b> 1 ."],
        ),
    ] {
        for after in others {
            assert!(
                !is_proven(before, after).await,
                "{before} {after}"
            );
        }
    }
}

#[test]
fn only_whole_codes_are_decoded() {
    for (text, decoded) in [
        ("\"\\u200B\\U0001F600\"", "\"\u{200B}\u{1F600}\""),
        ("\"\\\\u200B\"", "\"\\\\u200B\""),
        ("\"\\u200\"", "\"\\u200\""),
        ("\"\\u+200\"", "\"\\u+200\""),
        ("\"\\uD800\"", "\"\\uD800\""),
        ("\"\\u20é\"", "\"\\u20é\""),
        ("\\", "\\"),
    ] {
        assert_eq!(Value::new(text).decoded(), decoded);
    }
}
