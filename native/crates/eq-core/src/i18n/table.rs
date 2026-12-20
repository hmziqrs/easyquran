use super::Key;

#[derive(Debug)]
pub(crate) enum Msg {
    Text(&'static str),
    Match(&'static Match),
}

#[derive(Debug)]
pub(crate) struct Match {
    pub(crate) selectors: &'static [Selector],
    pub(crate) variants: &'static [Variant],
}

#[derive(Debug)]
pub(crate) struct Selector {
    pub(crate) input: &'static str,
    pub(crate) plural: bool,
}

#[derive(Debug)]
pub(crate) struct Variant {
    pub(crate) when: &'static [&'static str],
    pub(crate) text: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/i18n_table.rs"));
