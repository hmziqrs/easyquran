use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use eq_core::i18n::{Locale, keys};
use nsh_core::prelude::*;
use nsh_extra::speech::{self, SpeechError, SpeechEvent, SpeechRecognition, SpeechRequest};

use crate::{
    stores::locale::{locale, t},
    ui::{
        button::{IconButtonSize, IconButtonVariant, icon_button_with},
        text::muted,
    },
};

const MIC: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><path d="M12 2a3 3 0 0 0-3 3v7a3 3 0 0 0 6 0V5a3 3 0 0 0-3-3Z"/><path d="M19 10v2a7 7 0 0 1-14 0v-2"/><line x1="12" x2="12" y1="19" y2="22"/></svg>"#;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    Idle,
    Listening,
    Denied,
    NoSpeech,
    Failed,
}

fn voice_lang(locale: Locale) -> &'static str {
    match locale {
        Locale::Ar => "ar-SA",
        Locale::En => "en-US",
    }
}

fn failure_for(error: SpeechError) -> Status {
    match error {
        SpeechError::NotAllowed => Status::Denied,
        SpeechError::NoSpeech => Status::NoSpeech,
        _ => Status::Failed,
    }
}

fn status_key(status: Status) -> Option<eq_core::i18n::Key> {
    match status {
        Status::Idle => None,
        Status::Listening => Some(keys::SEARCH_VOICE_LISTENING),
        Status::Denied => Some(keys::SEARCH_VOICE_DENIED),
        Status::NoSpeech => Some(keys::SEARCH_VOICE_NO_SPEECH),
        Status::Failed => Some(keys::SEARCH_VOICE_FAILED),
    }
}

type Session = Rc<RefCell<Option<SpeechRecognition>>>;

const SILENCE: Duration = Duration::from_millis(1500);
const NO_SPEECH: Duration = Duration::from_secs(8);

fn stop_after(
    wait: Duration,
    session: Session,
    generation: Signal<u64>,
    mine: u64,
    heard: Rc<Cell<u64>>,
) {
    heard.set(heard.get() + 1);
    let mark = heard.get();
    spawn(async move {
        timer(wait).await;
        if heard.get() != mark || generation.get_untracked() != mine {
            return;
        }
        if let Some(s) = session.borrow().as_ref() {
            s.stop();
        }
    });
}

fn start(
    status: Signal<Status>,
    session: Session,
    generation: Signal<u64>,
    on: Rc<dyn Fn(String)>,
) {
    if let Some(old) = session.borrow_mut().take() {
        old.abort();
    }
    generation.update(|g| *g += 1);
    let mine = generation.get_untracked();
    let mut request = SpeechRequest::default();
    request.lang = Some(voice_lang(locale()).to_owned());
    request.interim = true;
    *session.borrow_mut() = Some(speech::recognize(request));
    status.set(Status::Listening);
    let heard = Rc::new(Cell::new(0u64));
    stop_after(NO_SPEECH, session.clone(), generation, mine, heard.clone());
    spawn(async move {
        loop {
            let event = std::future::poll_fn(|cx| match session.borrow_mut().as_mut() {
                Some(s) => s.poll_next(cx),
                None => std::task::Poll::Ready(None),
            })
            .await;
            if generation.get_untracked() != mine {
                return;
            }
            match event {
                Some(SpeechEvent::Result { text, is_final }) => {
                    let text = text.trim().to_owned();
                    if is_final && !text.is_empty() {
                        status.set(Status::Idle);
                        on(text);
                    } else if !text.is_empty() {
                        stop_after(SILENCE, session.clone(), generation, mine, heard.clone());
                    }
                }
                Some(SpeechEvent::End { error }) => {
                    let next = match error {
                        Some(e) => failure_for(e),
                        None if status.get_untracked() == Status::Listening => Status::NoSpeech,
                        None => status.get_untracked(),
                    };
                    status.set(next);
                    session.borrow_mut().take();
                    return;
                }
                Some(_) => {}
                None => {
                    session.borrow_mut().take();
                    return;
                }
            }
        }
    });
}

fn mic_button(listening: bool, toggle: impl Fn() + 'static) -> AnyElement {
    let (variant, name) = if listening {
        (IconButtonVariant::Primary, keys::SEARCH_VOICE_STOP)
    } else {
        (IconButtonVariant::Ghost, keys::SEARCH_VOICE_START)
    };
    icon_button_with(
        MIC,
        crate::stores::locale::tr(name),
        variant,
        IconButtonSize::Medium,
        toggle,
    )
    .into_element()
}

pub(super) struct Voice {
    pub mic: AnyElement,
    pub status: AnyElement,
}

pub(super) fn voice(on_transcript: impl Fn(String) + 'static) -> Voice {
    let available = signal(false);
    spawn(async move {
        available.set(speech::available().await);
    });
    let status = signal(Status::Idle);
    let generation = signal(0u64);
    let session: Session = Rc::new(RefCell::new(None));
    let on: Rc<dyn Fn(String)> = Rc::new(on_transcript);
    cleanup({
        let session = session.clone();
        move || {
            if let Some(s) = session.borrow_mut().take() {
                s.abort();
            }
        }
    });
    let mic = when(
        move || available.get(),
        move || {
            let session = session.clone();
            let on = on.clone();
            let toggle = move || {
                if status.get_untracked() == Status::Listening {
                    if let Some(s) = session.borrow().as_ref() {
                        s.stop();
                    }
                    return;
                }
                start(status, session.clone(), generation, on.clone());
            };
            let listening = computed(move || status.get() == Status::Listening);
            dynamic(move || {
                let on = listening.get();
                let toggle = toggle.clone();
                untracked(move || mic_button(on, toggle))
            })
            .into_element()
        },
    )
    .into_element();
    let status = dynamic(move || {
        if !available.get() {
            return None;
        }
        status_key(status.get()).map(|key| {
            let enter = motion().entering(MotionPreset::FadeIn);
            view()
                .bind_motion(&enter)
                .child(muted(t(key)))
                .into_element()
        })
    })
    .into_element();
    Voice { mic, status }
}
