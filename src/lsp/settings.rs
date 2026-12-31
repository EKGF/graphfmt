//! [`Settings`] — what a person can choose in an editor.

use {
    super::failure::Failure,
    crate::{
        CanonicalOptions,
        Comments,
        DocumentBase,
        PrefixPrecedence,
        RelativeIris,
        Syntax,
        tool::Layout,
    },
    async_lsp::lsp_types::LSPAny,
    serde::Deserialize,
    std::collections::BTreeMap,
};

/// The flags of the command, with the same defaults.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Settings {
    layout:            LayoutSetting,
    comments:          CommentsSetting,
    override_prefixes: bool,
    relative_iris:     RelativeIrisSetting,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum LayoutSetting {
    #[default]
    Canonical,
    /// `--fibo`.
    Fibo,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum CommentsSetting {
    #[default]
    Notes,
    /// `--keep-comments`.
    Keep,
    /// `--remove-comments`.
    Remove,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case")]
enum RelativeIrisSetting {
    #[default]
    Auto,
    /// `--relative-iris owl-api`.
    OwlApi,
    /// `--relative-iris w3c`.
    W3c,
}

/// The section `graphfmt`, as a client sends it.
#[derive(Deserialize)]
#[serde(default, rename_all = "camelCase")]
#[derive(Default)]
struct Section {
    layout:            LayoutSetting,
    comments:          CommentsSetting,
    override_prefixes: bool,
    relative_iris:     RelativeIrisSetting,
    #[serde(flatten)]
    // bounded: by the message.
    unknown: BTreeMap<String, LSPAny>,
}

/// Settings that the command would refuse as well.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub(super) enum SettingsError {
    #[error("the settings are not valid: {0}")]
    Invalid(String),
    #[error(
        "the setting '{0}' cannot be used with the layout 'fibo', which has \
         no comments, chooses its own prefixes and is only for RDF/XML"
    )]
    NotWithFibo(&'static str),
}

/// Settings, and the names of those that graphfmt does not have.
pub(super) type Accepted = (Settings, Vec<String>);

impl Settings {
    /// The section of `workspace/didChangeConfiguration`.
    const SECTION: &'static str = "graphfmt";

    /// The settings in all those of a client. There are none if the client
    /// did not send the section; then nothing changes.
    pub(super) fn in_all(
        mut all: LSPAny,
    ) -> Option<Result<Accepted, SettingsError>> {
        let section = all.get_mut(Self::SECTION)?.take();
        (!section.is_null()).then(|| Self::of_section(section))
    }

    /// The settings in the section `graphfmt`. What it does not have gets its
    /// default.
    pub(super) fn of_section(
        section: LSPAny,
    ) -> Result<Accepted, SettingsError> {
        let section: Section = serde_json::from_value(section)
            .map_err(|error| SettingsError::Invalid(error.to_string()))?;
        let Section {
            layout,
            comments,
            override_prefixes,
            relative_iris,
            unknown,
        } = section;
        if layout == LayoutSetting::Fibo {
            if comments != CommentsSetting::Notes {
                return Err(SettingsError::NotWithFibo("comments"));
            }
            if override_prefixes {
                return Err(SettingsError::NotWithFibo("overridePrefixes"));
            }
            if relative_iris != RelativeIrisSetting::Auto {
                return Err(SettingsError::NotWithFibo("relativeIris"));
            }
        }
        let settings =
            Self { layout, comments, override_prefixes, relative_iris };
        Ok((settings, unknown.into_keys().collect()))
    }

    /// What to write for a document in this syntax.
    pub(super) fn layout(self, syntax: Syntax) -> Result<Layout, Failure> {
        if self.layout == LayoutSetting::Fibo {
            return match syntax {
                Syntax::RdfXml => Ok(Layout::Fibo),
                _ => Err(Failure::OnlyRdfXml(syntax)),
            };
        }
        Layout::usual((syntax, syntax), self.options(None))
            .map_err(|error| Failure::format(error, "", syntax))
    }

    /// What to write for a document in another syntax. That is always the
    /// canonical layout, as for `--output`.
    pub(super) const fn conversion(
        self,
        syntaxes: (Syntax, Syntax),
        base: Option<DocumentBase>,
    ) -> Layout {
        Layout::Canonical {
            syntaxes,
            options: self.options(base),
            replaces_source: false,
        }
    }

    const fn options(self, base: Option<DocumentBase>) -> CanonicalOptions {
        CanonicalOptions {
            comments: match self.comments {
                CommentsSetting::Notes => Comments::ToNotes,
                CommentsSetting::Keep => Comments::Keep,
                CommentsSetting::Remove => Comments::Remove,
            },
            precedence: if self.override_prefixes {
                PrefixPrecedence::ProjectFirst
            } else {
                PrefixPrecedence::DocumentFirst
            },
            base,
            needs_keyword: false,
            relative_iris: match self.relative_iris {
                RelativeIrisSetting::Auto => None,
                RelativeIrisSetting::OwlApi => Some(RelativeIris::OwlApi),
                RelativeIrisSetting::W3c => Some(RelativeIris::W3c),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Settings, SettingsError};

    fn read(section: &str) -> Result<super::Accepted, SettingsError> {
        Settings::of_section(serde_json::from_str(section).unwrap())
    }

    #[test]
    fn a_section_has_defaults() {
        let (settings, unknown) = read("{}").unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(unknown, Vec::<String>::new());
        let (settings, unknown) = read(
            r#"{"layout": "canonical", "comments": "notes",
                "overridePrefixes": false, "relativeIris": "auto",
                "path": 1}"#,
        )
        .unwrap();
        assert_eq!(settings, Settings::default());
        assert_eq!(unknown, ["path"]);
    }

    #[test]
    fn settings_have_the_refusals_of_the_command() {
        for (section, name) in [
            (
                r#"{"layout": "fibo", "comments": "keep"}"#,
                "comments",
            ),
            (
                r#"{"layout": "fibo", "comments": "remove"}"#,
                "comments",
            ),
            (
                r#"{"layout": "fibo", "overridePrefixes": true}"#,
                "overridePrefixes",
            ),
            (
                r#"{"layout": "fibo", "relativeIris": "w3c"}"#,
                "relativeIris",
            ),
        ] {
            assert_eq!(
                read(section),
                Err(SettingsError::NotWithFibo(name))
            );
        }
        read(r#"{"layout": "fibo"}"#).unwrap();
        for section in [r#"{"layout": "Fibo"}"#, r#"{"comments": 1}"#, "1"] {
            let error = read(section).unwrap_err();
            assert!(
                matches!(error, SettingsError::Invalid(_)),
                "{section}"
            );
        }
    }

    #[test]
    fn settings_of_others_change_nothing() {
        for all in ["null", "{}", r#"{"x": {}}"#, r#"{"graphfmt": null}"#] {
            let all = serde_json::from_str(all).unwrap();
            assert!(Settings::in_all(all).is_none());
        }
    }
}
