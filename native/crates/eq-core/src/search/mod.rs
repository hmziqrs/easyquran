pub mod alignment;
pub mod corpus;
pub mod highlights;
pub mod latin;
pub mod nav;
pub mod normalize;
pub mod palette;
pub mod recents;
pub mod suggest;
pub mod translation;
pub mod translit;

pub use corpus::{ArabicCorpus, Highlight, HitKind, SearchHit, SearchPage};
pub use translation::TranslationCorpus;

#[cfg(test)]
mod tests;
