use eq_core::i18n::{self, keys};
use eq_core::quran::{
    types::ArabicSource,
    view::{
        VerseView,
        words::{WORD_SOURCES, WordEntry, WordSource, slice_words, word_source_for},
    },
};
use nsh_core::element::{AnyElement, WritingDirection};
use nsh_core::prelude::*;

use crate::{
    stores::locale::{locale, tr},
    ui::{arabic::HAFS_FAMILY, tokens},
};

pub fn verse_words(verse: &VerseView, script: ArabicSource) -> Option<AnyElement> {
    let source = *word_source_for(script, WORD_SOURCES)?;
    let words: Vec<AnyElement> = slice_words(&verse.body)
        .into_iter()
        .filter(|s| s.word.is_some())
        .filter_map(|s| {
            let entry = source.entry_for(s.text)?;
            Some(word_token(s.text.to_owned(), entry, source))
        })
        .collect();
    if words.is_empty() {
        return None;
    }
    Some(
        view()
            .w_full()
            .flex_row_reverse()
            .flex_wrap()
            .gap_x_3()
            .gap_y_2()
            .children(words)
            .into_element(),
    )
}

fn word_token(arabic: String, entry: WordEntry, source: WordSource) -> AnyElement {
    let label = entry.transliteration.clone();
    let shown = arabic.clone();
    crate::ui::motion::eased(nsh_base::button())
        .on_press(move || show_word(arabic.clone(), entry.clone(), source))
        .accessibility_label(label.clone())
        .flex_col()
        .items_center()
        .gap_0p5()
        .px_1()
        .py_1()
        .border(px(0.0))
        .rounded(tokens::radius_md)
        .bg(tokens::tint_rest)
        .hover(|s| s.bg(tokens::hover_tint))
        .child(
            text(shown)
                .font_family(HAFS_FAMILY)
                .writing_direction(WritingDirection::Rtl)
                .text_lg()
                .text_color(move || nsh_base::theme().foreground),
        )
        .child(
            text(label)
                .writing_direction(WritingDirection::Ltr)
                .text_xs()
                .text_color(tokens::muted_text),
        )
        .into_element()
}

fn popover_body(entry: &WordEntry, source: WordSource) -> String {
    let lang = locale();
    let mut lines: Vec<String> = Vec::new();
    if !entry.meaning.is_empty() {
        lines.push(format!(
            "{}: {}",
            i18n::tr(lang, keys::READER_WORD_MEANING),
            entry.meaning
        ));
    }
    lines.push(format!(
        "{}: {}",
        i18n::tr(lang, keys::READER_WORD_TRANSLITERATION),
        entry.transliteration
    ));
    lines.push(format!(
        "{} · {}",
        i18n::tr_args(
            lang,
            keys::NATIVE_READER_WORD_ATTRIBUTION,
            &[("attribution", source.attribution.into())]
        ),
        i18n::tr_args(
            lang,
            keys::NATIVE_READER_WORD_LICENCE,
            &[("licence", source.licence.into())]
        ),
    ));
    lines.join("\n")
}

fn show_word(arabic: String, entry: WordEntry, source: WordSource) {
    let body = popover_body(&entry, source);
    spawn(async move {
        let _ = nsh_base::alert_dialog()
            .title(arabic)
            .description(body)
            .cancel("close", tr(keys::READER_TRANSLATIONS_CLOSE))
            .show()
            .await;
    });
}
