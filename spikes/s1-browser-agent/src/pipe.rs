//! Named pipe server with a fixed number of instances.

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle};
use std::ptr;

use windows_sys::Win32::Foundation::{
    ERROR_MORE_DATA, ERROR_PIPE_CONNECTED, GetLastError, INVALID_HANDLE_VALUE, LocalFree,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::{FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
use windows_sys::Win32::System::Pipes::{
    ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId,
    PIPE_READMODE_MESSAGE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_MESSAGE, PIPE_WAIT,
};

const BUFFER: usize = 4096;
const MAX_MESSAGE: usize = 64 * 1024 * 1024;

/// Full control for the owner, SYSTEM and admins. Read and write for the
/// interactive user, because browsers open the pipe with GENERIC_WRITE.
const SDDL: &str = "D:(A;;GA;;;OW)(A;;GA;;;SY)(A;;GA;;;BA)(A;;GRGW;;;IU)";

fn wide(text: &str) -> Vec<u16> {
    OsStr::new(text).encode_wide().chain([0]).collect()
}

/// Creates one pipe instance. `max` is the total number of instances allowed.
/// GENERIC_WRITE includes the right to add instances, so a server must create
/// all `max` instances up front to leave no slot for an impostor.
pub fn create(name: &str, first: bool, max: u32) -> io::Result<File> {
    let sddl = wide(SDDL);
    let mut descriptor = ptr::null_mut();
    // SAFETY: `sddl` is NUL-terminated and `descriptor` is a valid out pointer.
    let ok = unsafe {
        ConvertStringSecurityDescriptorToSecurityDescriptorW(
            sddl.as_ptr(),
            SDDL_REVISION_1,
            &mut descriptor,
            ptr::null_mut(),
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error());
    }
    let attributes = SECURITY_ATTRIBUTES {
        nLength: size_of::<SECURITY_ATTRIBUTES>() as u32,
        lpSecurityDescriptor: descriptor,
        bInheritHandle: 0,
    };
    let first_flag = if first {
        FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        0
    };
    let name = wide(name);
    // SAFETY: `name` is NUL-terminated and `attributes` outlives the call.
    let handle = unsafe {
        CreateNamedPipeW(
            name.as_ptr(),
            PIPE_ACCESS_DUPLEX | first_flag,
            PIPE_TYPE_MESSAGE | PIPE_READMODE_MESSAGE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
            max,
            BUFFER as u32,
            BUFFER as u32,
            0,
            &attributes,
        )
    };
    let result = if handle == INVALID_HANDLE_VALUE {
        Err(io::Error::last_os_error())
    } else {
        // SAFETY: the handle is valid and owned by nobody else.
        Ok(unsafe { File::from_raw_handle(handle) })
    };
    // SAFETY: `descriptor` was allocated by the conversion call above.
    unsafe { LocalFree(descriptor) };
    result
}

/// Waits for a browser and returns its process ID.
pub fn accept(pipe: &File) -> io::Result<u32> {
    let handle = pipe.as_raw_handle();
    // SAFETY: `handle` is a valid synchronous pipe handle.
    let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) } != 0
        || unsafe { GetLastError() } == ERROR_PIPE_CONNECTED;
    if !connected {
        return Err(io::Error::last_os_error());
    }
    let mut pid = 0;
    // SAFETY: `handle` is valid and `pid` is a valid out pointer.
    if unsafe { GetNamedPipeClientProcessId(handle, &mut pid) } == 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(pid)
}

pub fn disconnect(pipe: &File) {
    // SAFETY: `pipe` holds a valid pipe handle.
    unsafe { DisconnectNamedPipe(pipe.as_raw_handle()) };
}

/// Reads one whole message. `None` means the browser went away.
pub fn read_message(pipe: &mut File) -> io::Result<Option<Vec<u8>>> {
    let mut message = Vec::new();
    let mut buffer = [0u8; BUFFER];
    loop {
        match pipe.read(&mut buffer) {
            Ok(0) => return Ok(None),
            Ok(count) => {
                message.extend_from_slice(&buffer[..count]);
                return Ok(Some(message));
            }
            // The buffer is full and the rest of the message is still queued.
            Err(e) if e.raw_os_error() == Some(ERROR_MORE_DATA as i32) => {
                message.extend_from_slice(&buffer);
                if message.len() > MAX_MESSAGE {
                    return Err(io::Error::other("message too large"));
                }
            }
            Err(e) => return Err(e),
        }
    }
}
