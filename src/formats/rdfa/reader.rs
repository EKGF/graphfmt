//! Reads the RDFa in a web page.

use {
    super::error::failure,
    crate::{
        FormatBudget,
        FormatError,
        Omissions,
        SourceRemark,
        formats::{ReadSettings, Reader},
    },
    iri_namespace::PrefixBinding,
    rdf_canonical_form::{Comment, DocumentPlace},
    rdf_rdfa_codec::{CharacterEncoding, HtmlReader, XhtmlReader},
    rdf_structural_model::{DatasetItem, GraphName, Quad},
    tokio::io::AsyncRead,
};

/// The syntax that a page is written in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::formats) enum Host {
    Html,
    Xhtml,
}

/// Reads the statements of a page. The rest of the page is no part of the
/// graph and is not kept, so that is not reported, except for the JSON-LD in
/// it: that can have statements too.
pub(crate) struct RdfaReader<R> {
    page:           Page<R>,
    has_statements: bool,
}

enum Page<R> {
    Html(Box<HtmlReader<R>>),
    Xhtml(Box<XhtmlReader<R>>),
}

/// The same for both readers.
macro_rules! each {
    ($page:expr, $reader:ident => $do:expr) => {
        match $page {
            Page::Html($reader) => $do,
            Page::Xhtml($reader) => $do,
        }
    };
}

impl<R: AsyncRead + Unpin + Send> RdfaReader<R> {
    pub(in crate::formats) fn open(
        source: R,
        host: Host,
        settings: ReadSettings<'_>,
    ) -> Self {
        let config = settings.budget.rdfa_reader(settings.base);
        let page = match host {
            Host::Html => {
                Page::Html(Box::new(HtmlReader::new(source, &config)))
            },
            Host::Xhtml => {
                Page::Xhtml(Box::new(XhtmlReader::new(source, &config)))
            },
        };
        Self { page, has_statements: false }
    }
}

/// The encoding that a page in HTML is read in, which its start tells. `None`
/// if it cannot be read.
pub(crate) async fn html_encoding(
    source: impl AsyncRead + Unpin,
) -> Option<CharacterEncoding> {
    let config = FormatBudget::default().rdfa_reader(None);
    let mut reader = HtmlReader::new(source, &config);
    // It is known from then on, also after an error.
    let _ = reader.next().await;
    reader.encoding()
}

impl<R: AsyncRead + Unpin + Send> Reader for RdfaReader<R> {
    async fn next(&mut self) -> Result<Option<DatasetItem>, FormatError> {
        match each!(&mut self.page, reader => reader.next().await) {
            Ok(triple) => {
                self.has_statements |= triple.is_some();
                Ok(triple.map(|triple| {
                    DatasetItem::Quad(Quad::new(triple, GraphName::Default))
                }))
            },
            Err(error) => {
                let position =
                    each!(&self.page, reader => reader.error_position());
                Err(failure(error, position))
            },
        }
    }

    fn take_comments(&mut self) -> Vec<(DocumentPlace, Comment)> { Vec::new() }

    fn omissions(&self) -> Omissions { Omissions::default() }

    fn remarks(&self) -> Vec<SourceRemark> {
        let mut remarks = Vec::new();
        if !self.has_statements {
            remarks.push(SourceRemark::NoStatements);
        }
        let scripts = each!(&self.page, reader => reader.json_ld_scripts());
        if let Some(first) = scripts.first() {
            let count = scripts.count();
            remarks.push(SourceRemark::JsonLdScripts { count, first });
        }
        remarks
    }

    fn prefixes(&self) -> Vec<PrefixBinding> {
        // bounded: by the reader, to the budget for names.
        each!(&self.page, reader => reader
            .declared_prefixes()
            .map(|(label, namespace)| {
                PrefixBinding::new(label.clone(), namespace.clone())
            })
            .collect())
    }
}
