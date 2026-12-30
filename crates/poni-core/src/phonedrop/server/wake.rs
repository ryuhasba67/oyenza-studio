//! One manual-reset event for both incoming connections and shutdown.
//! Waiting on it costs no polling and never requires a connection to this PC.
use std::io;
use std::net::{TcpListener, TcpStream};
use std::os::windows::io::AsRawSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use windows::Win32::Foundation::{HANDLE, WAIT_OBJECT_0};
use windows::Win32::Networking::WinSock::*;

pub(super) struct Event(WSAEVENT);

impl Event {
    pub(super) fn new(listener: &TcpListener) -> io::Result<Self> {
        // The listener has initialized WinSock. The event outlives the listener
        // thread and is closed exactly once when the final Arc is dropped.
        let event = Self(unsafe { WSACreateEvent() }.map_err(io::Error::other)?);
        select(listener, event.0, FD_ACCEPT as i32)?;
        Ok(event)
    }

    pub(super) fn signal(&self) {
        unsafe { let _ = WSASetEvent(self.handle()); }
    }

    fn handle(&self) -> HANDLE {
        HANDLE(self.0.0 as _)
    }

    pub(super) fn incoming<'a>(&'a self, listener: &'a TcpListener, stop: &'a AtomicBool)
        -> impl Iterator<Item = io::Result<TcpStream>> + 'a
    {
        std::iter::from_fn(move || {
            if stop.load(Ordering::SeqCst) { return None; }
            let handles = [self.handle()];
            let mut events = WSANETWORKEVENTS::default();
            // Reset atomically with consuming the socket notification. Check
            // stop again after resetting so a simultaneous stop cannot be lost.
            unsafe {
                if WSAWaitForMultipleEvents(&handles, false, WSA_INFINITE, false) != WAIT_OBJECT_0
                    || WSAEnumNetworkEvents(SOCKET(listener.as_raw_socket() as usize), self.0, &mut events) != 0
                {
                    return None;
                }
            }
            if stop.load(Ordering::SeqCst) { return None; }
            Some(listener.accept().and_then(|(stream, _)| {
                // Accepted sockets inherit the association and nonblocking mode.
                // The HTTP handler expects ordinary blocking reads with timeouts.
                select(&stream, WSAEVENT::default(), 0)?;
                stream.set_nonblocking(false)?;
                Ok(stream)
            }))
        })
    }
}

fn select(socket: &impl AsRawSocket, event: WSAEVENT, mask: i32) -> io::Result<()> {
    if unsafe { WSAEventSelect(SOCKET(socket.as_raw_socket() as usize), event, mask) } != 0 {
        return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }.0));
    }
    Ok(())
}

impl Drop for Event {
    fn drop(&mut self) {
        unsafe { let _ = WSACloseEvent(self.0); }
    }
}
