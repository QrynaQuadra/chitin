//! Supervised services. Every change happens under one lock, and a child is reaped only
//! under that lock, so a recorded pid always belongs to our process.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread;
use std::time::{Duration, Instant};

use crate::config::{self, Config, Definition, Restart};
use crate::shutdown;

/// Restarts in a row before a service counts as failed. The pause doubles each time.
const MAX_RESTARTS: u32 = 5;
/// A service that ran this long was healthy; counting starts again.
const HEALTHY: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy, PartialEq)]
enum State {
    Running,
    /// Asked to stop, still alive.
    Stopping,
    /// Crashed, will be started again.
    Waiting,
    Stopped,
    Failed,
}

impl State {
    fn text(self) -> &'static str {
        match self {
            State::Running => "running",
            State::Stopping => "stopping",
            State::Waiting => "waiting",
            State::Stopped => "stopped",
            State::Failed => "failed",
        }
    }
}

struct Service {
    def: Definition,
    state: State,
    /// Process id, also the id of its process group and session. 0 when not running.
    pid: i32,
    restarts: u32,
    started: Instant,
    /// Changes with every start and stop, so that an outdated timer does nothing.
    generation: u64,
}

pub struct Settings {
    pub config: PathBuf,
    pub logs: PathBuf,
    /// Pause before the first restart.
    pub pause: Duration,
    /// Time between SIGTERM and SIGKILL.
    pub patience: Duration,
    /// Bytes of log to keep, twice: in `name.log` and in `name.log.1`.
    pub log_limit: u64,
}

struct Inner {
    settings: Settings,
    services: Mutex<Vec<Service>>,
}

#[derive(Clone)]
pub struct Services(Arc<Inner>);

impl Services {
    pub fn new(settings: Settings) -> Services {
        Services(Arc::new(Inner { settings, services: Mutex::new(Vec::new()) }))
    }

    fn lock(&self) -> MutexGuard<'_, Vec<Service>> {
        // A panic in one request must not take PID 1 down with it.
        self.0.services.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn read_config(&self) -> (Config, Vec<String>) {
        match fs::read_to_string(&self.0.settings.config) {
            Ok(text) => config::parse(&text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Default::default(),
            Err(e) => (Config::default(), vec![format!("services.toml: {e}")]),
        }
    }

    /// Take over new definitions. A running service keeps going and uses its new
    /// definition at the next start.
    fn reload(&self, services: &mut Vec<Service>) -> Vec<String> {
        let (config, errors) = self.read_config();
        // With a broken file, a missing entry may just be a typo.
        if errors.is_empty() {
            services.retain(|s| s.pid != 0 || config.services.iter().any(|d| d.name == s.def.name));
        }
        for def in config.services {
            match services.iter_mut().find(|s| s.def.name == def.name) {
                Some(service) => service.def = def,
                None => services.push(Service {
                    def,
                    state: State::Stopped,
                    pid: 0,
                    restarts: 0,
                    started: Instant::now(),
                    generation: 0,
                }),
            }
        }
        errors
    }

    pub fn start_all(&self) {
        let mut services = self.lock();
        self.reload(&mut services);
        for service in services.iter_mut() {
            match self.launch(service) {
                Ok(()) => println!("[ OK ] Service {} started", service.def.name),
                Err(e) => eprintln!("[ WARN ] Service {}: {e}", service.def.name),
            }
        }
    }

    /// One line per service: name, state, pid, restarts, command, separated by tabs.
    pub fn list(&self) -> Vec<String> {
        let mut services = self.lock();
        self.reload(&mut services);
        services.iter().map(row).collect()
    }

    pub fn start(&self, name: &str) -> Result<String, String> {
        let mut services = self.lock();
        let errors = self.reload(&mut services);
        let service = find(&mut services, name).map_err(|e| errors.first().cloned().unwrap_or(e))?;
        match service.state {
            State::Running => {}
            State::Stopping => return Err(format!("{name} is still stopping")),
            _ => {
                service.restarts = 0;
                self.launch(service)?;
            }
        }
        Ok(row(service))
    }

    /// Returns when the service is gone.
    pub fn stop(&self, name: &str) -> Result<String, String> {
        let patience = self.0.settings.patience;
        let mut services = self.lock();
        let service = find(&mut services, name)?;
        service.generation += 1;
        match service.state {
            State::Running => {
                service.state = State::Stopping;
                signal_group(service.pid, libc::SIGTERM);
                // A stopped process acts on SIGTERM only when it runs again.
                signal_group(service.pid, libc::SIGCONT);
                self.later(patience, name, service.generation, |_, service| {
                    signal_group(service.pid, libc::SIGKILL);
                });
            }
            State::Waiting => service.state = State::Stopped,
            _ => {}
        }
        drop(services);
        let deadline = Instant::now() + patience + Duration::from_secs(5);
        loop {
            let mut services = self.lock();
            let service = find(&mut services, name)?;
            if service.state != State::Stopping {
                return Ok(row(service));
            }
            drop(services);
            if Instant::now() > deadline {
                return Err(format!("{name} does not stop"));
            }
            thread::sleep(Duration::from_millis(20));
        }
    }

    fn launch(&self, service: &mut Service) -> Result<(), String> {
        if shutdown::stopping() {
            return Err("the system is shutting down".into());
        }
        service.generation += 1;
        match self.spawn(&service.def) {
            Ok(pid) => {
                service.pid = pid;
                service.state = State::Running;
                service.started = Instant::now();
                Ok(())
            }
            Err(e) => {
                service.state = State::Failed;
                let message = format!("cannot start {}: {e}", service.def.command[0]);
                self.log(&service.def.name, &message);
                Err(message)
            }
        }
    }

    fn spawn(&self, def: &Definition) -> io::Result<i32> {
        let log = self.open_log(&def.name)?;
        let mut cmd = Command::new(&def.command[0]);
        cmd.args(&def.command[1..]).stdin(Stdio::null()).stdout(log.try_clone()?).stderr(log);
        unsafe {
            cmd.pre_exec(|| {
                // Away from the console: Ctrl-C there is not for services.
                libc::setsid();
                Ok(())
            });
        }
        crate::unblock_signals(&mut cmd);
        Ok(cmd.spawn()?.id() as i32)
    }

    fn open_log(&self, name: &str) -> io::Result<File> {
        fs::create_dir_all(&self.0.settings.logs)?;
        let path = self.0.settings.logs.join(format!("{name}.log"));
        OpenOptions::new().create(true).append(true).mode(0o640).open(path)
    }

    /// Shorten logs that are over the limit.
    pub fn rotate_logs(&self) {
        let names: Vec<String> = self.lock().iter().map(|s| s.def.name.clone()).collect();
        for name in names {
            let path = self.0.settings.logs.join(format!("{name}.log"));
            if let Err(e) = rotate(&path, self.0.settings.log_limit) {
                if e.kind() != io::ErrorKind::NotFound {
                    eprintln!("[ WARN ] {}: {e}", path.display());
                }
            }
        }
    }

    fn log(&self, name: &str, message: &str) {
        let _ = self.open_log(name).and_then(|mut f| writeln!(f, "[init] {message}"));
    }

    /// Collect the dead child `pid`, which may be a service or an orphan.
    pub fn reap(&self, pid: i32) {
        let mut services = self.lock();
        let service = services.iter_mut().find(|s| s.pid == pid);
        if service.is_some() {
            // Helpers it left behind would collide with the next start. The dead leader
            // still holds the group id until waitpid.
            signal_group(pid, libc::SIGKILL);
        }
        let mut status = 0;
        // 0 or -1: std already collected it after a failed start.
        if unsafe { libc::waitpid(pid, &mut status, libc::WNOHANG) } != pid {
            return;
        }
        if let Some(service) = service {
            self.ended(service, ExitStatus::from_raw(status));
        }
    }

    fn ended(&self, service: &mut Service, status: ExitStatus) {
        service.pid = 0;
        service.generation += 1;
        let name = service.def.name.clone();
        if service.state == State::Stopping || shutdown::stopping() {
            service.state = State::Stopped;
            self.log(&name, "stopped");
            return;
        }
        if service.started.elapsed() >= HEALTHY {
            service.restarts = 0;
        }
        let again = match service.def.restart {
            Restart::Always => true,
            Restart::OnFailure => !status.success(),
            Restart::Never => false,
        };
        if again && service.restarts < MAX_RESTARTS {
            let pause = self.0.settings.pause * 2u32.pow(service.restarts);
            service.restarts += 1;
            service.state = State::Waiting;
            self.log(&name, &format!("ended with {status}, restart in {pause:?}"));
            self.later(pause, &name, service.generation, |services, service| {
                // A failure is already in the log and in the state.
                let _ = services.launch(service);
            });
        } else {
            service.state = if status.success() && !again { State::Stopped } else { State::Failed };
            self.log(&name, &format!("ended with {status}"));
        }
    }

    /// Run `action` after `delay`, unless the service was started or stopped meanwhile.
    fn later(&self, delay: Duration, name: &str, generation: u64, action: fn(&Services, &mut Service)) {
        let (this, name) = (self.clone(), name.to_string());
        thread::spawn(move || {
            thread::sleep(delay);
            let mut services = this.lock();
            if let Some(service) = services.iter_mut().find(|s| s.def.name == name) {
                if service.generation == generation {
                    action(&this, service);
                }
            }
        });
    }
}

/// Move the end of a long log to `….log.1` and empty it. The service keeps its open file,
/// so the file cannot be renamed; lines written during the copy may get lost.
fn rotate(path: &Path, limit: u64) -> io::Result<()> {
    let mut log = OpenOptions::new().read(true).write(true).open(path)?;
    let length = log.metadata()?.len();
    if length <= limit {
        return Ok(());
    }
    log.seek(SeekFrom::Start(length - limit))?;
    let mut old = Vec::new();
    let copied = (&log).take(limit).read_to_end(&mut old).and_then(|_| {
        let mut name = path.as_os_str().to_owned();
        name.push(".1");
        OpenOptions::new().create(true).write(true).truncate(true).mode(0o640).open(name)?.write_all(&old)
    });
    // Also after a failed copy: a full disk is the worst reason to let the log grow.
    log.set_len(0)?;
    copied
}

fn find<'a>(services: &'a mut [Service], name: &str) -> Result<&'a mut Service, String> {
    let found = services.iter_mut().find(|s| s.def.name == name);
    found.ok_or_else(|| format!("no service '{}' in services.toml", name.escape_default()))
}

fn row(s: &Service) -> String {
    format!("{}\t{}\t{}\t{}\t{}", s.def.name, s.state.text(), s.pid, s.restarts, s.def.command.join(" "))
}

fn signal_group(pid: i32, signal: i32) {
    // kill(0) and kill(-1) would hit init's own group or everything.
    if pid > 1 {
        unsafe { libc::kill(-pid, signal) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn long_logs_are_rotated() {
        let b = Bench::new("log");
        let path = b.dir.join("x.log");
        let mut writer = OpenOptions::new().create(true).append(true).open(&path).unwrap();
        writer.write_all(b"12345678").unwrap();
        rotate(&path, 8).unwrap();
        assert!(!b.dir.join("x.log.1").exists());
        writer.write_all(b"9").unwrap();
        rotate(&path, 8).unwrap();
        // The service goes on with the file it has open.
        writer.write_all(b"new").unwrap();
        assert_eq!(fs::read(b.dir.join("x.log.1")).unwrap(), b"23456789");
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    struct Bench {
        services: Services,
        dir: PathBuf,
    }

    impl Bench {
        fn new(name: &str) -> Bench {
            let dir = std::env::temp_dir().join(format!("chitin-init-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            fs::write(dir.join("services.toml"), "").unwrap();
            let services = Services::new(Settings {
                config: dir.join("services.toml"),
                logs: dir.join("log"),
                pause: Duration::from_millis(5),
                patience: Duration::from_millis(300),
                log_limit: 8,
            });
            Bench { services, dir }
        }

        fn script(&self, name: &str, text: &str) {
            fs::write(self.dir.join(name), text).unwrap();
        }

        fn row(&self, name: &str) -> Vec<String> {
            let rows = self.services.list();
            let row = rows.iter().find(|r| r.starts_with(&format!("{name}\t"))).expect(name);
            row.split('\t').map(String::from).collect()
        }

        fn wait(&self, name: &str, state: &str) -> Vec<String> {
            for _ in 0..500 {
                let row = self.row(name);
                if row[1] == state {
                    return row;
                }
                thread::sleep(Duration::from_millis(10));
            }
            panic!("{name} is {:?}, not {state}", self.row(name));
        }

        fn log(&self, name: &str) -> String {
            fs::read_to_string(self.dir.join(format!("log/{name}.log"))).unwrap_or_default()
        }
    }

    impl Drop for Bench {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    #[test]
    fn life_of_services() {
        let _only = crate::tests::CHILDREN.lock().unwrap_or_else(|e| e.into_inner());
        unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1) };
        let b = Bench::new("life");
        let dir = b.dir.display().to_string();
        let service = |name: &str, command: &str, restart: &str| {
            format!("[[service]]\nname = \"{name}\"\ncommand = \"{command}\"\nrestart = \"{restart}\"\n")
        };
        b.script("helper", "sleep 1000 & echo $! > $1; echo hello; wait");
        b.script("stubborn", "trap '' TERM; while true; do sleep 0.05; done");
        b.script("crash", "echo run; exit 3");
        let config = [
            service("helper", &format!("/bin/sh {dir}/helper {dir}/pid"), "always"),
            service("stubborn", &format!("/bin/sh {dir}/stubborn"), "always"),
            service("crash", &format!("/bin/sh {dir}/crash"), "on-failure"),
            service("done", "/bin/true", "on-failure"),
            service("once", "/bin/false", "never"),
            service("missing", "/no/such/program", "always"),
        ];
        b.script("services.toml", &config.concat());

        // The reaper runs in PID 1's main loop; here it is this thread.
        let (services, finished) = (b.services.clone(), Arc::new(AtomicBool::new(false)));
        let end = finished.clone();
        let reaper = thread::spawn(move || {
            while !end.load(Ordering::SeqCst) {
                match crate::next_dead_child() {
                    Ok(pid) => services.reap(pid),
                    Err(_) => thread::sleep(Duration::from_millis(5)),
                }
            }
        });
        b.services.start_all();

        assert_eq!(b.wait("crash", "failed")[3], MAX_RESTARTS.to_string());
        assert_eq!(b.log("crash").matches("run\n").count(), 1 + MAX_RESTARTS as usize);
        assert!(b.log("crash").contains("exit status: 3"), "{}", b.log("crash"));
        b.wait("done", "stopped");
        assert_eq!(b.wait("once", "failed")[3], "0");
        b.wait("missing", "failed");
        assert!(b.log("missing").contains("cannot start /no/such/program"));

        // A killed service comes back, and its helper does not pile up.
        thread::sleep(Duration::from_millis(200));
        let first = b.wait("helper", "running");
        let helper: i32 = fs::read_to_string(b.dir.join("pid")).unwrap().trim().parse().unwrap();
        unsafe { libc::kill(first[2].parse().unwrap(), libc::SIGKILL) };
        thread::sleep(Duration::from_millis(300));
        let second = b.wait("helper", "running");
        assert!(second[2] != first[2] && second[3] == "1", "{second:?}");
        assert_eq!(unsafe { libc::kill(helper, 0) }, -1, "the old helper is alive");

        // Stop is final, also for a service that ignores SIGTERM.
        for name in ["helper", "stubborn"] {
            let row = b.services.stop(name).unwrap();
            assert!(row.contains("\tstopped\t0\t"), "{row}");
        }
        thread::sleep(Duration::from_millis(100));
        assert_eq!(b.row("helper")[1], "stopped");

        // The file is read again for every request.
        assert!(b.services.start("new").unwrap_err().contains("no service 'new'"));
        b.script("services.toml", &service("new", "/bin/sleep 1000", "never"));
        assert!(b.services.start("new").unwrap().contains("\trunning\t"));
        assert_eq!(b.services.list().len(), 1);
        b.script("services.toml", "");
        assert_eq!(b.services.list().len(), 1, "a running service must stay visible");
        b.services.stop("new").unwrap();
        assert!(b.services.list().is_empty());
        finished.store(true, Ordering::SeqCst);
        reaper.join().unwrap();
    }
}
