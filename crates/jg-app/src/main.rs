use jg_app::AppConfig;
use jg_app::audio::AudioMode;

fn main() {
    let audio = if std::env::var("JAMGOBLIN_AUDIO").is_ok_and(|value| value == "none") {
        AudioMode::Disabled
    } else {
        AudioMode::Output
    };
    jg_app::run(AppConfig { audio });
}
