//! Reads JSON-LD as a graph, for the other formats. The codec does that; what
//! is here is around it:
//!
//! - [`Copies`](copies::Copies) gives it the local copies of contexts;
//! - [`Outline`](outline::Outline) finds what has to be known before reading;
//! - [`ContextFirst`](context_first::ContextFirst) moves a context that comes
//!   after the graph to its front, so that a long graph can be read in parts;
//! - [`SecondLook`](second_look::SecondLook) reads a document again that was
//!   refused, to tell where and how often.

mod context_first;
mod copies;
mod nameless;
mod outline;
mod reader;
mod second_look;
mod shared;

pub(crate) use reader::JsonLdSource;

#[cfg(test)]
mod tests;
