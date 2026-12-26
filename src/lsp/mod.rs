//! `graphfmt lsp`: the command as a language server.

mod checking;
mod client;
mod converting;
mod document;
mod documents;
mod edits;
mod failure;
mod format;
mod formatting;
mod framing;
mod input;
mod position;
mod remarks;
mod server;
mod settings;

pub(crate) use server::LanguageServer;
