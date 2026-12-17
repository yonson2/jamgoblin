//! Binds and connects the service socket: a Unix socket in a 0700 folder, or a named pipe for the current user.

use std::io;

use interprocess::local_socket::tokio::prelude::*;
use interprocess::local_socket::tokio::{Listener, Stream};
use interprocess::local_socket::{GenericFilePath, Name};
use jg_protocol::paths::SocketName;

fn name(socket: &SocketName) -> io::Result<Name<'_>> {
    match socket {
        SocketName::Unix(path) => path.as_os_str().to_fs_name::<GenericFilePath>(),
        SocketName::Pipe(pipe) => pipe.as_str().to_fs_name::<GenericFilePath>(),
    }
}

/// True when another service answers on this name.
pub async fn is_live(socket: &SocketName) -> bool {
    match name(socket) {
        Ok(name) => Stream::connect(name).await.is_ok(),
        Err(_) => false,
    }
}

#[cfg(unix)]
pub fn bind(socket: &SocketName) -> io::Result<Listener> {
    use std::os::unix::fs::PermissionsExt as _;

    use interprocess::local_socket::ListenerOptions;

    let SocketName::Unix(path) = socket else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a pipe name needs Windows",
        ));
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
        std::fs::set_permissions(folder, std::fs::Permissions::from_mode(0o700))?;
    }
    // No other service answered (`is_live`), so a socket file left here is stale.
    ListenerOptions::new()
        .name(name(socket)?)
        .try_overwrite(true)
        .create_tokio()
}

#[cfg(windows)]
pub fn bind(socket: &SocketName) -> io::Result<Listener> {
    let SocketName::Pipe(_) = socket else {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "a socket path needs macOS or Linux",
        ));
    };
    crate::socket_windows::bind(name(socket)?)
}

pub async fn accept(listener: &Listener) -> io::Result<Stream> {
    listener.accept().await
}

/// Removes the socket file. The listener also does this when it drops; this covers a crash before.
pub fn cleanup(socket: &SocketName) {
    if let SocketName::Unix(path) = socket {
        let _ = std::fs::remove_file(path);
    }
}
