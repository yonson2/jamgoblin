//! The director token. Only a client that can read the token file, the director's app, may send
//! commands.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

/// 32 random bytes, in hex.
pub fn random() -> io::Result<String> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
    Ok(bytes.iter().fold(String::new(), |mut text, byte| {
        let _ = write!(text, "{byte:02x}");
        text
    }))
}

/// Makes a new random token and writes it to `path`, readable only by the current user.
pub fn write_director_token(path: &Path) -> io::Result<String> {
    let token = random()?;
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            fs::set_permissions(folder, fs::Permissions::from_mode(0o700))?;
        }
    }
    match fs::remove_file(path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
        _ => {}
    }
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt as _;
        options.mode(0o600);
    }
    options.open(path)?.write_all(token.as_bytes())?;
    Ok(token)
}

/// Removes the token file only if it still holds `token`, so a service that stops late never
/// removes the token of the service after it.
pub fn remove_director_token(path: &Path, token: &str) {
    if fs::read_to_string(path).is_ok_and(|text| text == token) {
        let _ = fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_own_token_is_removed() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("run/director.token");
        let first = write_director_token(&path).unwrap();
        let second = write_director_token(&path).unwrap();
        assert_ne!(first, second);
        remove_director_token(&path, &first);
        assert_eq!(fs::read_to_string(&path).unwrap(), second);
        remove_director_token(&path, &second);
        assert!(!path.exists());
    }
}
