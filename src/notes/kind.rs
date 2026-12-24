//! [`CommentKind`] — what a comment is.

use {
    iri_namespace::PrefixLabel,
    iri_rfc3987::Iri,
    rdf_structural_model::DatasetItem,
    rdf_turtle_codec::{RdfVersion, ReadLimits, Syntax, TurtleReader},
    std::{collections::BTreeSet, fmt::Write as _, num::NonZeroUsize},
};

/// What the comments that stand together are, judged by their text alone.
///
/// Only [`Self::Prose`] can become a note. When in doubt it is something else.
/// If two texts are not prose, neither is one after the other, because
/// comments that stay can come together when a document is formatted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CommentKind {
    /// A remark in words.
    Prose,
    /// It has a ruler, such as `-----` or `### Orders`, or it introduces
    /// several things: a line ends with a colon or starts with "These".
    Heading,
    /// A licence or copyright text.
    Licence,
    /// A line for a program, such as `#!/bin/sh` or `vim: ts=4`.
    Tool,
    /// Something in it reads as Turtle, XML or a query.
    Code,
    /// No line has three words. It names something and does not explain it.
    Label,
}

impl CommentKind {
    /// Of what lines of code end with.
    const CODE_ENDS: [char; 3] = [';', '{', '}'];
    /// In lower case. What starts with one is about more than one subject.
    const INTRODUCTIONS: [&str; 5] = [
        "these ",
        "the following",
        "following ",
        "below ",
        "all of these",
    ];
    /// In lower case.
    const LICENCES: [&str; 9] = [
        "all rights reserved",
        "copyright",
        "licence",
        "license",
        "public domain",
        "spdx-",
        "warranty",
        "\u{a9}",
        "(c) ",
    ];
    /// So many of one of these in a row are a ruler.
    const RULER: usize = 3;
    const RULERS: [char; 14] = [
        '/', '%', '#', '-', '=', '*', '_', '~', '+', '\u{2013}', '\u{2014}',
        '\u{2500}', '\u{2501}', '\u{2550}',
    ];
    /// In lower case.
    const TOOLS: [&str; 6] = [
        "-*-",
        "vim:",
        "kate:",
        "local variables:",
        "baseuri:",
        "imports:",
    ];
    /// The fewest words of a remark.
    const WORDS: usize = 3;

    /// The kind of `lines`, given without the mark `#`.
    pub(crate) async fn of(lines: &[&str]) -> Self {
        let has = |marks: &[&str], line: &str| {
            let line = line.to_lowercase();
            marks.iter().any(|mark| line.contains(mark))
        };
        if lines.iter().any(|line| has(&Self::LICENCES, line)) {
            return Self::Licence;
        }
        let is_tool =
            |line: &&str| line.starts_with('!') || has(&Self::TOOLS, line);
        if lines.iter().any(is_tool) {
            return Self::Tool;
        }
        if lines.iter().any(|line| Self::is_ruled(line)) {
            return Self::Heading;
        }
        let is_label =
            |line: &&str| line.split_whitespace().count() < Self::WORDS;
        if lines.iter().any(|line| Self::is_code(line)) ||
            Self::has_statement(lines).await
        {
            Self::Code
        } else if lines.iter().any(|line| Self::is_introduction(line)) {
            Self::Heading
        } else if lines.iter().all(is_label) {
            Self::Label
        } else {
            Self::Prose
        }
    }

    fn is_introduction(line: &str) -> bool {
        let line = line.trim().to_lowercase();
        line.ends_with(':') ||
            Self::INTRODUCTIONS.iter().any(|it| line.starts_with(it))
    }

    fn is_ruled(line: &str) -> bool {
        let mut last = None;
        let mut count = 0;
        // The mark of the comment is a part of a ruler.
        let line = if line.starts_with('#') {
            ["#", line].concat()
        } else {
            line.to_owned()
        };
        line.chars().any(|now| {
            count = if last == Some(now) { count + 1 } else { 1 };
            last = Some(now);
            count >= Self::RULER && Self::RULERS.contains(&now)
        })
    }

    /// Whether a line is a part of a statement, of a query or of XML.
    fn is_code(line: &str) -> bool {
        let line = line.trim();
        let mut words = line.split_whitespace();
        let first = words.next().unwrap_or_default().to_ascii_lowercase();
        let second = words.next().unwrap_or_default();
        let is_directive = match first.as_str() {
            "@prefix" | "prefix" => second.ends_with(':'),
            "@base" | "base" => second.starts_with('<'),
            _ => false,
        };
        is_directive ||
            line.ends_with(Self::CODE_ENDS) ||
            line.match_indices('<')
                .any(|(at, _)| Self::is_tag(&line[at + 1..]))
    }

    /// Whether `text`, after a `<`, goes on as a tag and not as an IRI.
    fn is_tag(text: &str) -> bool {
        let name = text.strip_prefix(['/', '?', '!']).unwrap_or(text);
        let is_name = |it: char| it.is_alphanumeric() || "_-.:".contains(it);
        let rest = name.trim_start_matches(is_name);
        name.starts_with(|it: char| it.is_alphabetic() || it == '_') &&
            !name[..name.len() - rest.len()].ends_with(':') &&
            rest.starts_with([' ', '/', '>']) &&
            text.contains('>')
    }

    /// Whether a statement in Turtle starts on one of the lines.
    async fn has_statement(lines: &[&str]) -> bool {
        let prefixes = Self::prefixes(lines);
        for at in 0..lines.len() {
            let text = lines[at..].join("\n");
            // Without a colon there is no name, and so no property.
            if !lines[at].contains(':') {
                continue;
            }
            // Also one of which the subject is on a line that is no comment.
            let part = [prefixes.as_str(), "<urn:s>\n", &text].concat();
            let whole = [prefixes.as_str(), &text].concat();
            if Self::starts_with_statement(&whole).await ||
                Self::starts_with_statement(&part).await
            {
                return true;
            }
        }
        false
    }

    /// Declarations for everything that looks like a prefix. The prefix may
    /// not be declared any more in the document.
    fn prefixes(lines: &[&str]) -> String {
        let is_part = |it: char| it.is_alphanumeric() || "_-.".contains(it);
        let words = lines.iter().flat_map(|line| line.split_whitespace());
        let labels: BTreeSet<&str> = words
            .filter_map(|word| word.split_once(':'))
            .map(|(before, _)| {
                let start = before.trim_end_matches(is_part).len();
                &before[start..]
            })
            .filter(|label| {
                PrefixLabel::try_new(*label).is_ok_and(|it| it.is_pn_prefix())
            })
            .collect();
        let mut text = String::from("PREFIX : <urn:p:>\n");
        for label in labels.into_iter().filter(|label| !label.is_empty()) {
            let _ = writeln!(text, "PREFIX {label}: <urn:p:{label}:>");
        }
        text
    }

    async fn starts_with_statement(text: &str) -> bool {
        let limits = ReadLimits {
            token_bytes: NonZeroUsize::new(text.len() + 1)
                .unwrap_or(NonZeroUsize::MIN),
            prefixes:    text.len(),
        };
        let base =
            Iri::parse_owned("urn:comment".to_owned()).expect("this is an IRI");
        let mut reader = TurtleReader::new(
            text.as_bytes(),
            Syntax::Turtle,
            RdfVersion::V12,
            base,
            limits,
        );
        loop {
            match reader.next_item().await {
                Ok(Some(DatasetItem::Quad(_))) => return true,
                Ok(Some(_)) => {},
                Ok(None) | Err(_) => return false,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::CommentKind::{
        self,
        Code,
        Heading,
        Label,
        Licence,
        Prose,
        Tool,
    };

    /// Comments with their kinds, without the first `#`.
    const COMMENTS: [(&str, CommentKind); 46] = [
        (" These are false", Heading),
        (" The orders of this year:", Heading),
        (" The following orders were never paid", Heading),
        (
            "\n    ////////////\n    //\n    // All our orders",
            Heading,
        ),
        (" The first order of the year.", Prose),
        (" Paid in cash.\n Never sent.", Prose),
        (
            " See <http://example.com/orders> for more.",
            Prose,
        ),
        (" TODO: ask Ada about the price", Prose),
        (" Note: this is not final", Prose),
        (" a person who buys something", Prose),
        (" 40 euros, or 50 dollars", Prose),
        (" Use ex:Order here, not ex:Sale.", Prose),
        (" well-known -- but not used", Prose),
        (" Prefix the name with the year", Prose),
        (" if a < b and c > d, then skip it", Prose),
        (" Classes", Label),
        (" see #12", Label),
        (" one two\n three four", Label),
        ("", Label),
        (" http://example.com/shop#Order", Label),
        ("-------------------------------", Heading),
        ("##### The orders of 2026 #####", Heading),
        ("## The orders of 2026", Heading),
        (" === The orders of 2026 ===", Heading),
        (
            " \u{2500}\u{2500}\u{2500} The orders of 2026",
            Heading,
        ),
        (" *********\n The orders of 2026", Heading),
        (" Copyright 2026 The Example Shop", Licence),
        (" SPDX-License-Identifier: CC0-1.0", Licence),
        (" Published under a free licence by us", Licence),
        (" \u{a9} 2026 The Example Shop", Licence),
        ("!/usr/bin/env graphfmt --check it", Tool),
        (" -*- mode: turtle; fill-column: 90 -*-", Tool),
        (" vim: set ts=4 sw=4 :", Tool),
        (" baseURI: http://example.com/shop", Tool),
        (" imports: http://example.com/base and more", Tool),
        (" ex:bob a ex:Person .", Code),
        (
            " ex:bob\n    ex:name \"Bob\" ;\n    ex:age 7 .",
            Code,
        ),
        (" not any more:\n ex:bob ex:knows ex:ada .", Code),
        ("    ex:name \"Bob\" , \"Robert\"", Code),
        (" <urn:a> <urn:p> <urn:o> .", Code),
        (" @prefix old: <http://example.com/old#> .", Code),
        (" PREFIX old: <http://example.com/old#>", Code),
        (
            " <schema:color>dark red it is</schema:color>",
            Code,
        ),
        (" <ex:Order rdf:about=\"#a\"/> goes here", Code),
        (
            " SELECT ?order WHERE {\n ?order a ?type\n }",
            Code,
        ),
        (" a owl:Class , ex:Reviewed", Code),
    ];

    async fn kind(text: &str) -> CommentKind {
        let lines: Vec<&str> = text.split('\n').collect();
        CommentKind::of(&lines).await
    }

    #[tokio::test]
    async fn each_comment_has_its_kind() {
        for (text, expected) in COMMENTS {
            assert_eq!(kind(text).await, expected, "{text:?}");
        }
    }

    #[tokio::test]
    async fn two_that_are_not_prose_are_not_prose_together() {
        for (first, one) in COMMENTS {
            for (second, other) in COMMENTS {
                if one != Prose && other != Prose {
                    let text = [first, second].join("\n");
                    assert_ne!(kind(&text).await, Prose, "{text:?}");
                }
            }
        }
    }
}
