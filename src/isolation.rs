use crate::error::*;
use std::{
    collections::HashSet,
    fs, io,
    time::{Duration, Instant},
};
const UNSAFE: Error = Error("Les protections Linux requises sont indisponibles.");
unsafe extern "C" {
    fn gcd_restrict_desktop() -> i32;
    fn gcd_restrict_engine() -> i32;
}
pub fn init(child: bool) -> Result<()> {
    unsafe {
        libc::umask(0o077);
        let zero = libc::rlimit {
            rlim_cur: 0,
            rlim_max: 0,
        };
        check(
            libc::setrlimit(libc::RLIMIT_CORE, &zero) == 0
                && libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) == 0,
            UNSAFE,
        )?;
        if child {
            check(
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL, 0, 0, 0) == 0
                    && libc::getppid() > 1,
                UNSAFE,
            )?;
            check(
                libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) == 0,
                UNSAFE,
            )?;
        }
    }
    Ok(())
}
pub fn desktop() -> Result<Network> {
    // Must run before GTK, WebKit, engine creation or any application thread.
    check(
        unsafe { gcd_restrict_desktop() } == 0 && sockets_blocked(),
        UNSAFE,
    )?;
    Ok(Network::new())
}
pub fn engine() -> Result<()> {
    check(
        unsafe { gcd_restrict_engine() } == 0 && sockets_blocked(),
        UNSAFE,
    )?;
    let n =
        std::thread::available_parallelism().map_or(1, |n| n.get().saturating_sub(1).clamp(1, 12));
    rayon::ThreadPoolBuilder::new()
        .num_threads(n)
        .build_global()
        .map_err(|_| LIMIT)?;
    Ok(())
}
pub fn landlock_abi() -> u32 {
    // LANDLOCK_CREATE_RULESET_VERSION reports the runtime ABI, independently
    // of the kernel headers used to build the executable.
    unsafe { libc::syscall(libc::SYS_landlock_create_ruleset, 0, 0, 1).max(0) as u32 }
}
pub fn swap_disabled() -> bool {
    if fs::read_to_string("/proc/swaps").is_ok_and(|s| s.lines().count() == 1) {
        return true;
    }
    let Some(cgroup) = fs::read_to_string("/proc/self/cgroup").ok() else {
        return false;
    };
    let Some(path) = cgroup.trim().strip_prefix("0::/") else {
        return false;
    };
    let root = std::path::Path::new("/sys/fs/cgroup");
    root.join(path)
        .ancestors()
        .take_while(|p| p.starts_with(root))
        .any(|p| fs::read_to_string(p.join("memory.swap.max")).is_ok_and(|s| s.trim() == "0"))
}

// Probes never call connect, send, bind or DNS. Only our installed filter and
// the expected errno constitute evidence. Seccomp mode by itself says nothing
// about which system calls the active rules allow.
pub fn sockets_blocked() -> bool {
    unsafe {
        if libc::prctl(libc::PR_GET_NO_NEW_PRIVS, 0, 0, 0, 0) != 1
            || libc::prctl(libc::PR_GET_SECCOMP, 0, 0, 0, 0) != 2
        {
            return false;
        }
        for domain in [libc::AF_INET, libc::AF_INET6] {
            for kind in [libc::SOCK_STREAM, libc::SOCK_DGRAM] {
                let fd = libc::socket(domain, kind | libc::SOCK_CLOEXEC, 0);
                if fd >= 0 {
                    libc::close(fd);
                    return false;
                }
                if io::Error::last_os_error().raw_os_error() != Some(libc::EPERM) {
                    return false;
                }
            }
        }
    }
    true
}

fn socket_option(fd: i32, option: i32) -> io::Result<i32> {
    let mut value = 0i32;
    let mut size = size_of::<i32>() as libc::socklen_t;
    if unsafe {
        libc::getsockopt(
            fd,
            libc::SOL_SOCKET,
            option,
            (&mut value as *mut i32).cast(),
            &mut size,
        )
    } != 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(value)
}

// Seccomp cannot revoke an already-open socket. Check inherited descriptors
// before creating children. Never log descriptor names or filesystem paths.
pub fn local_descriptors() -> bool {
    let Ok(fds) = fs::read_dir("/proc/self/fd") else {
        return false;
    };
    for entry in fds {
        let Some(fd) = entry
            .ok()
            .and_then(|e| e.file_name().to_str()?.parse().ok())
        else {
            return false;
        };
        match socket_option(fd, libc::SO_DOMAIN) {
            Ok(libc::AF_UNIX) => (),
            Ok(libc::AF_NETLINK)
                if socket_option(fd, libc::SO_PROTOCOL).ok() == Some(libc::NETLINK_ROUTE) => {}
            Err(e) if e.raw_os_error() == Some(libc::ENOTSOCK) => (),
            _ => return false,
        }
    }
    true
}

fn status_field<'a>(status: &'a str, field: &str) -> Option<&'a str> {
    status
        .lines()
        .find_map(|line| line.strip_prefix(field))
        .map(str::trim)
}

// A filter installed with TSYNC before the first fork is inherited through
// fork/exec. Confirm both WebKit roles are actually in that tree, including
// through bubblewrap. A portal launch or incomplete /proc view is not proof.
fn webkit_covered() -> Option<bool> {
    let root = std::process::id();
    let mut seen = HashSet::new();
    let mut pending = vec![root];
    let (mut content, mut network) = (false, false);
    while let Some(pid) = pending.pop() {
        if !seen.insert(pid) {
            continue;
        }
        if seen.len() > 128 {
            return None;
        }
        let base = format!("/proc/{pid}");
        if pid != root {
            let status = fs::read_to_string(format!("{base}/status")).ok()?;
            if status_field(&status, "NoNewPrivs:") != Some("1")
                || status_field(&status, "Seccomp:") != Some("2")
            {
                return Some(false);
            }
            let name = status_field(&status, "Name:")?;
            // Linux task names can be truncated to 15 bytes.
            content |= name.starts_with("WebKitWebProces");
            network |= name.starts_with("WebKitNetworkPr");
        }
        for task in fs::read_dir(format!("{base}/task")).ok()? {
            let children = fs::read_to_string(task.ok()?.path().join("children")).ok()?;
            for child in children.split_ascii_whitespace() {
                if pending.len() >= 128 {
                    return None;
                }
                pending.push(child.parse::<u32>().ok()?);
            }
        }
    }
    Some(content && network)
}

#[repr(i32)]
#[derive(Clone, Copy, PartialEq, Debug, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Checking,
    Isolated,
    Partial,
    Unavailable,
}

#[derive(Clone, Copy, PartialEq)]
enum Check {
    Pending,
    Verified,
    Failed,
}

#[derive(Clone, Copy, PartialEq)]
struct Evidence {
    desktop: bool,
    local_fds: bool,
    webkit: bool,
    engine: Check,
    engine_fds: bool,
    viewer: Check,
    authorizing: bool,
}
impl Evidence {
    fn level(self) -> Level {
        if !self.desktop || self.engine == Check::Failed || self.viewer == Check::Failed {
            Level::Unavailable
        } else if self.engine == Check::Pending {
            Level::Checking
        } else if !self.webkit || !self.local_fds || !self.engine_fds || self.authorizing {
            Level::Partial
        } else {
            Level::Isolated
        }
    }
    fn report(self) -> NetworkReport {
        let level = self.level();
        let label = match level {
            Level::Checking => "Traitement local",
            Level::Isolated => "Réseau isolé",
            Level::Partial => "Isolation partielle",
            Level::Unavailable => "Isolation indisponible",
        };
        let mut lines = vec![
            if self.desktop {
                "Interface GTK · seccomp vérifié"
            } else {
                "Interface GTK · échec du contrôle réseau"
            },
            if self.webkit && self.desktop {
                "WebKit · filtre hérité par le rendu et le réseau"
            } else {
                "WebKit · couverture des processus non confirmée"
            },
            match self.engine {
                Check::Verified => "Moteur · seccomp vérifié",
                Check::Failed => "Moteur · protection non confirmée",
                Check::Pending => "Moteur · vérification en cours",
            },
            match self.viewer {
                Check::Verified => "Visionneuse · seccomp et Landlock actifs",
                Check::Failed => "Visionneuse · isolation non confirmée, aperçu bloqué",
                Check::Pending => "Visionneuse · contrôlée avant chaque aperçu",
            },
        ];
        if !self.local_fds || !self.engine_fds {
            lines.push("Socket déjà ouverte ou contrôle des accès incomplet");
        }
        if self.authorizing {
            lines.push("Autorisation TPM · outil système externe en cours");
        }
        let scope = match level {
            Level::Checking => "Vérification locale en cours, sans connexion à Internet.",
            Level::Isolated => {
                "Ouverture de sockets IPv4 et IPv6 bloquée. Les échanges locaux restent possibles. Les services du bureau ne sont pas couverts."
            }
            Level::Partial => {
                "La vérification ne couvre pas tous les accès. Un processus peut encore communiquer avec le réseau."
            }
            Level::Unavailable => {
                "L’isolation réseau de l’ensemble de l’application ne peut pas être confirmée."
            }
        };
        NetworkReport {
            webkit: self.webkit,
            engine: self.engine == Check::Verified && self.engine_fds,
            viewer: self.viewer == Check::Verified,
            viewer_failed: self.viewer == Check::Failed,
            level,
            label,
            lines,
            scope,
        }
    }
}
#[derive(serde::Serialize)]
pub struct NetworkReport {
    pub webkit: bool,
    pub engine: bool,
    pub viewer: bool,
    #[serde(rename = "viewerFailed")]
    pub viewer_failed: bool,
    pub level: Level,
    pub label: &'static str,
    pub lines: Vec<&'static str>,
    pub scope: &'static str,
}

pub struct Network {
    initial_fds: bool,
    evidence: Evidence,
    previous: Option<Evidence>,
    sampled: Option<Instant>,
}
impl Network {
    fn new() -> Self {
        let initial_fds = local_descriptors();
        Self {
            initial_fds,
            evidence: Evidence {
                desktop: true,
                local_fds: initial_fds,
                webkit: false,
                engine: Check::Pending,
                engine_fds: true,
                viewer: Check::Pending,
                authorizing: false,
            },
            sampled: None,
            previous: None,
        }
    }
    pub fn engine_stopped(&mut self) {
        self.evidence.engine = Check::Failed;
        self.evidence.viewer = Check::Pending;
    }
    pub fn observe(&mut self, event: &serde_json::Value) {
        match event["kind"].as_str() {
            Some("state") => {
                self.evidence.engine = if event["networkVerified"] == true {
                    Check::Verified
                } else {
                    Check::Failed
                };
                self.evidence.engine_fds = event["localDescriptors"] == true;
                if event["viewerIsolationFailed"] == true {
                    self.evidence.viewer = Check::Failed;
                } else if self.evidence.viewer == Check::Verified {
                    self.evidence.viewer = Check::Pending;
                }
            }
            Some("progress") if event["phase"] == "view" || event["phase"] == "copyText" => {
                self.evidence.viewer = Check::Verified
            }
            Some("fatal") => self.engine_stopped(),
            _ => (),
        }
    }
    pub fn refresh(&mut self, authorizing: bool) -> Option<NetworkReport> {
        self.evidence.authorizing = authorizing;
        if self
            .sampled
            .is_none_or(|t| t.elapsed() >= Duration::from_secs(3))
        {
            self.evidence.desktop = sockets_blocked();
            self.evidence.local_fds = self.initial_fds && local_descriptors();
            self.evidence.webkit = webkit_covered() == Some(true);
            self.sampled = Some(Instant::now());
        }
        if self.previous == Some(self.evidence) {
            return None;
        }
        self.previous = Some(self.evidence);
        Some(self.evidence.report())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_complete_tree_can_show_green() {
        let mut network = Network::new();
        let data = json!({"kind":"state","networkVerified":true,"localDescriptors":true});
        assert_eq!(network.evidence.level(), Level::Checking);
        network.observe(&data);
        assert_eq!(network.evidence.level(), Level::Partial);
        network.evidence.webkit = true;
        network.evidence.local_fds = true;
        assert_eq!(network.evidence.level(), Level::Isolated);
        network.evidence.authorizing = true;
        assert_eq!(network.evidence.level(), Level::Partial);
        network.evidence.authorizing = false;
        network.observe(&json!({"kind":"state","networkVerified":true,"localDescriptors":false}));
        assert_eq!(network.evidence.level(), Level::Partial);
        network.observe(&json!({"kind":"state"}));
        assert_eq!(network.evidence.level(), Level::Unavailable);
        network.observe(&data);
        network.evidence.desktop = false;
        assert_eq!(network.evidence.level(), Level::Unavailable);
        network.engine_stopped();
        network.evidence.desktop = true;
        assert_eq!(network.evidence.level(), Level::Unavailable);
    }

    #[test]
    fn renderer_failure_requires_a_new_sandbox_acknowledgment() {
        let mut network = Network::new();
        network.evidence.webkit = true;
        network.evidence.local_fds = true;
        network.observe(&json!({"kind":"state","networkVerified":true,"localDescriptors":true,"viewerIsolationFailed":true}));
        let state = json!({"kind":"state","networkVerified":true,"localDescriptors":true});
        network.observe(&state);
        network.observe(&json!({"kind":"progress","phase":"preview"}));
        assert_eq!(network.evidence.level(), Level::Unavailable);
        network.observe(&json!({"kind":"progress","phase":"view"}));
        assert!(network.evidence.viewer == Check::Verified);
        assert_eq!(network.evidence.level(), Level::Isolated);
        network.observe(&state);
        assert!(network.evidence.viewer == Check::Pending);
    }

    // Run in a disposable copy of the test binary. Seccomp filters are irreversible.
    #[test]
    fn filter_covers_threads_and_exec() {
        use std::{os::unix::net::UnixStream, process::Command};
        const STEP: &str = "GEN_CYPHER_DESKTOP_TEST_FILTER_STAGE";
        let child = |stage: &str| {
            assert!(
                Command::new(std::env::current_exe().unwrap())
                    .args([
                        "--exact",
                        "isolation::tests::filter_covers_threads_and_exec"
                    ])
                    .env(STEP, stage)
                    .status()
                    .unwrap()
                    .success()
            );
        };
        match std::env::var(STEP).as_deref() {
            Ok("inherited") => {
                assert!(sockets_blocked());
                assert!(UnixStream::pair().is_ok());
            }
            Ok("install") => {
                let (tx, rx) = std::sync::mpsc::channel::<()>();
                let thread = std::thread::spawn(move || {
                    rx.recv().unwrap();
                    assert!(sockets_blocked());
                });
                desktop().unwrap();
                tx.send(()).unwrap();
                thread.join().unwrap();
                assert!(UnixStream::pair().is_ok());
                child("inherited");
            }
            _ => child("install"),
        }
    }
}
