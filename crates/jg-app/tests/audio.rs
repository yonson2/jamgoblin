use jg_app::audio::{Audio, AudioMode, AudioStatus};

#[test]
fn disabled_mode_reports_no_audio_device() {
    let audio = Audio::new(AudioMode::Disabled);
    assert_eq!(audio.status(), AudioStatus::NoDevice);
    assert_eq!(audio.status().text(), "No audio device");
}
