use crate::protection::FileKey;
use crate::{
    abi,
    error::*,
    files::{Buffer, Reader, Report, SIZE},
    ipc,
};
use rayon::prelude::*;
use std::{
    fs::File,
    io::{Read, Write},
    os::{fd::AsRawFd, unix::net::UnixStream},
    sync::{
        Condvar, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use zeroize::Zeroizing;
pub const ISOLATION_ERROR: Error =
    Error("Les protections de la visionneuse ne sont pas confirmées. Aperçu bloqué.");
pub const LOCK_REQUEST: Error = Error("Verrouillage depuis la consultation.");
unsafe extern "C" {
    fn gcd_view_init(kind: i32) -> i32;
    fn gcd_view(kind: i32, bytes: *const u8, len: u64, width: u32, height: u32) -> i32;
}
fn kind(b: &[u8]) -> Result<u8> {
    if b.starts_with(b"%PDF-") {
        return Ok(2);
    }
    if b.starts_with(b"\x89PNG\r\n\x1a\n")
        || b.starts_with(b"\xff\xd8\xff")
        || b.starts_with(b"GIF87a")
        || b.starts_with(b"GIF89a")
        || (b.starts_with(b"RIFF") && b.get(8..12) == Some(b"WEBP"))
    {
        return Ok(1);
    }
    if b.get(4..8) == Some(b"ftyp")
        || b.starts_with(b"\x1a\x45\xdf\xa3")
        || b.starts_with(b"fLaC")
        || b.starts_with(b"ID3")
        || b.starts_with(b"OggS")
        || b.starts_with(b"RIFF")
        || b.len() > 1 && b[0] == 255 && (b[1] & 224) == 224
    {
        return Ok(3);
    }
    check(
        !b.contains(&0)
            && std::str::from_utf8(b)
                .err()
                .is_none_or(|e| e.error_len().is_none()),
        Error("Aperçu indisponible pour ce format. Vous pouvez restaurer une copie."),
    )?;
    Ok(0)
}
fn alive(cancel: &AtomicBool) -> Result<()> {
    check(!cancel.load(Ordering::Acquire), CANCEL)
}
fn readable(io: &UnixStream, cancel: &AtomicBool) -> Result<()> {
    let mut fd = libc::pollfd {
        fd: io.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    loop {
        alive(cancel)?;
        let r = unsafe { libc::poll(&mut fd, 1, 100) };
        if r > 0 {
            return Ok(());
        }
        if r < 0 {
            return Err(CANCEL);
        }
    }
}
fn viewer_signal(pos: u64, length: u64, report: &Report) -> Result<()> {
    match i32::try_from(pos).map_err(|_| INVALID)? {
        abi::VIEWER_INPUT => report("viewerInput", length, length),
        abi::VIEWER_LOCK => Err(LOCK_REQUEST),
        abi::VIEWER_ALIVE => report("viewerHeartbeat", length, length),
        _ => Err(INVALID),
    }
}

// The viewer can request ranges only from this already authorized file.
// Each segment has been fully authenticated before entering the cache.
fn stream(
    io: &mut UnixStream,
    reader: &Reader,
    first: Buffer,
    cancel: &AtomicBool,
    progress: &Report,
) -> Result<()> {
    let state = Mutex::new((
        0usize,
        false,
        std::collections::BTreeMap::from([(0, Ok(first))]),
    ));
    let event = Condvar::new();
    let width = rayon::current_num_threads().clamp(2, 12);
    std::thread::scope(|s| {
        s.spawn(|| {
            let shared = &state;
            let mut state = shared.lock().unwrap();
            while !state.1 {
                let base = state.0;
                let end = (base + width).min(reader.count());
                state
                    .2
                    .retain(|i, _| *i >= base.saturating_sub(2) && *i < end);
                let next = (base..end)
                    .filter(|i| !state.2.contains_key(i))
                    .collect::<Vec<_>>();
                if next.is_empty() {
                    state = event.wait(state).unwrap();
                    continue;
                }
                drop(state);
                let output: Vec<_> = next.par_iter().map(|&i| (i, reader.segment(i))).collect();
                state = shared.lock().unwrap();
                state.2.extend(output);
                event.notify_all();
            }
        });
        let result = (|| -> Result<()> {
            loop {
                readable(io, cancel)?;
                let mut range = [0u8; abi::CONTROL_BYTES as usize];
                if io.read_exact(&mut range).is_err() {
                    return Ok(());
                }
                let pos = u64::from_be_bytes(range[..8].try_into().unwrap());
                let len = u32::from_be_bytes(range[8..].try_into().unwrap()) as usize;
                if len == 0 {
                    viewer_signal(pos, reader.len, progress)?;
                    continue;
                }
                check(pos < reader.len && len > 0 && len <= SIZE, INVALID)?;
                let idx = pos as usize / SIZE;
                let skip = pos as usize % SIZE;
                let mut data = state.lock().unwrap();
                data.0 = idx;
                event.notify_all();
                while !data.2.contains_key(&idx) {
                    alive(cancel)?;
                    data = event
                        .wait_timeout(data, Duration::from_millis(100))
                        .unwrap()
                        .0;
                }
                let block = data.2[&idx].as_ref().map_err(|e| *e)?;
                let count = len.min(block.len() - skip);
                io.write_all(&(count as u32).to_be_bytes())?;
                io.write_all(&block[skip..skip + count])?;
            }
        })();
        state.lock().unwrap().1 = true;
        event.notify_all();
        result
    })
}
/// Only non-streamed previews authenticate every segment before display.
pub fn present(f: &File, x: &FileKey, progress: &Report, cancel: &AtomicBool) -> Result<bool> {
    check(crate::isolation::landlock_abi() >= 8, PREVIEW)?;
    let reader = Reader::new(f, x, progress)?;
    progress("preview", 0, reader.len)?;
    let first = if reader.count() > 0 {
        reader.segment(0)?
    } else {
        Zeroizing::new(Vec::new())
    };
    let format = kind(&first)?;
    let mut body = first;
    if format != 3 {
        check(
            reader.len <= if format == 0 { 8 << 20 } else { 64 << 20 },
            Error("Ce document dépasse la limite de l’aperçu en mémoire."),
        )?;
        let mut doc = Zeroizing::new(Vec::with_capacity(reader.len as usize));
        doc.extend_from_slice(&body);
        for start in (1..reader.count()).step_by(12) {
            let next: Vec<Buffer> = (start..(start + 12).min(reader.count()))
                .into_par_iter()
                .map(|i| reader.segment(i))
                .collect::<Result<_>>()?;
            for b in next {
                doc.extend_from_slice(&b);
            }
            progress("preview", doc.len() as u64, reader.len)?;
        }
        check(
            format != 0 || (!doc.contains(&0) && std::str::from_utf8(&doc).is_ok()),
            INVALID,
        )?;
        body = doc;
    }
    let (mut child, mut io) = ipc::process("--viewer")?;
    let result = (|| -> Result<()> {
        io.set_write_timeout(Some(Duration::from_secs(3)))?;
        io.set_read_timeout(Some(Duration::from_secs(2)))?;
        io.write_all(&[format])?;
        io.write_all(&reader.len.to_be_bytes())?;
        // Do not place any plaintext on the channel until all threads of the
        // renderer have entered their sandbox.
        let mut ack = [0u8; 1];
        start_handshake(&mut io, &mut ack, cancel)?;
        // This is the first point at which the UI can report an isolated viewer.
        progress("view", reader.len, reader.len)?;
        if format == 3 {
            stream(&mut io, &reader, body, cancel, progress)?;
        } else {
            for chunk in body.chunks(SIZE) {
                alive(cancel)?;
                io.write_all(chunk)?;
            }
            drop(body);
            loop {
                readable(&io, cancel)?;
                let mut control = [0u8; abi::CONTROL_BYTES as usize];
                if io.read_exact(&mut control).is_err() {
                    break;
                }
                check(control[8..] == [0; 4], INVALID)?;
                viewer_signal(
                    u64::from_be_bytes(control[..8].try_into().unwrap()),
                    reader.len,
                    progress,
                )?;
            }
        }
        loop {
            alive(cancel)?;
            if let Some(code) = child.try_wait()? {
                return check(
                    code.success(),
                    Error("Lecture impossible. Vérifiez le format et les codecs installés."),
                );
            }
            std::thread::sleep(Duration::from_millis(90));
        }
    })();
    if result.is_err() {
        let _ = child.kill();
        let _ = child.wait();
    }
    result.map(|()| format != 3)
}
fn start_handshake(io: &mut UnixStream, ack: &mut [u8; 1], cancel: &AtomicBool) -> Result<()> {
    let deadline = std::time::Instant::now() + Duration::from_secs(15);
    io.set_read_timeout(Some(Duration::from_millis(150)))?;
    let error = ISOLATION_ERROR;
    loop {
        alive(cancel)?;
        check(std::time::Instant::now() < deadline, error)?;
        match io.read_exact(ack) {
            Ok(()) => break,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                ) =>
            {
                continue;
            }
            Err(_) => return Err(error),
        }
    }
    io.set_read_timeout(Some(Duration::from_secs(2)))?;
    check(ack[0] == 1, error)
}
pub fn start() -> Result<()> {
    let mut io = ipc::channel()?;
    let mut head = [0; 9];
    io.read_exact(&mut head)?;
    let len = u64::from_be_bytes(head[1..].try_into().unwrap());
    check(head[0] <= 3 && (head[0] == 3 || len <= 64 << 20), INVALID)?;
    // Check open descriptors before Landlock removes /proc access.
    check(crate::isolation::local_descriptors(), ISOLATION_ERROR)?;
    check(
        unsafe { gcd_view_init(head[0].into()) } == 0 && crate::isolation::sockets_blocked(),
        ISOLATION_ERROR,
    )?;
    io.write_all(&[1])?;
    let mut doc = Zeroizing::new(Vec::new());
    if head[0] != 3 {
        doc.resize(len as usize + 1, 0);
        io.read_exact(&mut doc[..len as usize])?;
    }
    let mut width = 0;
    let mut height = 0;
    if head[0] == 1 {
        let mut reader = image::ImageReader::new(std::io::Cursor::new(&doc[..len as usize]))
            .with_guessed_format()?;
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(16384);
        limits.max_image_height = Some(16384);
        limits.max_alloc = Some(192 << 20);
        reader.limits(limits);
        let image = reader.decode().map_err(|_| INVALID)?;
        (width, height) = (image.width(), image.height());
        check(u64::from(width) * u64::from(height) <= 40_000_000, LIMIT)?;
        doc = Zeroizing::new(image.into_rgba8().into_raw());
    }
    let code = unsafe {
        gcd_view(
            head[0].into(),
            doc.as_ptr(),
            if head[0] == 1 { doc.len() as u64 } else { len },
            width,
            height,
        )
    };
    check(code == 0, INVALID)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_physical_input_extends_idle_time() {
        let signals = std::cell::RefCell::new(Vec::new());
        let report = |event: &str, _, _| {
            signals.borrow_mut().push(event.to_string());
            Ok(())
        };
        assert_eq!(viewer_signal(abi::VIEWER_ALIVE as u64, 10, &report), Ok(()));
        assert_eq!(viewer_signal(abi::VIEWER_INPUT as u64, 10, &report), Ok(()));
        assert_eq!(
            viewer_signal(abi::VIEWER_LOCK as u64, 10, &report),
            Err(LOCK_REQUEST)
        );
        assert_eq!(viewer_signal(3, 10, &report), Err(INVALID));
        assert_eq!(viewer_signal(u64::MAX, 10, &report), Err(INVALID));
        assert_eq!(*signals.borrow(), ["viewerHeartbeat", "viewerInput"]);
    }
}
