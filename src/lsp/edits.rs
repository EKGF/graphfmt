//! [`Edits`] — small edits that turn one text into another.

use {
    super::position::{Cursor, Encoding},
    async_lsp::lsp_types::{Range, TextEdit},
    imara_diff::{Algorithm, Diff, InternedInput},
};

/// The edits that turn the text of a document into another one. They are in
/// the order of the text, and lines that stay are not in them, so an editor
/// keeps its cursor and its folds.
pub(super) struct Edits<'a> {
    before: Lines<'a>,
    after:  Lines<'a>,
    cursor: Cursor<'a>,
    // bounded: by the lines of the two texts.
    done:   Vec<TextEdit>,
}

impl<'a> Edits<'a> {
    /// The edits that turn `before` into `after`.
    pub(super) fn between(
        before: &'a str,
        after: &'a str,
        encoding: Encoding,
    ) -> Vec<TextEdit> {
        if before == after {
            return Vec::new();
        }
        let edits = Self {
            before: Lines::new(before),
            after:  Lines::new(after),
            cursor: Cursor::new(before, encoding),
            done:   Vec::new(),
        };
        edits.collect()
    }

    fn collect(mut self) -> Vec<TextEdit> {
        // Lines that differ only in how they end belong together.
        let mut input = InternedInput::default();
        input.update_before(self.before.contents());
        input.update_after(self.after.contents());
        let mut diff = Diff::compute(Algorithm::Histogram, &input);
        diff.postprocess_lines(&input);
        drop(input);
        let (mut before, mut after) = (0, 0);
        for hunk in diff.hunks() {
            let start = hunk.before.start as usize;
            self.pairs(before, after, start - before);
            let old = start..hunk.before.end as usize;
            let new = hunk.after.start as usize..hunk.after.end as usize;
            (before, after) = (old.end, new.end);
            if old.len() == new.len() {
                self.pairs(old.start, new.start, old.len());
            } else {
                self.replace((old.start, old.end), (new.start, new.end));
            }
        }
        self.pairs(before, after, self.before.count() - before);
        self.done
    }

    /// Replace `count` lines, each by the line in the same place.
    fn pairs(&mut self, before: usize, after: usize, count: usize) {
        for (before, after) in (before..before + count).zip(after..) {
            self.replace((before, before + 1), (after, after + 1));
        }
    }

    /// Replace lines by lines, without what they have in common at the start
    /// and at the end.
    fn replace(&mut self, before: (usize, usize), after: (usize, usize)) {
        let (mut start, mut end) = self.before.bytes(before);
        let (new_start, new_end) = self.after.bytes(after);
        let (text, new) = (self.before.text, self.after.text);
        let (old, new) = (&text[start..end], &new[new_start..new_end]);
        if old == new {
            return;
        }
        let mut prefix = Self::common(old.bytes(), new.bytes());
        while !Self::is_place(text, start + prefix) {
            prefix -= 1;
        }
        let (old, new) = (&old[prefix..], &new[prefix..]);
        start += prefix;
        let mut suffix = Self::common(old.bytes().rev(), new.bytes().rev());
        while !Self::is_place(text, end - suffix) {
            suffix -= 1;
        }
        end -= suffix;
        let new_text = new[..new.len() - suffix].to_owned();
        let start = self.cursor.position(start);
        let range = Range::new(start, self.cursor.position(end));
        self.done.push(TextEdit { range, new_text });
    }

    fn common(
        left: impl Iterator<Item = u8>,
        right: impl Iterator<Item = u8>,
    ) -> usize {
        left.zip(right)
            .take_while(|(left, right)| left == right)
            .count()
    }

    /// Whether the protocol has a position for this offset: it has none within
    /// a character or between `\r` and `\n`.
    fn is_place(text: &str, offset: usize) -> bool {
        text.is_char_boundary(offset) &&
            !(text[..offset].ends_with('\r') &&
                text[offset..].starts_with('\n'))
    }
}

/// A text in lines that end with `\n`.
struct Lines<'a> {
    text:   &'a str,
    // bounded: by the lines of the text.
    starts: Vec<usize>,
}

impl<'a> Lines<'a> {
    fn new(text: &'a str) -> Self {
        let mut starts = vec![0];
        starts.extend(text.split_inclusive('\n').scan(0, |end, line| {
            *end += line.len();
            Some(*end)
        }));
        Self { text, starts }
    }

    fn count(&self) -> usize { self.starts.len() - 1 }

    fn bytes(&self, (start, end): (usize, usize)) -> (usize, usize) {
        (self.starts[start], self.starts[end])
    }

    /// The lines without their ends.
    fn contents(&self) -> impl Iterator<Item = &'a str> + use<'a> {
        self.text
            .split_inclusive('\n')
            .map(|line| line.trim_end_matches(['\n', '\r']))
    }
}

#[cfg(test)]
mod tests {
    use {
        super::{Cursor, Edits, Encoding},
        async_lsp::lsp_types::TextEdit,
    };

    fn apply(text: &str, edits: &[TextEdit], encoding: Encoding) -> String {
        let mut cursor = Cursor::new(text, encoding);
        let (mut result, mut done) = (String::new(), 0);
        for edit in edits {
            let start = cursor.offset(edit.range.start).unwrap();
            let end = cursor.offset(edit.range.end).unwrap();
            assert!(done <= start && start <= end, "{edits:?}");
            result.push_str(&text[done..start]);
            result.push_str(&edit.new_text);
            done = end;
        }
        result + &text[done..]
    }

    fn check(before: &str, after: &str) -> Vec<TextEdit> {
        let edits = Edits::between(before, after, Encoding::Utf16);
        assert_eq!(apply(before, &edits, Encoding::Utf16), after);
        let edits_8 = Edits::between(before, after, Encoding::Utf8);
        assert_eq!(apply(before, &edits_8, Encoding::Utf8), after);
        assert_eq!(edits.len(), edits_8.len());
        edits
    }

    #[test]
    fn edits_leave_out_what_stays() {
        let before = "one\n  two\nthree\nfour\n";
        let edits = check(before, "one\n    two\nthree\nfour\nfive\n");
        let found: Vec<_> = edits
            .iter()
            .map(|edit| (edit.range.start.line, edit.new_text.as_str()))
            .collect();
        assert_eq!(found, [(1, "  "), (4, "five\n")]);
        assert_eq!(check(before, before), []);
    }

    /// Every pair of short texts over an alphabet with all that is special.
    #[test]
    fn edits_give_exactly_the_other_text() {
        let parts = [
            "",
            "a",
            "\n",
            "\r\n",
            "\r",
            "\u{FEFF}",
            "\u{1F600}",
            "\u{1F601}",
            "\u{E9}",
            "\u{EA}",
        ];
        let mut texts = vec![String::new()];
        let mut short = Vec::new();
        for _ in 0..3 {
            short.clone_from(&texts);
            texts = texts
                .iter()
                .flat_map(|text| parts.map(|part| format!("{text}{part}")))
                .collect();
            texts.sort();
            texts.dedup();
        }
        for before in &texts {
            for after in &short {
                let encoding = Encoding::Utf16;
                let edits = Edits::between(before, after, encoding);
                let applied = apply(before, &edits, encoding);
                assert_eq!(applied, *after, "{before:?} {edits:?}");
            }
        }
    }

    #[test]
    fn line_ends_change_in_edits_of_their_own() {
        let edits = check("a\r\nb\r\nc\n\n", "a\nb\nc\n");
        assert_eq!(edits.len(), 3, "{edits:?}");
        check("a\nb", "a\nb\n");
        check("\u{FEFF}a\n", "a\n");
    }
}
