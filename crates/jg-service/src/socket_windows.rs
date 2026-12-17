//! The named pipe, with a security descriptor that lets only its owner (the current user) open it.

use std::io;

use interprocess::local_socket::tokio::Listener;
use interprocess::local_socket::{ListenerOptions, Name};
use interprocess::os::windows::local_socket::ListenerOptionsExt as _;
use interprocess::os::windows::security_descriptor::SecurityDescriptor;
use widestring::U16CString;

/// A protected DACL with one entry: full access for the owner of the pipe. No one else can open it.
const OWNER_ONLY: &str = "D:P(A;;GA;;;OW)";

pub fn bind(name: Name<'_>) -> io::Result<Listener> {
    let sddl = U16CString::from_str(OWNER_ONLY)
        .map_err(|error| io::Error::new(io::ErrorKind::InvalidInput, error))?;
    let descriptor = SecurityDescriptor::deserialize(&sddl)?;
    ListenerOptions::new()
        .name(name)
        .security_descriptor(descriptor)
        .create_tokio()
}
