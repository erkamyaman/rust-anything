//! Stream reads that can be woken when their `Drain` is dropped.

use std::io::Read;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

/// A stream `Drain` knows how to read, with the platform handle it needs for a shutdown-aware
/// read where one exists.
pub(crate) trait DrainRead: Read {
    fn interruptible(&self) -> bool {
        false
    }

    #[cfg(unix)]
    fn make_nonblocking(&self) -> bool {
        false
    }

    #[cfg(unix)]
    fn poll_readiness(&self, _wake: &unix::Waiter) -> Option<rustix::io::Result<unix::Readiness>> {
        None
    }

    #[cfg(windows)]
    fn pipe_handle(&self) -> Option<std::os::windows::io::RawHandle> {
        None
    }
}

fn append(kept: &Mutex<Vec<u8>>, bytes: &[u8], cap: usize) -> bool {
    let Ok(mut kept) = kept.lock() else {
        return false;
    };
    kept.extend_from_slice(bytes);
    if kept.len() > cap.saturating_mul(2) {
        let extra = kept.len() - cap;
        kept.drain(..extra);
    }
    true
}

/// Reads `stream` to its end, or until `stop` when the stream has no interruptible handle.
pub(super) fn drain<R: DrainRead>(
    mut stream: R,
    wake: Option<platform::Waiter>,
    stop: Arc<AtomicBool>,
    kept: Arc<Mutex<Vec<u8>>>,
    cap: usize,
) {
    if let Some(wake) = wake
        && platform::drain(&mut stream, wake, &stop, &kept, cap)
    {
        return;
    }
    let mut buf = [0u8; 8192];
    loop {
        let n = match stream.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(_) => break,
        };
        if stop.load(Ordering::Relaxed) || !append(&kept, &buf[..n], cap) {
            break;
        }
    }
}

#[cfg(unix)]
use unix as platform;
#[cfg(windows)]
use windows as platform;

pub(super) use platform::{Stopper, channel};

#[cfg(unix)]
pub(crate) mod unix {
    use super::{DrainRead, append};
    use rustix::event::{PollFd, PollFlags, poll};
    use rustix::fs::{OFlags, fcntl_getfl, fcntl_setfl};
    use rustix::io::Errno;
    use std::io::{PipeReader, PipeWriter, Write};
    use std::os::fd::AsFd;
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub(crate) enum Readiness {
        Stream,
        Stop,
    }

    pub(crate) struct Stopper {
        writer: PipeWriter,
    }

    impl Stopper {
        pub(crate) fn signal(&mut self) {
            let _ = self.writer.write_all(&[1]);
        }
    }

    pub(crate) type Waiter = PipeReader;

    fn nonblocking<Fd: AsFd>(fd: Fd) -> bool {
        let Ok(flags) = fcntl_getfl(&fd) else {
            return false;
        };
        fcntl_setfl(fd, flags | OFlags::NONBLOCK).is_ok()
    }

    pub(crate) fn channel() -> Option<(Stopper, Waiter)> {
        let (reader, writer) = std::io::pipe().ok()?;
        if !nonblocking(&reader) || !nonblocking(&writer) {
            return None;
        }
        Some((Stopper { writer }, reader))
    }

    fn poll_readiness<S: AsFd>(stream: &S, wake: &Waiter) -> rustix::io::Result<Readiness> {
        loop {
            let mut fds = [
                PollFd::new(stream, PollFlags::IN),
                PollFd::new(wake, PollFlags::IN),
            ];
            match poll(&mut fds, None) {
                Ok(_) => {
                    if !fds[1].revents().is_empty() {
                        return Ok(Readiness::Stop);
                    }
                    return Ok(Readiness::Stream);
                }
                Err(Errno::INTR) => continue,
                Err(e) => return Err(e),
            }
        }
    }

    pub(super) fn drain<R: DrainRead>(
        stream: &mut R,
        wake: Waiter,
        stop: &AtomicBool,
        kept: &Mutex<Vec<u8>>,
        cap: usize,
    ) -> bool {
        if !stream.make_nonblocking() {
            return false;
        }
        let mut buf = [0u8; 8192];
        loop {
            if stop.load(Ordering::Relaxed) {
                return true;
            }
            match stream.poll_readiness(&wake) {
                Some(Ok(Readiness::Stream)) => {}
                Some(Ok(Readiness::Stop)) | Some(Err(_)) => return true,
                None => return false,
            }
            let n = match stream.read(&mut buf) {
                Ok(0) => return true,
                Ok(n) => n,
                Err(e)
                    if matches!(
                        e.kind(),
                        std::io::ErrorKind::Interrupted | std::io::ErrorKind::WouldBlock
                    ) =>
                {
                    continue;
                }
                Err(_) => return true,
            };
            if stop.load(Ordering::Relaxed) || !append(kept, &buf[..n], cap) {
                return true;
            }
        }
    }

    pub(super) fn impl_nonblocking<S: AsFd>(stream: &S) -> bool {
        nonblocking(stream)
    }

    pub(super) fn impl_poll_readiness<S: AsFd>(
        stream: &S,
        wake: &Waiter,
    ) -> rustix::io::Result<Readiness> {
        poll_readiness(stream, wake)
    }
}

#[cfg(windows)]
mod windows {
    use super::{DrainRead, append};
    use std::sync::Mutex;
    use std::sync::atomic::{AtomicBool, Ordering};

    pub(crate) struct Stopper {
        event: event::Event,
    }

    impl Stopper {
        pub(crate) fn signal(&mut self) {
            self.event.signal();
        }
    }

    pub(crate) struct Waiter {
        stop: event::Event,
        read: event::Event,
    }

    pub(crate) fn channel() -> Option<(Stopper, Waiter)> {
        let stop = event::Event::new(true).ok()?;
        let shared = stop.try_clone().ok()?;
        let read = event::Event::new(true).ok()?;
        Some((Stopper { event: stop }, Waiter { stop: shared, read }))
    }

    pub(super) fn drain<R: DrainRead>(
        stream: &mut R,
        wake: Waiter,
        stop: &AtomicBool,
        kept: &Mutex<Vec<u8>>,
        cap: usize,
    ) -> bool {
        let Some(handle) = stream.pipe_handle() else {
            return false;
        };
        let mut buf = [0u8; 8192];
        loop {
            if stop.load(Ordering::Relaxed) {
                return true;
            }
            match overlapped::read(handle, &wake, &mut buf) {
                overlapped::Read::Bytes(0) => return true,
                overlapped::Read::Bytes(n) => {
                    if stop.load(Ordering::Relaxed) || !append(kept, &buf[..n], cap) {
                        return true;
                    }
                }
                overlapped::Read::End | overlapped::Read::Stop | overlapped::Read::Error => {
                    return true;
                }
            }
        }
    }

    #[expect(
        unsafe_code,
        reason = "Windows overlapped pipe I/O is only available through Win32"
    )]
    mod event {
        use std::io;
        use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle, RawHandle};
        use windows_sys::Win32::System::Threading::{CreateEventW, SetEvent};

        pub(super) struct Event {
            handle: OwnedHandle,
        }

        impl Event {
            pub(super) fn new(manual_reset: bool) -> io::Result<Self> {
                // SAFETY: null attributes and name create a private event; the returned handle is
                // owned here and wrapped exactly once.
                let raw = unsafe {
                    CreateEventW(
                        std::ptr::null(),
                        i32::from(manual_reset),
                        0,
                        std::ptr::null(),
                    )
                };
                if raw.is_null() {
                    Err(io::Error::last_os_error())
                } else {
                    // SAFETY: `raw` is a new owned event handle.
                    Ok(Self {
                        handle: unsafe { OwnedHandle::from_raw_handle(raw as RawHandle) },
                    })
                }
            }

            pub(super) fn try_clone(&self) -> io::Result<Self> {
                Ok(Self {
                    handle: self.handle.try_clone()?,
                })
            }

            pub(crate) fn signal(&mut self) {
                // SAFETY: the event handle is valid while `self` is alive.
                let _ = unsafe { SetEvent(self.raw()) };
            }

            pub(super) fn raw(&self) -> windows_sys::Win32::Foundation::HANDLE {
                self.handle.as_raw_handle() as _
            }
        }
    }

    #[expect(
        unsafe_code,
        reason = "Windows overlapped pipe I/O is only available through Win32"
    )]
    mod overlapped {
        use super::Waiter;
        use std::io;
        use windows_sys::Win32::Foundation::{
            ERROR_BROKEN_PIPE, ERROR_IO_PENDING, GetLastError, WAIT_OBJECT_0,
        };
        use windows_sys::Win32::Storage::FileSystem::ReadFile;
        use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
        use windows_sys::Win32::System::Threading::{
            INFINITE, ResetEvent, WaitForMultipleObjects, WaitForSingleObject,
        };

        pub(super) enum Read {
            Bytes(usize),
            End,
            Stop,
            Error,
        }

        struct PendingRead {
            overlapped: OVERLAPPED,
            buffer: Box<[u8]>,
        }

        fn last_error() -> io::Error {
            // SAFETY: only reads this thread's last Win32 error.
            io::Error::from_raw_os_error(unsafe { GetLastError() } as i32)
        }

        fn completed(
            handle: windows_sys::Win32::Foundation::HANDLE,
            overlapped: &mut OVERLAPPED,
        ) -> Result<usize, io::Error> {
            let mut bytes = 0;
            // SAFETY: the operation using this OVERLAPPED completed, and both it and the read
            // buffer remain alive for the duration of this call.
            if unsafe { GetOverlappedResult(handle, overlapped, &mut bytes, 0) } == 0 {
                return Err(last_error());
            }
            Ok(bytes as usize)
        }

        fn completed_read(
            handle: windows_sys::Win32::Foundation::HANDLE,
            pending_buffer: &[u8],
            overlapped: &mut OVERLAPPED,
            buf: &mut [u8],
        ) -> Read {
            match completed(handle, overlapped) {
                Ok(0) => Read::End,
                Ok(n) => {
                    let n = n.min(buf.len()).min(pending_buffer.len());
                    buf[..n].copy_from_slice(&pending_buffer[..n]);
                    Read::Bytes(n)
                }
                Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Read::End,
                Err(_) => Read::Error,
            }
        }

        /// Cancels a pending operation and observes its completion. False means completion could
        /// not be observed; callers must not release the operation's memory in that case.
        fn cancel_and_wait(
            handle: windows_sys::Win32::Foundation::HANDLE,
            wake: &Waiter,
            overlapped: &mut OVERLAPPED,
        ) -> bool {
            // SAFETY: cancellation is requested on the reader thread, the same thread that issued
            // the overlapped read.
            let _ = unsafe { CancelIoEx(handle, overlapped) };
            // The OVERLAPPED and buffer cannot be dropped until the kernel reports completion,
            // including completion as cancelled. A successful wait on the operation's event is
            // what observes that completion here.
            // SAFETY: the read event belongs to this pending operation.
            if unsafe { WaitForSingleObject(wake.read.raw(), INFINITE) } != WAIT_OBJECT_0 {
                return false;
            }
            let mut bytes = 0;
            // SAFETY: completion has been observed; drain its status before reusing the memory.
            let _ = unsafe { GetOverlappedResult(handle, overlapped, &mut bytes, 0) };
            true
        }

        pub(super) fn read(
            handle: std::os::windows::io::RawHandle,
            wake: &Waiter,
            buf: &mut [u8],
        ) -> Read {
            let handle = handle as windows_sys::Win32::Foundation::HANDLE;
            // SAFETY: the read event is valid and manually reset before it is reused.
            let _ = unsafe { ResetEvent(wake.read.raw()) };
            let mut pending = Box::new(PendingRead {
                overlapped: OVERLAPPED {
                    hEvent: wake.read.raw(),
                    ..OVERLAPPED::default()
                },
                buffer: vec![0; buf.len()].into_boxed_slice(),
            });
            let len = pending.buffer.len().min(u32::MAX as usize) as u32;
            // SAFETY: the buffer and OVERLAPPED are inside `pending`, which stays alive until
            // completion is observed below; on the rare path where completion cannot be observed,
            // `pending` is leaked rather than released under the kernel. The handle is Rust's
            // child-process pipe, which is opened for overlapped I/O.
            let began = unsafe {
                ReadFile(
                    handle,
                    pending.buffer.as_mut_ptr(),
                    len,
                    std::ptr::null_mut(),
                    &mut pending.overlapped,
                )
            };
            if began != 0 {
                return completed_read(handle, &pending.buffer, &mut pending.overlapped, buf);
            }
            if last_error().raw_os_error() != Some(ERROR_IO_PENDING as i32) {
                return Read::Error;
            }
            let handles = [wake.read.raw(), wake.stop.raw()];
            // SAFETY: both handles are valid events that outlive this wait.
            let ready = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
            if ready == WAIT_OBJECT_0 {
                return completed_read(handle, &pending.buffer, &mut pending.overlapped, buf);
            }
            if ready == WAIT_OBJECT_0 + 1 && cancel_and_wait(handle, wake, &mut pending.overlapped)
            {
                return Read::Stop;
            }
            if ready != WAIT_OBJECT_0 + 1 {
                // Even a failed wait leaves the operation pending until cancellation completes,
                // so observe that completion before this memory can be dropped.
                if cancel_and_wait(handle, wake, &mut pending.overlapped) {
                    return Read::Error;
                }
            }
            // Completion could not be observed. Leak this one operation rather than let the
            // kernel write through memory Rust has released.
            std::mem::forget(pending);
            Read::Error
        }
    }
}

macro_rules! interruptible_child_stream {
    ($ty:ty) => {
        impl DrainRead for $ty {
            fn interruptible(&self) -> bool {
                true
            }

            #[cfg(unix)]
            fn make_nonblocking(&self) -> bool {
                unix::impl_nonblocking(self)
            }

            #[cfg(unix)]
            fn poll_readiness(
                &self,
                wake: &unix::Waiter,
            ) -> Option<rustix::io::Result<unix::Readiness>> {
                Some(unix::impl_poll_readiness(self, wake))
            }

            #[cfg(windows)]
            fn pipe_handle(&self) -> Option<std::os::windows::io::RawHandle> {
                use std::os::windows::io::AsRawHandle as _;
                Some(self.as_raw_handle())
            }
        }
    };
}

interruptible_child_stream!(std::process::ChildStdout);
interruptible_child_stream!(std::process::ChildStderr);

#[cfg(unix)]
impl DrainRead for std::io::PipeReader {
    fn interruptible(&self) -> bool {
        true
    }

    fn make_nonblocking(&self) -> bool {
        unix::impl_nonblocking(self)
    }

    fn poll_readiness(&self, wake: &unix::Waiter) -> Option<rustix::io::Result<unix::Readiness>> {
        Some(unix::impl_poll_readiness(self, wake))
    }
}

#[cfg(windows)]
impl DrainRead for std::io::PipeReader {}
