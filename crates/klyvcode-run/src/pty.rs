//! Pseudo-terminale reale per le sessioni: ConPTY su Windows (10 versione 1809 o
//! successiva), `posix_openpt` su Linux. Solo libreria standard e chiamate di sistema.
//! Dove non è disponibile, `open` restituisce un errore e chi chiama usa le pipe.

use std::fs::File;
use std::io;
use std::process::Child;

#[cfg(not(any(target_os = "linux", windows)))]
use crate::session::SessionConfig;

/// Il processo avviato: con le pipe è un `Child` di std, con ConPTY un handle di Windows.
pub(crate) enum Proc {
    Std(Child),
    #[cfg(windows)]
    Win(win::WinChild),
}

impl Proc {
    /// `Some(code)` quando è uscito (`code` è `None` se terminato da un segnale).
    pub fn try_wait(&mut self) -> io::Result<Option<Option<i32>>> {
        match self {
            Proc::Std(c) => Ok(c.try_wait()?.map(|s| s.code())),
            #[cfg(windows)]
            Proc::Win(c) => c.try_wait(),
        }
    }
    pub fn kill(&mut self) {
        match self {
            Proc::Std(c) => {
                let _ = c.kill();
            }
            #[cfg(windows)]
            Proc::Win(c) => c.kill(),
        }
    }
}

pub(crate) struct Opened {
    pub reader: File,
    pub writer: File,
    pub proc: Proc,
    pub pid: u32,
    pub master: Master,
}

/// Dimensioni ragionevoli: niente zero (ConPTY lo rifiuta) e niente valori enormi.
pub fn clamp(cols: u16, rows: u16) -> (u16, u16) {
    (cols.clamp(2, 1000), rows.clamp(1, 500))
}

// ------------------------------------------------------------------ Linux

#[cfg(target_os = "linux")]
pub(crate) use unix::{open, Master};

#[cfg(target_os = "linux")]
mod unix {
    use super::{clamp, Opened, Proc};
    use crate::session::SessionConfig;
    use std::ffi::{c_char, c_int, c_ulong, CStr};
    use std::fs::File;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::fs::OpenOptionsExt;
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};

    const O_RDWR: c_int = 2;
    const O_NOCTTY: c_int = 0o400;
    const O_CLOEXEC: c_int = 0o2_000_000;
    const TIOCSWINSZ: c_ulong = 0x5414;
    const TIOCSCTTY: c_ulong = 0x540E;

    #[repr(C)]
    struct WinSize {
        rows: u16,
        cols: u16,
        xpix: u16,
        ypix: u16,
    }

    extern "C" {
        fn posix_openpt(flags: c_int) -> c_int;
        fn grantpt(fd: c_int) -> c_int;
        fn unlockpt(fd: c_int) -> c_int;
        fn ptsname_r(fd: c_int, buf: *mut c_char, len: usize) -> c_int;
        fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
        fn setsid() -> c_int;
    }

    pub struct Master(File);

    impl Master {
        pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
            let (cols, rows) = clamp(cols, rows);
            let ws = WinSize {
                rows,
                cols,
                xpix: 0,
                ypix: 0,
            };
            // SAFETY: fd valido finché vive `self.0`; `ws` vive per tutta la chiamata.
            if unsafe { ioctl(self.0.as_raw_fd(), TIOCSWINSZ, &ws as *const WinSize) } != 0 {
                return Err(format!(
                    "ridimensionamento non riuscito: {}",
                    std::io::Error::last_os_error()
                ));
            }
            Ok(())
        }
        /// Su Linux il lettore riceve la fine da solo quando il processo chiude il terminale.
        pub fn close(&mut self) {}
    }

    pub fn open(
        program: &str,
        args: &[&str],
        cfg: &SessionConfig,
        cols: u16,
        rows: u16,
    ) -> Result<Opened, String> {
        let err = |w: &str| {
            format!(
                "pseudo-terminale non disponibile ({w}: {})",
                std::io::Error::last_os_error()
            )
        };
        // SAFETY: chiamate POSIX su un descrittore appena aperto, posseduto subito da un File.
        let master = unsafe {
            let fd = posix_openpt(O_RDWR | O_NOCTTY | O_CLOEXEC);
            if fd < 0 {
                return Err(err("posix_openpt"));
            }
            let f = File::from_raw_fd(fd);
            if grantpt(fd) != 0 || unlockpt(fd) != 0 {
                return Err(err("grantpt"));
            }
            f
        };
        let mut name = [0 as c_char; 128];
        // SAFETY: buffer locale di 128 byte, lunghezza passata.
        if unsafe { ptsname_r(master.as_raw_fd(), name.as_mut_ptr(), name.len()) } != 0 {
            return Err(err("ptsname"));
        }
        // SAFETY: ptsname_r ha scritto una stringa terminata da zero nel buffer.
        let path = unsafe { CStr::from_ptr(name.as_ptr()) }
            .to_string_lossy()
            .into_owned();
        let master = Master(master);
        master.resize(cols, rows)?;
        let slave = File::options()
            .read(true)
            .write(true)
            .custom_flags(O_NOCTTY)
            .open(&path)
            .map_err(|e| format!("pseudo-terminale non disponibile ({path}: {e})"))?;
        let dup = |f: &File| f.try_clone().map(Stdio::from).map_err(|e| e.to_string());
        let mut cmd = Command::new(program);
        cmd.args(args)
            .stdin(dup(&slave)?)
            .stdout(dup(&slave)?)
            .stderr(Stdio::from(slave));
        if cfg.clear_env {
            cmd.env_clear();
            if let Some(p) = std::env::var_os("PATH") {
                cmd.env("PATH", p);
            }
        }
        for (k, v) in &cfg.env {
            cmd.env(k, v);
        }
        if let Some(d) = &cfg.cwd {
            cmd.current_dir(d);
        }
        // SAFETY: tra fork ed exec solo chiamate async-signal-safe (setsid, ioctl).
        // setsid crea anche un gruppo di processi nuovo: kill_tree ferma tutti i discendenti.
        unsafe {
            cmd.pre_exec(|| {
                if setsid() < 0 || ioctl(0, TIOCSCTTY, 0 as c_int) < 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            });
        }
        let child = cmd
            .spawn()
            .map_err(|e| format!("avvio di «{program}» non riuscito: {e}"))?;
        drop(cmd); // chiude le copie del lato «slave»: il lettore riceve la fine quando il processo esce
        let reader = master.0.try_clone().map_err(|e| e.to_string())?;
        let writer = master.0.try_clone().map_err(|e| e.to_string())?;
        let pid = child.id();
        Ok(Opened {
            reader,
            writer,
            proc: Proc::Std(child),
            pid,
            master,
        })
    }
}

// ---------------------------------------------------------------- Windows

#[cfg(windows)]
pub(crate) use win::{open, Master};

#[cfg(windows)]
mod win {
    use super::{clamp, Opened, Proc};
    use crate::session::SessionConfig;
    use std::ffi::{c_void, OsStr, OsString};
    use std::fs::File;
    use std::io;
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::FromRawHandle;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Coord {
        x: i16,
        y: i16,
    }

    #[repr(C)]
    struct StartupInfoW {
        cb: u32,
        reserved: *mut u16,
        desktop: *mut u16,
        title: *mut u16,
        x: u32,
        y: u32,
        x_size: u32,
        y_size: u32,
        x_chars: u32,
        y_chars: u32,
        fill: u32,
        flags: u32,
        show: u16,
        reserved2_len: u16,
        reserved2: *mut u8,
        std_in: Handle,
        std_out: Handle,
        std_err: Handle,
    }

    #[repr(C)]
    struct StartupInfoExW {
        si: StartupInfoW,
        attrs: *mut c_void,
    }

    #[repr(C)]
    struct ProcessInformation {
        process: Handle,
        thread: Handle,
        pid: u32,
        tid: u32,
    }

    const PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE: usize = 0x0002_0016;
    const EXTENDED_STARTUPINFO_PRESENT: u32 = 0x0008_0000;
    const CREATE_UNICODE_ENVIRONMENT: u32 = 0x0000_0400;
    const STARTF_USESTDHANDLES: u32 = 0x0000_0100;
    const WAIT_OBJECT_0: u32 = 0;

    #[link(name = "kernel32", kind = "raw-dylib")]
    extern "system" {
        fn CreatePipe(r: *mut Handle, w: *mut Handle, sa: *const c_void, size: u32) -> i32;
        fn CreatePseudoConsole(
            size: Coord,
            input: Handle,
            output: Handle,
            flags: u32,
            pc: *mut Handle,
        ) -> i32;
        fn ResizePseudoConsole(pc: Handle, size: Coord) -> i32;
        fn ClosePseudoConsole(pc: Handle);
        fn InitializeProcThreadAttributeList(
            list: *mut c_void,
            count: u32,
            flags: u32,
            size: *mut usize,
        ) -> i32;
        fn UpdateProcThreadAttribute(
            list: *mut c_void,
            flags: u32,
            attr: usize,
            value: *const c_void,
            size: usize,
            prev: *mut c_void,
            ret: *mut usize,
        ) -> i32;
        fn DeleteProcThreadAttributeList(list: *mut c_void);
        fn CreateProcessW(
            app: *const u16,
            cmd: *mut u16,
            pa: *const c_void,
            ta: *const c_void,
            inherit: i32,
            flags: u32,
            env: *const c_void,
            cwd: *const u16,
            si: *const StartupInfoExW,
            pi: *mut ProcessInformation,
        ) -> i32;
        fn WaitForSingleObject(h: Handle, ms: u32) -> u32;
        fn GetExitCodeProcess(h: Handle, code: *mut u32) -> i32;
        fn TerminateProcess(h: Handle, code: u32) -> i32;
        fn CloseHandle(h: Handle) -> i32;
    }

    pub struct Master(Handle);
    // SAFETY: l'handle della console virtuale si usa da un thread alla volta (dietro un Mutex).
    unsafe impl Send for Master {}

    impl Master {
        pub fn resize(&self, cols: u16, rows: u16) -> Result<(), String> {
            if self.0.is_null() {
                return Ok(());
            }
            let (cols, rows) = clamp(cols, rows);
            // SAFETY: handle valido finché non è stato chiuso (controllato sopra).
            let hr = unsafe {
                ResizePseudoConsole(
                    self.0,
                    Coord {
                        x: cols as i16,
                        y: rows as i16,
                    },
                )
            };
            if hr < 0 {
                return Err(format!("ridimensionamento non riuscito (0x{hr:08x})"));
            }
            Ok(())
        }
        /// Chiude la console virtuale: solo così il lettore riceve la fine dopo l'uscita del processo.
        pub fn close(&mut self) {
            if !self.0.is_null() {
                // SAFETY: chiuso una sola volta, poi l'handle diventa nullo.
                unsafe { ClosePseudoConsole(self.0) };
                self.0 = null_mut();
            }
        }
    }

    impl Drop for Master {
        fn drop(&mut self) {
            self.close();
        }
    }

    pub struct WinChild(Handle);
    // SAFETY: handle di processo, usato dietro un Mutex.
    unsafe impl Send for WinChild {}

    impl WinChild {
        pub fn try_wait(&mut self) -> io::Result<Option<Option<i32>>> {
            // SAFETY: handle di processo valido fino al Drop.
            unsafe {
                if WaitForSingleObject(self.0, 0) != WAIT_OBJECT_0 {
                    return Ok(None);
                }
                let mut code = 0u32;
                if GetExitCodeProcess(self.0, &mut code) == 0 {
                    return Err(io::Error::last_os_error());
                }
                Ok(Some(Some(code as i32)))
            }
        }
        pub fn kill(&mut self) {
            // SAFETY: handle di processo valido fino al Drop.
            unsafe { TerminateProcess(self.0, 1) };
        }
    }

    impl Drop for WinChild {
        fn drop(&mut self) {
            // SAFETY: chiuso una sola volta.
            unsafe { CloseHandle(self.0) };
        }
    }

    fn wide(s: &OsStr) -> Vec<u16> {
        s.encode_wide().chain(Some(0)).collect()
    }

    /// Quoting degli argomenti secondo le regole di CommandLineToArgvW.
    pub(super) fn quote(arg: &str, out: &mut String) {
        if !arg.is_empty() && !arg.contains([' ', '\t', '"']) {
            out.push_str(arg);
            return;
        }
        out.push('"');
        let mut slashes = 0;
        for c in arg.chars() {
            match c {
                '\\' => slashes += 1,
                '"' => {
                    out.extend(std::iter::repeat_n('\\', slashes * 2 + 1));
                    out.push('"');
                    slashes = 0;
                }
                _ => {
                    out.extend(std::iter::repeat_n('\\', slashes));
                    out.push(c);
                    slashes = 0;
                }
            }
        }
        out.extend(std::iter::repeat_n('\\', slashes * 2));
        out.push('"');
    }

    fn env_block(cfg: &SessionConfig) -> Vec<u16> {
        let mut vars: Vec<(OsString, OsString)> = if cfg.clear_env {
            std::env::var_os("PATH")
                .map(|p| ("PATH".into(), p))
                .into_iter()
                .collect()
        } else {
            std::env::vars_os().collect()
        };
        for (k, v) in &cfg.env {
            vars.retain(|(x, _)| !x.eq_ignore_ascii_case(OsStr::new(k)));
            vars.push((k.into(), v.into()));
        }
        vars.sort_by_key(|(k, _)| k.to_ascii_uppercase());
        let mut out = Vec::new();
        for (k, v) in vars {
            out.extend(k.encode_wide());
            out.push(b'=' as u16);
            out.extend(v.encode_wide());
            out.push(0);
        }
        out.push(0);
        out
    }

    pub fn open(
        program: &str,
        args: &[&str],
        cfg: &SessionConfig,
        cols: u16,
        rows: u16,
    ) -> Result<Opened, String> {
        let (cols, rows) = clamp(cols, rows);
        let size = Coord {
            x: cols as i16,
            y: rows as i16,
        };
        let last = |w: &str| {
            format!(
                "console virtuale (ConPTY) non disponibile: {w} ({})",
                io::Error::last_os_error()
            )
        };
        let mut line = String::new();
        for a in std::iter::once(program).chain(args.iter().copied()) {
            if !line.is_empty() {
                line.push(' ');
            }
            quote(a, &mut line);
        }
        let mut cmdline = wide(OsStr::new(&line));
        let env = env_block(cfg);
        let cwd = cfg.cwd.as_ref().map(|d| wide(d.as_os_str()));
        // SAFETY: tutte le strutture sono locali e vivono per tutta la durata delle chiamate;
        // ogni handle creato qui viene chiuso o passato a un File/Master/WinChild che lo chiude.
        unsafe {
            let (mut in_r, mut in_w, mut out_r, mut out_w) =
                (null_mut(), null_mut(), null_mut(), null_mut());
            if CreatePipe(&mut in_r, &mut in_w, null(), 0) == 0 {
                return Err(last("CreatePipe"));
            }
            if CreatePipe(&mut out_r, &mut out_w, null(), 0) == 0 {
                CloseHandle(in_r);
                CloseHandle(in_w);
                return Err(last("CreatePipe"));
            }
            let writer = File::from_raw_handle(in_w);
            let reader = File::from_raw_handle(out_r);
            let mut pc: Handle = null_mut();
            let hr = CreatePseudoConsole(size, in_r, out_w, 0, &mut pc);
            // la console virtuale ha le sue copie: quelle di KlyvCode si chiudono subito
            CloseHandle(in_r);
            CloseHandle(out_w);
            if hr < 0 {
                return Err(format!("console virtuale (ConPTY) non disponibile: serve Windows 10 versione 1809 o successiva (0x{hr:08x})"));
            }
            let master = Master(pc);
            let mut len = 0usize;
            InitializeProcThreadAttributeList(null_mut(), 1, 0, &mut len);
            // u64: l'elenco degli attributi contiene puntatori e va allineato
            let mut list = vec![0u64; len.div_ceil(8)];
            let lp = list.as_mut_ptr().cast::<c_void>();
            if InitializeProcThreadAttributeList(lp, 1, 0, &mut len) == 0 {
                return Err(last("InitializeProcThreadAttributeList"));
            }
            if UpdateProcThreadAttribute(
                lp,
                0,
                PROC_THREAD_ATTRIBUTE_PSEUDOCONSOLE,
                pc,
                std::mem::size_of::<Handle>(),
                null_mut(),
                null_mut(),
            ) == 0
            {
                DeleteProcThreadAttributeList(lp);
                return Err(last("UpdateProcThreadAttribute"));
            }
            let mut si: StartupInfoExW = std::mem::zeroed();
            si.si.cb = std::mem::size_of::<StartupInfoExW>() as u32;
            // handle standard nulli: il processo usa solo la console virtuale, non quelli di KlyvCode
            si.si.flags = STARTF_USESTDHANDLES;
            si.attrs = lp;
            let mut pi: ProcessInformation = std::mem::zeroed();
            let created = CreateProcessW(
                null(),
                cmdline.as_mut_ptr(),
                null(),
                null(),
                0,
                EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT,
                env.as_ptr().cast(),
                cwd.as_ref().map_or(null(), |c| c.as_ptr()),
                &si,
                &mut pi,
            );
            DeleteProcThreadAttributeList(lp);
            if created == 0 {
                return Err(format!(
                    "avvio di «{program}» non riuscito ({})",
                    io::Error::last_os_error()
                ));
            }
            CloseHandle(pi.thread);
            Ok(Opened {
                reader,
                writer,
                proc: Proc::Win(WinChild(pi.process)),
                pid: pi.pid,
                master,
            })
        }
    }
}

// ------------------------------------------------------------- altrove

#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) struct Master;

#[cfg(not(any(target_os = "linux", windows)))]
impl Master {
    pub fn resize(&self, _: u16, _: u16) -> Result<(), String> {
        Ok(())
    }
    pub fn close(&mut self) {}
}

#[cfg(not(any(target_os = "linux", windows)))]
pub(crate) fn open(
    _: &str,
    _: &[&str],
    _: &SessionConfig,
    _: u16,
    _: u16,
) -> Result<Opened, String> {
    Err("pseudo-terminale non disponibile su questo sistema".into())
}

#[cfg(all(test, windows))]
mod tests {
    #[test]
    fn arguments_are_quoted_like_command_line_to_argv() {
        let q = |a: &str| {
            let mut s = String::new();
            super::win::quote(a, &mut s);
            s
        };
        assert_eq!(q("/Q"), "/Q");
        assert_eq!(q("a b"), "\"a b\"");
        assert_eq!(q(""), "\"\"");
        assert_eq!(q(r#"di "x""#), r#""di \"x\"""#);
        assert_eq!(q(r"C:\a b\"), r#""C:\a b\\""#);
    }
}
