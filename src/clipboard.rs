//! An isolated single-use clipboard owner. Only a native confirmation authorizes
//! publication. The engine can revoke the offer by closing the private socket.
use super::{ISOLATION_ERROR, LOCK_REQUEST, alive, readable, start_handshake};
use crate::{
    abi,
    error::*,
    files::{Buffer, FILE_SUFFIX, Report, SIZE},
    ipc,
};
use std::{
    ffi::{CString, c_char},
    io::{Read, Write},
    net::Shutdown,
    os::unix::net::UnixStream,
    path::Path,
    process::Child,
    sync::atomic::AtomicBool,
    time::{Duration, Instant},
};
use zeroize::Zeroizing;

unsafe extern "C" {
    fn gcd_copy_document(format: i32, data: *mut u8, len: u64, name: *const c_char) -> i32;
}
const UNAVAILABLE: Error = Error(
    "Copie impossible. Vérifiez le texte UTF-8 ou les droits de copie du PDF et la limite de 8 Mio de texte.",
);
const LIFETIME: Duration = Duration::from_millis(abi::COPY_LIFETIME_MS as u64);

// The suffix is a UI hint only. The owner checks the entire actual document.
pub(crate) fn format(path: &Path, encrypted: bool) -> Option<i32> {
    let name = path.file_name()?.to_string_lossy().to_lowercase();
    let name = if encrypted {
        name.strip_suffix(FILE_SUFFIX)
            .or_else(|| name.strip_suffix(".krypted"))
            .unwrap_or(&name)
    } else {
        &name
    };
    match name.rsplit_once('.').map(|(_, ext)| ext) {
        Some("pdf") => Some(abi::COPY_PDF),
        None
        | Some(
            "txt" | "text" | "md" | "mdx" | "rst" | "org" | "log" | "csv" | "tsv" | "json"
            | "jsonl" | "ndjson" | "yaml" | "yml" | "xml" | "toml" | "conf" | "cfg" | "ini" | "env"
            | "properties" | "sh" | "zsh" | "bash" | "fish" | "sql" | "py" | "js" | "mjs" | "ts"
            | "jsx" | "tsx" | "vue" | "rb" | "c" | "h" | "cpp" | "hpp" | "go" | "java" | "rs"
            | "css" | "scss" | "html" | "htm" | "svg" | "srt" | "vtt" | "pem" | "asc" | "pub"
            | "key",
        ) => Some(abi::COPY_TEXT),
        _ => None,
    }
}
pub(crate) fn size(format: i32, len: u64) -> Result<usize> {
    let max = match format {
        abi::COPY_TEXT => abi::COPY_LIMIT as u64,
        abi::COPY_PDF => 64 << 20,
        _ => return Err(INVALID),
    };
    check(
        len > 0,
        Error("Ce fichier ne contient aucun texte à copier."),
    )?;
    check(
        len <= max,
        Error("Copie limitée à 8 Mio de texte et aux PDF de 64 Mio maximum."),
    )?;
    Ok(len as usize)
}
fn validate(format: i32, body: &[u8]) -> Result<()> {
    size(format, body.len() as u64)?;
    check(
        if format == abi::COPY_PDF {
            body.starts_with(b"%PDF-")
        } else {
            !body.starts_with(b"%PDF-") && !body.contains(&0) && std::str::from_utf8(body).is_ok()
        },
        UNAVAILABLE,
    )
}

pub(crate) struct Lease {
    owner: Child,
    io: UnixStream,
    since: Instant,
}
impl Drop for Lease {
    fn drop(&mut self) {
        let _ = self.io.shutdown(Shutdown::Both);
        ipc::reap(&mut self.owner, Duration::from_millis(100));
    }
}
impl Lease {
    pub fn live(&mut self) -> bool {
        self.since.elapsed() < LIFETIME && matches!(self.owner.try_wait(), Ok(None))
    }
    pub fn remaining_ms(&self) -> u64 {
        LIFETIME.saturating_sub(self.since.elapsed()).as_millis() as u64
    }
}

pub(super) fn receive(mut io: UnixStream, format: i32, len: u64) -> Result<()> {
    let n = size(format, len)?;
    let mut header = [0; 2];
    io.read_exact(&mut header)?;
    let count = usize::from(u16::from_be_bytes(header));
    check((1..=1024).contains(&count), INVALID)?;
    let mut name = vec![0; count];
    io.read_exact(&mut name)?;
    let label = std::str::from_utf8(&name).map_err(|_| INVALID)?;
    check(crate::engine::display_text(label) == label, INVALID)?;
    let name = CString::new(name).map_err(|_| INVALID)?;
    let mut body = Zeroizing::new(vec![0; n + 1]);
    io.read_exact(&mut body[..n])?;
    validate(format, &body[..n])?;
    io.set_read_timeout(Some(Duration::from_secs(3)))?;
    // The native owner borrows the socket and clears this allocation before
    // entering its event loop. There is no renderer or WebKit clipboard bridge.
    check(
        unsafe { gcd_copy_document(format, body.as_mut_ptr(), len, name.as_ptr()) } == 0,
        UNAVAILABLE,
    )
}

pub(crate) fn copy(
    name: &str,
    format: i32,
    body: Buffer,
    cancel: &AtomicBool,
    progress: &Report,
    recheck: impl Fn() -> Result<()>,
) -> Result<Lease> {
    check(crate::isolation::landlock_abi() >= 8, PREVIEW)?;
    check((1..=1024).contains(&name.len()), INVALID)?;
    validate(format, &body)?;
    let len = body.len() as u64;
    let (owner, io) = ipc::process("--viewer")?;
    let mut lease = Lease {
        owner,
        io,
        since: Instant::now(),
    };
    let io = &mut lease.io;
    io.set_write_timeout(Some(Duration::from_secs(3)))?;
    io.write_all(&[format as u8])?;
    io.write_all(&len.to_be_bytes())?;
    start_handshake(io, &mut [0], cancel)?;
    progress("copyText", len, len)?;
    io.write_all(&(name.len() as u16).to_be_bytes())?;
    io.write_all(name.as_bytes())?;
    for chunk in body.chunks(SIZE) {
        alive(cancel)?;
        io.write_all(chunk)?;
    }
    drop(body);
    let mut approved = false;
    let mut last = Instant::now();
    loop {
        readable(io, cancel)?;
        let mut msg = [0];
        io.read_exact(&mut msg).map_err(|_| ISOLATION_ERROR)?;
        match msg[0] {
            b'H' if !approved && last.elapsed() >= Duration::from_secs(1) => {
                progress("viewerHeartbeat", len, len)?;
                last = Instant::now();
            }
            b'L' => return Err(LOCK_REQUEST),
            b'C' => return Err(CANCEL),
            b'E' => return Err(UNAVAILABLE),
            b'Y' if !approved => {
                recheck()?;
                crate::operation::checkpoint()?;
                io.write_all(b"Y")?;
                approved = true;
            }
            b'D' if approved => {
                alive(cancel)?;
                lease.since = Instant::now();
                return Ok(lease);
            }
            _ => return Err(INVALID),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn accepts_complete_utf8_and_pdf_only() {
        for name in ["a.TxT.gcypher", "b.md.krypted", "README", "notes.env"] {
            assert_eq!(format(Path::new(name), true), Some(abi::COPY_TEXT));
        }
        assert_eq!(
            format(Path::new("x.PDF.gcypher"), true),
            Some(abi::COPY_PDF)
        );
        assert_eq!(format(Path::new("x.jpg.gcypher"), true), None);
        for bytes in [&b"abc\0rest"[..], b"\xF0\x9F", b"", b"%PDF-"] {
            assert!(validate(abi::COPY_TEXT, bytes).is_err());
        }
        assert!(validate(abi::COPY_TEXT, "été\r\n\t🗝\n".as_bytes()).is_ok());
        assert!(size(abi::COPY_TEXT, (8 << 20) + 1).is_err());
        assert!(size(abi::COPY_PDF, (64 << 20) + 1).is_err());
    }
}
