use crate::error::*;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    os::{
        fd::{FromRawFd, OwnedFd},
        unix::net::UnixStream,
    },
    process::{Child, Command, Stdio},
};
use zeroize::Zeroize;

#[derive(Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Action {
    pub op: String,
    pub name: String,
    pub id: String,
    #[serde(rename = "keyBytes", skip_serializing_if = "Option::is_none")]
    pub key_bytes: Option<u16>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub profile: String,
}
impl Action {
    pub fn two_secrets(&self) -> bool {
        matches!(self.op.as_str(), "profileImport" | "profilePattern")
    }
}
#[derive(Serialize, Deserialize)]
pub struct Request {
    pub action: Action,
    pub paths: Vec<String>,
}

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
                4096,
                libc::PROT_READ | libc::PROT_WRITE,
                libc::MAP_PRIVATE | libc::MAP_ANONYMOUS,
                -1,
                0,
            );
            check(p != libc::MAP_FAILED, LIMIT)?;
            if libc::mlock(p, 4096) != 0 || libc::madvise(p, 4096, libc::MADV_DONTDUMP) != 0 {
                libc::munmap(p, 4096);
                return Err(Error("Impossible de verrouiller la mémoire sensible."));
            }
            Ok(Self(p.cast()))
        }
    }
    pub fn buffer(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.0, 1025) }
    }
    pub fn bytes(&mut self) -> &[u8] {
        self.buffer().split(|b| *b == 0).next().unwrap_or(&[])
    }
}
impl Drop for Password {
    fn drop(&mut self) {
        self.buffer().zeroize();
        unsafe {
            libc::munmap(self.0.cast(), 4096);
        }
    }
}
pub fn send(out: &mut UnixStream, body: &[u8]) -> Result<()> {
    check(body.len() <= 4 * 1024 * 1024, LIMIT)?;
    out.write_all(&(body.len() as u32).to_be_bytes())?;
    out.write_all(body)?;
    Ok(())
}
pub fn read(input: &mut UnixStream) -> Result<Vec<u8>> {
    let mut size = [0; 4];
    input.read_exact(&mut size)?;
    let len = u32::from_be_bytes(size) as usize;
    check(len <= 4 * 1024 * 1024, LIMIT)?;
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
