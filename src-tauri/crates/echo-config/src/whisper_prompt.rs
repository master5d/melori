//! Whisper prompt policy: which languages get the bilingual exemplar, and when whisper.cpp
//! may prompt each 30 s window with the text decoded so far.
//!
//! Measured on echo's own whisper.cpp build (docs/whisper-long-form.md): with conditioning on,
//! long English audio can fall into 1–2-word unpunctuated segments and stay there (a 35-min
//! lecture: 49% of lines without punctuation, 83% in the last 10 min); without it the same
//! file drops to 11% with the same word count. Russian is the opposite: without a prompt
//! Whisper writes it almost unpunctuated from the first window (6 of 6 runs), so Slavic
//! languages keep conditioning.

/// Languages that get the RU/EN code-switch exemplar in the initial prompt. `"auto"` is in
/// the list because an unknown language may be Russian.
pub const STEER_LANGS: &[&str] = &[
    "auto", "ru", "uk", "be", "bg", "sr", "mk", "cs", "sk", "pl", "sl", "hr",
];

/// One whisper.cpp decoding window: 30 s at 16 kHz. Audio up to this length is decoded in a
/// single window, where there is no previous text to condition on.
pub const WHISPER_WINDOW_SAMPLES: usize = 30 * 16_000;

/// Whether to keep whisper.cpp's prompt conditioning for this audio.
///
/// `language` is the effective language: the selected one, or the detected one when the
/// selection is `"auto"`; `"auto"` itself means detection was unavailable and keeps today's
/// behavior. Turning conditioning off also drops the initial prompt (exemplar and glossary).
pub fn whisper_conditions_on_previous_text(language: &str, n_samples: usize) -> bool {
    n_samples <= WHISPER_WINDOW_SAMPLES || STEER_LANGS.contains(&language)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: usize = 35 * 60 * 16_000;

    #[test]
    fn short_audio_keeps_conditioning_in_any_language() {
        assert!(whisper_conditions_on_previous_text(
            "en",
            WHISPER_WINDOW_SAMPLES
        ));
        assert!(whisper_conditions_on_previous_text("de", 16_000));
    }

    #[test]
    fn long_non_slavic_audio_drops_conditioning() {
        assert!(!whisper_conditions_on_previous_text(
            "en",
            WHISPER_WINDOW_SAMPLES + 1
        ));
        assert!(!whisper_conditions_on_previous_text("de", LONG));
        assert!(!whisper_conditions_on_previous_text("zh", LONG));
    }

    #[test]
    fn long_slavic_audio_keeps_conditioning() {
        for lang in STEER_LANGS.iter().filter(|l| **l != "auto") {
            assert!(whisper_conditions_on_previous_text(lang, LONG), "{lang}");
        }
    }

    #[test]
    fn undetected_language_keeps_todays_behavior() {
        assert!(whisper_conditions_on_previous_text("auto", LONG));
    }
}
