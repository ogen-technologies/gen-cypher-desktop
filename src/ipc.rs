use crate::error::*;

use std::{
    io::{Read, Write},
    os::{
        fd::{FromRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use zeroize::Zeroize;

const SECRET_PAGE: usize = 4096;
const SECRET_BYTES: usize = crate::abi::PASSWORD_MAX as usize + 1;
const _: () = assert!(SECRET_BYTES <= SECRET_PAGE);
pub struct Password(*mut u8);
// The mapping has one owner, no exposed aliases and no thread-affine resources.
unsafe impl Send for Password {}
impl Password {
    pub fn new() -> Result<Self> {
        // One private, page-aligned mapping prevents an adjacent allocation
        // from being unlocked when this password is dropped.
        unsafe {
            let p = libc::mmap(
                std::ptr::null_mut(),
                SECRET_PAGE,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            check(p != libc::MAP_FAILED, LIMIT)?;
            if libc::mlock(p, SECRET_PAGE) != 0
                || libc::madvise(p, SECRET_PAGE, libc::MADV_DONTDUMP) != 0
                // A desktop helper forked while a prompt is open must see
                // only zeros, including in the interval before exec.
                || libc::madvise(p, SECRET_PAGE, libc::MADV_WIPEONFORK) != 0
            {
                libc::munmap(p, SECRET_PAGE);
                return Err(Error("Impossible de verrouiller la mémoire sensible."));
            }
            Ok(Self(p.cast()))
        }
    }
    pub fn buffer(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.0, SECRET_BYTES) }
    }
    pub fn bytes(&mut self) -> &[u8] {
        self.buffer().split(|b| *b == 0).next().unwrap_or(&[])
    }
}
impl Drop for Password {
    fn drop(&mut self) {
        unsafe {
            std::slice::from_raw_parts_mut(self.0, SECRET_PAGE).zeroize();
            libc::munmap(self.0.cast(), SECRET_PAGE);
        }
    }
}
const REQUEST_LIMIT: usize = 4 * 1024 * 1024;
// Large profiles and multiple open catalogs share a single bounded snapshot.
const STATE_LIMIT: usize = 8 * 1024 * 1024;
pub fn send(out: &mut UnixStream, body: &[u8]) -> Result<()> {
    send_limited(out, body, REQUEST_LIMIT)
}
pub fn send_state(out: &mut UnixStream, body: &[u8]) -> Result<()> {
    send_limited(out, body, STATE_LIMIT)
}
fn send_limited(out: &mut UnixStream, body: &[u8], limit: usize) -> Result<()> {
    check(body.len() <= limit, LIMIT)?;
    out.write_all(&(body.len() as u32).to_be_bytes())?;
    out.write_all(body)?;
    Ok(())
}
pub fn read(input: &mut UnixStream) -> Result<Vec<u8>> {
    read_limited(input, REQUEST_LIMIT)
}
pub fn read_event(input: &mut UnixStream) -> Result<Vec<u8>> {
    read_limited(input, STATE_LIMIT)
}
fn read_limited(input: &mut UnixStream, limit: usize) -> Result<Vec<u8>> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let len = u32::from_be_bytes(size) as usize;
    check(len <= limit, LIMIT)?;
    let mut data = vec![0; len];
    input.read_exact(&mut data)?;
    Ok(data)
}
pub fn process(arg: &str) -> Result<(Child, UnixStream)> {
    let (parent, child) = UnixStream::pair()?;
    let mut cmd = Command::new("/proc/self/exe");
    cmd.arg(arg)
        .stdin(OwnedFd::from(child))
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    for (name, _) in std::env::vars_os() {
        let key = name.to_string_lossy();
        if key.starts_with("GST_")
            || key.starts_with("TSS2_")
            || key.starts_with("WEBKIT_")
            || key.ends_with("_PROXY")
        {
            cmd.env_remove(name);
        }
    }
    cmd.env("TSS2_LOG", "all+none");
    Ok((cmd.spawn()?, parent))
}

/// After revoking the channel, allow normal cleanup (including Drop and
/// clipboard withdrawal) only for a bounded time. Always reap our own child.
pub fn reap(child: &mut Child, grace: Duration) {
    let start = Instant::now();
    while start.elapsed() < grace {
        match child.try_wait() {
            Ok(Some(_)) => return,
            Ok(None) => std::thread::sleep(Duration::from_millis(10)),
            Err(_) => break,
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

pub fn channel() -> Result<UnixStream> {
    // Only the socketpair inherited as stdin is accepted, never a named socket.
    let mut peer = libc::ucred {
        pid: 0,
        uid: 0,
        gid: 0,
    };
    let mut len = std::mem::size_of_val(&peer) as libc::socklen_t;
    unsafe {
        check(
            libc::getsockopt(
                0,
                libc::SOL_SOCKET,
                libc::SO_PEERCRED,
                (&mut peer as *mut libc::ucred).cast(),
                &mut len,
            ) == 0
                && peer.pid == libc::getppid()
                && peer.uid == libc::geteuid(),
            INVALID,
        )?;
        for (attr, expected) in [
            (libc::SO_TYPE, libc::SOCK_STREAM),
            (libc::SO_DOMAIN, libc::AF_UNIX),
        ] {
            let mut value = 0i32;
            len = 4;
            check(
                libc::getsockopt(
                    0,
                    libc::SOL_SOCKET,
                    attr,
                    (&mut value as *mut i32).cast(),
                    &mut len,
                ) == 0
                    && value == expected,
                INVALID,
            )?;
        }
        check(
            libc::fcntl(0, libc::F_SETFD, libc::FD_CLOEXEC) == 0,
            INVALID,
        )?;
        let socket = UnixStream::from_raw_fd(0);
        check(
            socket.local_addr()?.is_unnamed() && socket.peer_addr()?.is_unnamed(),
            INVALID,
        )?;
        Ok(socket)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transit_page_is_locked_excluded_from_dumps_and_wiped_on_fork() {
        let page = Password::new().unwrap();
        let address = page.0 as usize;
        // Check the kernel's flags for this test allocation only.
        let maps = std::fs::read_to_string("/proc/self/smaps").unwrap();
        let mut lines = maps.lines();
        lines
            .find(|line| {
                let Some((lo, hi)) = line
                    .split_whitespace()
                    .next()
                    .and_then(|r| r.split_once('-'))
                else {
                    return false;
                };
                usize::from_str_radix(lo, 16).is_ok_and(|lo| lo <= address)
                    && usize::from_str_radix(hi, 16).is_ok_and(|hi| address + SECRET_PAGE <= hi)
            })
            .expect("missing transit page");
        let flags = lines.find(|line| line.starts_with("VmFlags:")).unwrap();
        for expected in ["lo", "dd", "wf"] {
            assert!(
                flags.split_whitespace().any(|flag| flag == expected),
                "{expected}"
            );
        }
    }
}
