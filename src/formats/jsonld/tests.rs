//! Every way to put a document in order gives the same document.

use {
    super::JsonLdFormatter,
    crate::{FormatBudget, FormatError, ProjectPrefixes, WriterSink},
    serde_json::Value,
    sort_governor::{SorterConfig, SorterHandle, StaticPressure},
    std::{fmt::Write as _, num::NonZeroUsize, sync::Arc},
};

/// Bytes of the log and of the names that may stay in memory. With one byte
/// everything goes through a file and a sort.
const BUDGETS: [(usize, usize); 6] = [
    (1 << 20, 1 << 24),
    (1, 1 << 24),
    (1 << 20, 1),
    (1, 1),
    (300, 700),
    (2000, 5000),
];

async fn format(
    text: &str,
    (log_bytes, name_bytes): (usize, usize),
) -> Result<String, FormatError> {
    let scratch = std::env::temp_dir();
    let sorter = SorterHandle::spawn(
        SorterConfig::from_fd_limit(256),
        64,
        Arc::new(StaticPressure::new(64 * 1024 * 1024, 0)),
        scratch.clone(),
    );
    let name_bytes = NonZeroUsize::new(name_bytes).unwrap();
    let budget = FormatBudget::default().with_name_bytes(name_bytes);
    let formatter =
        JsonLdFormatter::new(sorter, scratch, budget).with_log_bytes(log_bytes);
    let mut sink = WriterSink(Vec::new());
    let project = ProjectPrefixes::default();
    let source = text.as_bytes();
    formatter.format(source, &project, false, &mut sink).await?;
    Ok(String::from_utf8(sink.0).unwrap())
}

/// Makes documents.
struct Maker(u64);

impl Maker {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005) + 1_442_695;
        (self.0 >> 33) % limit
    }

    fn shuffle<T>(&mut self, items: &mut [T]) {
        for at in (1..items.len()).rev() {
            let other = self.below(at as u64 + 1);
            items.swap(at, usize::try_from(other).unwrap());
        }
    }

    /// A value whose objects have their members in any order.
    fn write(&mut self, value: &Value, text: &mut String) {
        match value {
            Value::Object(members) => {
                let mut members: Vec<_> = members.iter().collect();
                self.shuffle(&mut members);
                text.push('{');
                for (at, (name, value)) in members.into_iter().enumerate() {
                    let comma = if at > 0 { "," } else { "" };
                    write!(text, "{comma}{}:", Value::from(name.as_str()))
                        .unwrap();
                    self.write(value, text);
                }
                text.push('}');
            },
            Value::Array(items) => {
                text.push('[');
                for (at, value) in items.iter().enumerate() {
                    if at > 0 {
                        text.push(',');
                    }
                    self.write(value, text);
                }
                text.push(']');
            },
            _ => write!(text, "{value}").unwrap(),
        }
    }

    fn value(&mut self, depth: u64) -> Value {
        match self.below(if depth == 0 { 5 } else { 9 }) {
            0 => Value::Null,
            1 => Value::from(self.below(2) == 0),
            2 => Value::from(self.below(1000)),
            3 | 4 => Value::from("text ".repeat(1 + self.small(9))),
            5 | 6 => {
                (0..self.below(5)).map(|_| self.value(depth - 1)).collect()
            },
            _ => self.object(depth),
        }
    }

    fn small(&mut self, limit: u64) -> usize {
        usize::try_from(self.below(limit)).unwrap()
    }

    fn object(&mut self, depth: u64) -> Value {
        const NAMES: [&str; 14] = [
            "@id",
            "@type",
            "@value",
            "@context",
            "@graph",
            "@included",
            "id",
            "type",
            "a",
            "b",
            "Z",
            "ex:p",
            "é",
            "9",
        ];
        let members = (0..self.below(9)).map(|_| {
            let name = NAMES[self.small(NAMES.len() as u64)];
            (
                name.to_owned(),
                self.value(depth.saturating_sub(1)),
            )
        });
        Value::Object(members.collect())
    }

    fn document(&mut self) -> Value {
        let nodes = (0..self.below(30)).map(|_| {
            let mut node = self.object(4);
            if let Some(members) = node.as_object_mut() {
                members.remove("@id");
                if self.below(4) > 0 {
                    let id = format!("urn:n:{}", self.below(20));
                    members.insert("@id".to_owned(), id.into());
                }
            }
            node
        });
        let nodes: Value = nodes.collect();
        let mut document = self.object(3);
        document["@graph"] = nodes;
        document
    }
}

/// The document with its nodes in one order.
fn meaning(text: &str) -> Value {
    let mut value: Value = serde_json::from_str(text).unwrap();
    if let Some(Value::Array(nodes)) = value.get_mut("@graph") {
        nodes.sort_by_key(Value::to_string);
    }
    value
}

#[tokio::test(flavor = "multi_thread")]
async fn the_budget_makes_no_difference() {
    for seed in 0..60 {
        let mut maker = Maker(seed);
        let document = maker.document();
        let mut text = String::new();
        maker.write(&document, &mut text);
        let expected = format(&text, BUDGETS[0]).await.unwrap();
        assert_eq!(meaning(&expected), meaning(&text), "{text}");
        for budget in BUDGETS {
            // Every order of the members gives the same document.
            let mut other = String::new();
            maker.write(&document, &mut other);
            let found = format(&other, budget).await.unwrap();
            assert_eq!(found, expected, "{seed} {budget:?}\n{other}");
        }
        assert_eq!(
            format(&expected, (300, 700)).await.unwrap(),
            expected
        );
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_name_that_comes_twice_is_found() {
    for budget in BUDGETS {
        let text = "{\"@id\": \"urn:a\",\n \"p\": {\"b\": 1, \"a\": 2,\n  \
                    \"\\u0062\": [{}, 3]}}";
        let error = format(text, budget).await.unwrap_err();
        let FormatError::RepeatedName { name, position } = error else {
            panic!("{error}");
        };
        assert_eq!((name.as_str(), position.line().get()), ("b", 3));
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn nodes_of_one_iri_keep_their_order() {
    let node =
        |iri: &str, at: usize| format!(r#"{{ "@id": "{iri}", "p": {at} }}"#);
    let mut nodes: Vec<_> = (0..40)
        .map(|at| node(["urn:b", "urn:a", "_:c"][at % 3], at))
        .collect();
    let text = format!(r#"{{"@graph": [{}]}}"#, nodes.join(","));
    nodes.sort_by_key(|it| {
        ["urn:a", "urn:b", "_:c"]
            .iter()
            .position(|iri| it.contains(iri))
    });
    for budget in BUDGETS {
        let found: Value =
            serde_json::from_str(&format(&text, budget).await.unwrap())
                .unwrap();
        let found = found["@graph"].as_array().unwrap();
        let expected: Vec<Value> = nodes
            .iter()
            .map(|it| serde_json::from_str(it).unwrap())
            .collect();
        assert_eq!(*found, expected, "{budget:?}");
    }
}
