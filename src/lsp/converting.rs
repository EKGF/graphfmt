//! How the server answers the requests to convert, which are its own: the
//! protocol has none.
//!
//! The text is in the request, so that a web page can be converted, which is
//! never synchronised. Nothing is written: the editor shows the new document.

use {
    super::{
        document::Document,
        failure::Failure,
        format::{Conversion, Press},
        server::LanguageServer,
    },
    crate::{DocumentBase, Syntax},
    async_lsp::{
        ResponseError,
        lsp_types::{MessageType, Url, request::Request},
    },
    clap::ValueEnum,
    serde::{Deserialize, Serialize},
    std::sync::Arc,
    tokio::sync::Semaphore,
    tokio_util::task::AbortOnDropHandle,
};

/// What the server can do beside the protocol, in `experimental`.
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Extras {
    graphfmt_convert: bool,
}

impl Extras {
    pub(super) const ALL: Self = Self { graphfmt_convert: true };
}

/// `graphfmt/targets`: the formats that a document can be converted to.
pub(super) enum Targets {}

impl Request for Targets {
    type Params = TargetsParams;
    type Result = Vec<Target>;

    const METHOD: &'static str = "graphfmt/targets";
}

/// `graphfmt/convert`: the text of a document in another format.
pub(super) enum Convert {}

impl Request for Convert {
    type Params = ConvertParams;
    type Result = Converted;

    const METHOD: &'static str = "graphfmt/convert";
}

/// What tells the format of a document.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TargetsParams {
    uri:         Url,
    language_id: String,
}

impl TargetsParams {
    /// The syntax of the document with this `text`, if that is known.
    fn syntax(&self, text: Option<&str>) -> Result<Syntax, Failure> {
        let syntax = Document::any_syntax(&self.uri, &self.language_id, text);
        let syntax = syntax.ok_or(Failure::UnknownSyntax)?;
        if syntax.format().is_convertible() {
            Ok(syntax)
        } else {
            Err(Failure::OnlyFormatted(syntax))
        }
    }
}

/// A format to convert to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Target {
    /// Its name in `graphfmt/convert`, and on the command line.
    syntax:    String,
    /// Its name for a person.
    name:      String,
    /// The languages in editors for a document in it, the best one first.
    languages: Vec<String>,
}

impl Target {
    fn new(syntax: Syntax) -> Self {
        let format = syntax.format();
        let value = syntax.to_possible_value();
        let value = value.expect("every format has a name");
        // An editor without a language for RDF/XML has one for XML, which has
        // the name of the extension.
        let languages = format.languages.iter().chain(format.shared_extensions);
        Self {
            syntax:    value.get_name().to_owned(),
            name:      format.name.to_owned(),
            languages: languages.map(|&it| it.to_owned()).collect(),
        }
    }

    /// Every format to convert to, except `from` itself.
    fn all(from: Syntax) -> Vec<Self> {
        let all = Syntax::value_variants().iter().copied();
        all.filter(|it| *it != from && it.format().is_target())
            .map(Self::new)
            .collect()
    }
}

/// The document to convert.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ConvertParams {
    #[serde(flatten)]
    document: TargetsParams,
    text:     String,
    /// The format to write.
    syntax:   String,
    /// The address of the document on the web, as `--base`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    base:     Option<String>,
}

/// The new document.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Converted {
    text:    String,
    /// What a person should know about it.
    remarks: Vec<ConvertRemark>,
}

/// What the command would print on standard error.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct ConvertRemark {
    /// As in `window/logMessage`.
    r#type:  MessageType,
    message: String,
}

impl LanguageServer {
    /// The longest text that is converted.
    const TEXT_BYTES: usize = 64 * 1024 * 1024;

    pub(super) fn targets(
        &self,
        params: &TargetsParams,
    ) -> Result<Vec<Target>, ResponseError> {
        // A document that is too long has no snapshot. Then its name counts.
        let open = self.documents.snapshot(&params.uri).ok().flatten();
        let text = open.as_ref().map(|it| it.text.as_str());
        let from = params.syntax(text);
        let from = from.map_err(|failure| failure.response())?;
        Ok(Target::all(from))
    }

    /// Convert a document. What goes wrong is only in the answer: whoever asks
    /// has to show it.
    pub(super) fn convert(
        &mut self,
        params: ConvertParams,
    ) -> impl Future<Output = Result<Converted, ResponseError>> + Send + use<>
    {
        let press = self.press.clone();
        let places = Arc::clone(&self.conversions);
        let conversion = self.conversion(params);
        async move {
            let done = match conversion {
                Ok(conversion) => Self::carry_out(press, &places, conversion),
                Err(failure) => return Err(failure.response()),
            };
            done.await.map_err(|failure| failure.response())
        }
    }

    fn conversion(&self, params: ConvertParams) -> Result<Conversion, Failure> {
        let ConvertParams { document, text, syntax, base } = params;
        let from = document.syntax(Some(&text))?;
        let to = Syntax::from_str(&syntax, false)
            .ok()
            .filter(|it| it.format().is_target())
            .ok_or(Failure::NoTarget(syntax))?;
        if text.len() > Self::TEXT_BYTES {
            return Err(Failure::LongText);
        }
        let base = base.map(|it| it.parse::<DocumentBase>()).transpose()?;
        let layout = self.settings.clone()?.conversion((from, to), base);
        Ok(Conversion { uri: document.uri, text: Arc::new(text), layout })
    }

    /// Convert in a task of its own, which ends with this future.
    async fn carry_out(
        press: Press,
        places: &Semaphore,
        conversion: Conversion,
    ) -> Result<Converted, Failure> {
        let _place = places.try_acquire().map_err(|_| Failure::Busy)?;
        let task = tokio::spawn(press.convert(conversion));
        let done = AbortOnDropHandle::new(task).await;
        let (text, lines) = done.unwrap_or(Err(Failure::Stopped))?;
        let remarks = lines.into_iter();
        let remarks = remarks
            .map(|(r#type, message)| ConvertRemark { r#type, message })
            .collect();
        Ok(Converted { text, remarks })
    }
}

#[cfg(test)]
mod tests {
    use {
        super::Target,
        crate::{
            Syntax,
            formats::{Conversions, Format},
        },
        clap::ValueEnum,
    };

    #[test]
    fn a_format_can_say_that_it_is_no_target() {
        let format = *Syntax::Turtle.format();
        assert!(format.is_target());
        assert!(
            !Format { conversions: Conversions::None, ..format }.is_target()
        );
        assert!(!Syntax::N3.format().is_target());
        assert!(!Syntax::N3.format().is_convertible());
        assert!(!Syntax::JsonLd.format().is_target());
        assert!(Syntax::JsonLd.format().is_convertible());
        assert!(!Format { is_writable: false, ..format }.is_target());
    }

    #[test]
    fn the_targets_are_the_other_formats() {
        for from in Syntax::value_variants() {
            let targets = Target::all(*from);
            for syntax in Syntax::value_variants() {
                let is_target = targets.contains(&Target::new(*syntax));
                let is_other = syntax != from && syntax.format().is_target();
                assert_eq!(is_target, is_other, "{from} to {syntax}");
            }
            for target in targets {
                assert!(!target.languages.is_empty(), "{}", target.name);
            }
        }
    }

    /// The menu of a file in VS Code cannot ask the server.
    #[test]
    fn the_extension_offers_to_convert_every_format() {
        let manifest = include_str!("../../editors/vscode/package.json");
        let menu = manifest
            .lines()
            .find(|line| line.contains("resourceExtname"))
            .unwrap();
        let (_, names) = menu.split_once("/^\\\\.(").unwrap();
        let (names, _) = names.split_once(')').unwrap();
        let mut names = names.split('|').collect::<Vec<_>>();
        let mut expected = Vec::<&str>::new();
        for syntax in Syntax::value_variants() {
            let format = syntax.format();
            if !format.is_convertible() {
                continue;
            }
            expected.extend(format.extensions);
            if !format.is_writable {
                expected.extend(format.shared_extensions);
            }
        }
        names.sort_unstable();
        expected.sort_unstable();
        assert_eq!(names, expected);
    }
}
