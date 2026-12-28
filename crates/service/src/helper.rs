//! Updating a service installed with the system, on Linux, when its app asks (RECORD/2026-11-03.
//! deck-design-system.WIP.md, 2026-12-28). The binary there is root's and the service is not, so it
//! asks a helper over a socket only its person can open (install.rs, `helper_units`): systemd starts
//! this, the installed binary's `apply-update`, as root. The one thing it takes is a version, later
//! than its own; it finds, checks (provenance.rs) and installs that release itself. The old binary
//! and the databases are kept meanwhile: a new one that does not answer is undone.
//!
//! Root never opens a file in the person's folders: their databases are copied, and put back, by
//! the installed binary run as them (`databases`).

use std::io::{Read, Write};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::config::{self, Config};
use crate::install::{self, Person};
use crate::update::{self, Release};

/// How the last update goes, or went: written by root, read by the service.
pub const STATUS: &str = "/run/jackbird-update.status";
/// Where the binary being replaced is kept.
const KEPT: &str = "/var/lib/jackbird-update/previous";
const SERVICE: &str = "jackbird.service";
/// How long a version may take to answer once started.
const READY_WITHIN: Duration = Duration::from_secs(90);
/// How long the binary's download may take.
const DOWNLOAD_WITHIN: Duration = Duration::from_secs(15 * 60);
/// A job older than this has died without saying so (the unit's own limit is 30 minutes).
const FORGOTTEN: Duration = Duration::from_secs(31 * 60);

/// Where an update is.
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub enum Phase {
    /// The release is being downloaded and checked.
    Downloading,
    /// The service is stopped, its databases kept, the binary replaced.
    Installing,
    /// The new one is starting.
    Restarting,
    /// It answers.
    Success,
    /// Nothing was changed.
    Failed,
    /// The new one did not start: the old one is back.
    RolledBack,
    /// Nor could the old one be put back.
    RollbackFailed,
    /// It stopped without saying how it went.
    Interrupted,
}

impl Phase {
    fn busy(self) -> bool {
        matches!(self, Phase::Downloading | Phase::Installing | Phase::Restarting)
    }
}

/// An update asked of the helper.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Job {
    /// The version it goes to.
    pub target: String,
    /// Where it is.
    pub phase: Phase,
    /// Whether it is still going.
    #[serde(default)]
    pub busy: bool,
    /// What failed.
    #[serde(default)]
    pub error: String,
}

/// Whether the helper listens.
pub fn listens() -> bool {
    use std::os::unix::fs::FileTypeExt;
    std::fs::symlink_metadata(install::HELPER_SOCKET_PATH).is_ok_and(|meta| meta.file_type().is_socket())
}

/// The last update asked of it, since the machine started.
pub fn job() -> Option<Job> {
    let age = std::fs::metadata(STATUS)
        .ok()?
        .modified()
        .ok()?
        .elapsed()
        .unwrap_or_default();
    read_job(&std::fs::read_to_string(STATUS).ok()?, age)
}

fn read_job(text: &str, age: Duration) -> Option<Job> {
    let mut job: Job = serde_json::from_str(text).ok()?;
    if job.phase.busy() && age > FORGOTTEN {
        job.phase = Phase::Interrupted;
    }
    job.busy = job.phase.busy();
    Some(job)
}

/// Asks it for a version; it answers once it has taken it.
pub async fn ask(version: &str) -> Result<(), String> {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let asked = async {
        let mut stream = tokio::net::UnixStream::connect(install::HELPER_SOCKET_PATH).await?;
        stream.write_all(version.as_bytes()).await?;
        stream.shutdown().await?;
        let mut said = String::new();
        stream.read_to_string(&mut said).await?;
        Ok::<_, std::io::Error>(said)
    };
    match tokio::time::timeout(Duration::from_secs(10), asked).await {
        Ok(Ok(said)) if said == "OK\n" => Ok(()),
        Ok(Err(error)) => Err(format!("the update's helper: {error}")),
        _ => Err("the update's helper did not take it".into()),
    }
}

/// The version asked for: three plain numbers, and later than the one installed.
fn wanted(asked: &str, current: &str) -> Option<String> {
    let parts: Vec<&str> = asked.split('.').collect();
    let plain = |part: &&str| {
        !part.is_empty()
            && part.len() <= 9
            && part.bytes().all(|byte| byte.is_ascii_digit())
            && (*part == "0" || !part.starts_with('0'))
    };
    (parts.len() == 3 && parts.iter().all(plain) && update::is_newer(asked, current)).then(|| asked.to_owned())
}

// ─── The order things are done in ────────────────────────────────────────────────────────────────

/// What an update does to the machine, each in its turn (`carry_out`).
trait Steps {
    fn say(&mut self, phase: Phase, error: &str);
    /// Downloads the new binary, checks it, and leaves it beside the installed one.
    fn fetch(&mut self) -> Result<(), String>;
    /// Keeps the installed binary.
    fn keep(&mut self) -> Result<(), String>;
    fn stop(&mut self) -> Result<(), String>;
    /// Copies the databases.
    fn save(&mut self) -> Result<(), String>;
    /// Puts the new binary in place.
    fn swap(&mut self) -> Result<(), String>;
    /// Starts whichever is in place, and waits for it to answer with its version.
    fn start(&mut self, new: bool) -> Result<(), String>;
    /// Puts the kept binary back.
    fn unswap(&mut self) -> Result<(), String>;
    /// Puts the databases back.
    fn restore(&mut self) -> Result<(), String>;
    /// The copies are needed no more.
    fn forget(&mut self);
}

/// Carries an update out. Until the new binary is in place a failure leaves things as they were,
/// the service started again if it was stopped; from then on, all is undone.
fn carry_out(steps: &mut dyn Steps) -> Phase {
    let failed = |steps: &mut dyn Steps, error: String| {
        steps.forget();
        steps.say(Phase::Failed, &error);
        Phase::Failed
    };
    steps.say(Phase::Downloading, "");
    if let Err(error) = steps.fetch().and_then(|()| steps.keep()) {
        return failed(steps, error);
    }
    steps.say(Phase::Installing, "");
    if let Err(error) = steps.stop().and_then(|()| steps.save()).and_then(|()| steps.swap()) {
        let error = match steps.start(false) {
            Ok(()) => error,
            Err(more) => format!("{error}; and starting it again: {more}"),
        };
        return failed(steps, error);
    }
    steps.say(Phase::Restarting, "");
    let Err(why) = steps.start(true) else {
        steps.forget();
        steps.say(Phase::Success, "");
        return Phase::Success;
    };
    let undone = steps
        .stop()
        .and_then(|()| steps.unswap())
        .and_then(|()| steps.restore())
        .and_then(|()| steps.start(false));
    match undone {
        Ok(()) => {
            steps.forget();
            steps.say(Phase::RolledBack, &why);
            Phase::RolledBack
        }
        Err(error) => {
            // The copies stay where they are, for whoever looks at it.
            steps.say(Phase::RollbackFailed, &format!("{why}; and putting it back: {error}"));
            Phase::RollbackFailed
        }
    }
}

// ─── On the machine ──────────────────────────────────────────────────────────────────────────────

struct Machine {
    target: String,
    person: Person,
    /// The installed binary: this one, until it is replaced.
    exe: PathBuf,
    /// The service's port, known once the databases are copied.
    port: u16,
}

impl Machine {
    fn fresh(&self) -> PathBuf {
        self.exe.with_extension("new")
    }

    /// A binary of the service's, run as the person: what it says.
    fn as_person(&self, binary: &Path, args: &[&str]) -> Result<String, String> {
        let out = Command::new("runuser")
            .args(["-u", &self.person.user, "--"])
            .arg(binary)
            .args(args)
            .env("HOME", &self.person.home)
            .env("USER", &self.person.user)
            .current_dir("/")
            .stdin(Stdio::null())
            .output()
            .map_err(|error| format!("runuser: {error}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        } else {
            Err(format!(
                "{}: {}",
                args.join(" "),
                String::from_utf8_lossy(&out.stderr).trim()
            ))
        }
    }

    fn databases(&self, what: &str) -> Result<String, String> {
        let config = self.person.config.display().to_string();
        self.as_person(&self.exe, &["databases", what, "--config", &config])
    }

    async fn download(&self) -> Result<Vec<u8>, String> {
        let name = update::asset_name(std::env::consts::OS, std::env::consts::ARCH)
            .ok_or("the release has no binary for this system")?;
        let release = Release {
            version: self.target.clone(),
            tag: format!("v{}", self.target),
        };
        let sums = text(asset(&release, update::SUMS, Duration::from_secs(60)).await?)?;
        let bundle = asset(&release, "SHA256SUMS.sigstore.json", Duration::from_secs(60)).await;
        check(&sums, bundle, &self.target)?;
        let expected = crate::provenance::only_digest(&sums, &name)?;
        let binary = asset(&release, &name, DOWNLOAD_WITHIN).await?;
        if update::sha256(&binary) != expected {
            return Err(format!("{name}'s SHA-256 is not the release's"));
        }
        Ok(binary)
    }
}

fn text(bytes: Vec<u8>) -> Result<String, String> {
    String::from_utf8(bytes).map_err(|_| "a release's file that is not text".into())
}

/// One of a release's files.
async fn asset(release: &Release, name: &str, within: Duration) -> Result<Vec<u8>, String> {
    #[cfg(feature = "try-updates")]
    if let Some(folder) = std::env::var_os("JACKBIRD_TRY_RELEASES") {
        let path = PathBuf::from(folder).join(&release.tag).join(name);
        return std::fs::read(&path).map_err(|error| format!("{}: {error}", path.display()));
    }
    update::asset(release, name, within).await
}

/// How long a version may take to answer; a trial need not wait as long.
fn ready_within() -> Duration {
    #[cfg(feature = "try-updates")]
    if let Some(seconds) = std::env::var("JACKBIRD_TRY_READY")
        .ok()
        .and_then(|text| text.parse().ok())
    {
        return Duration::from_secs(seconds);
    }
    READY_WITHIN
}

/// The sums are the release's, signed.
fn check(sums: &str, bundle: Result<Vec<u8>, String>, version: &str) -> Result<(), String> {
    #[cfg(feature = "try-updates")]
    if std::env::var_os("JACKBIRD_TRY_RELEASES").is_some() {
        eprintln!("jackbird-service: a trial: the signature is not checked");
        return Ok(());
    }
    crate::provenance::check_manifest(sums, &text(bundle?)?, version)
}

fn systemctl(what: &str) -> Result<(), String> {
    let out = Command::new("systemctl")
        .args([what, SERVICE])
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("systemctl: {error}"))?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "systemctl {what}: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

fn at(path: &Path) -> impl Fn(std::io::Error) -> String {
    let shown = path.display().to_string();
    move |error| format!("{shown}: {error}")
}

impl Steps for Machine {
    fn say(&mut self, phase: Phase, error: &str) {
        eprintln!(
            "jackbird-service: updating to {}: {phase:?}{}{error}",
            self.target,
            if error.is_empty() { "" } else { ": " }
        );
        let job = Job {
            target: self.target.clone(),
            phase,
            busy: phase.busy(),
            error: error.to_owned(),
        };
        let beside = Path::new(STATUS).with_extension("status.new");
        let written = std::fs::write(&beside, serde_json::json!(job).to_string())
            .and_then(|()| executable(&beside, 0o644))
            .and_then(|()| std::fs::rename(&beside, STATUS));
        if let Err(error) = written {
            eprintln!("jackbird-service: {STATUS}: {error}");
        }
    }

    fn fetch(&mut self) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| error.to_string())?;
        let binary = runtime.block_on(self.download())?;
        let fresh = self.fresh();
        std::fs::write(&fresh, binary)
            .and_then(|()| executable(&fresh, 0o755))
            .map_err(at(&fresh))?;
        let says = self.as_person(&fresh, &["--version"])?;
        if says == self.target {
            Ok(())
        } else {
            Err(format!("the release's binary says it is {says}"))
        }
    }

    fn keep(&mut self) -> Result<(), String> {
        std::fs::copy(&self.exe, KEPT).map(|_| ()).map_err(at(Path::new(KEPT)))
    }

    fn stop(&mut self) -> Result<(), String> {
        systemctl("stop")
    }

    fn save(&mut self) -> Result<(), String> {
        let port = self.databases("save")?;
        self.port = port.parse().map_err(|_| format!("the service's port: {port}"))?;
        Ok(())
    }

    fn swap(&mut self) -> Result<(), String> {
        std::fs::rename(self.fresh(), &self.exe).map_err(at(&self.exe))
    }

    fn start(&mut self, new: bool) -> Result<(), String> {
        let version = if new { &self.target } else { env!("JACKBIRD_VERSION") };
        // It may have failed too often for systemd to start it.
        let _ = systemctl("reset-failed");
        systemctl("start")?;
        if self.port == 0 {
            // Stopped before its port was known: started is all that can be told.
            return Ok(());
        }
        let within = ready_within();
        let until = Instant::now() + within;
        while Instant::now() < until {
            if install::answering(self.port).as_deref() == Some(version) {
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(500));
        }
        Err(format!("{version} did not answer in {} s", within.as_secs()))
    }

    fn unswap(&mut self) -> Result<(), String> {
        let fresh = self.fresh();
        std::fs::copy(KEPT, &fresh)
            .and_then(|_| executable(&fresh, 0o755))
            .and_then(|()| std::fs::rename(&fresh, &self.exe))
            .map_err(at(&self.exe))
    }

    fn restore(&mut self) -> Result<(), String> {
        self.databases("restore").map(|_| ())
    }

    fn forget(&mut self) {
        let _ = std::fs::remove_file(self.fresh());
        let _ = std::fs::remove_file(KEPT);
        if self.port != 0 {
            let _ = self.databases("forget");
        }
    }
}

fn executable(path: &Path, mode: u32) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode))
}

/// `apply-update`: one request, from the socket systemd gives it as its input.
pub fn run(person: Person) -> Result<(), String> {
    let stdin = std::io::stdin()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|error| error.to_string())?;
    let mut socket = std::os::unix::net::UnixStream::from(stdin);
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .map_err(|error| format!("it is started by its socket: {error}"))?;
    let mut asked = String::new();
    (&mut socket)
        .take(36)
        .read_to_string(&mut asked)
        .map_err(|error| error.to_string())?;
    let target = wanted(&asked, env!("JACKBIRD_VERSION")).ok_or("not a later version")?;
    let mut machine = Machine {
        target,
        person,
        exe: std::env::current_exe().map_err(|error| error.to_string())?,
        port: 0,
    };
    // Said before it answers, so that whoever asks next is told of this one, not the last.
    machine.say(Phase::Downloading, "");
    let _ = socket.write_all(b"OK\n");
    let _ = socket.shutdown(std::net::Shutdown::Both);
    match carry_out(&mut machine) {
        Phase::Success => Ok(()),
        phase => Err(format!("{phase:?}")),
    }
}

// ─── The person's databases ──────────────────────────────────────────────────────────────────────

/// A database's copy, or its journal's, beside it.
fn copy_of(path: &Path) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(".before-update");
    PathBuf::from(name)
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

fn remove(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(at(path)(error)),
        _ => Ok(()),
    }
}

/// `databases save | restore | forget`, run as the person with the service stopped: the people's
/// database and the library's catalogue, each with its journal, copied beside themselves, put back,
/// or the copies removed. The service's port, for whoever waits for it.
pub fn databases(what: &str, config: &Path) -> Result<u16, String> {
    let settings = Config::load(config)?;
    let library = if settings.library.is_empty() {
        config::default_library()
    } else {
        PathBuf::from(&settings.library)
    };
    for database in [config::database_path(config), library.join("catalogue.db")] {
        let (journal, index) = (beside(&database, "-wal"), beside(&database, "-shm"));
        match what {
            "save" => {
                for file in [&database, &journal] {
                    remove(&copy_of(file))?;
                }
                // The journal first: a copy of the database is there only once both are.
                for file in [&journal, &database] {
                    if file.exists() {
                        let copy = copy_of(file);
                        let part = beside(&copy, ".part");
                        std::fs::copy(file, &part)
                            .and_then(|_| std::fs::rename(&part, &copy))
                            .map_err(at(&copy))?;
                    }
                }
            }
            "restore" => {
                if !copy_of(&database).exists() {
                    continue;
                }
                remove(&journal)?;
                remove(&index)?;
                for file in [&database, &journal] {
                    let copy = copy_of(file);
                    if copy.exists() {
                        std::fs::rename(&copy, file).map_err(at(file))?;
                    }
                }
            }
            "forget" => {
                for file in [&database, &journal] {
                    remove(&copy_of(file))?;
                }
            }
            _ => return Err(format!("{what}: save, restore or forget")),
        }
    }
    Ok(settings.port)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct Told {
        did: Vec<String>,
        fails: Vec<&'static str>,
    }

    impl Told {
        fn does(&mut self, what: &str) -> Result<(), String> {
            self.did.push(what.to_owned());
            if self.fails.contains(&what) {
                Err(format!("no {what}"))
            } else {
                Ok(())
            }
        }
    }

    impl Steps for Told {
        fn say(&mut self, phase: Phase, error: &str) {
            self.did.push(format!("[{phase:?}{error}]"));
        }
        fn fetch(&mut self) -> Result<(), String> {
            self.does("fetch")
        }
        fn keep(&mut self) -> Result<(), String> {
            self.does("keep")
        }
        fn stop(&mut self) -> Result<(), String> {
            self.does("stop")
        }
        fn save(&mut self) -> Result<(), String> {
            self.does("save")
        }
        fn swap(&mut self) -> Result<(), String> {
            self.does("swap")
        }
        fn start(&mut self, new: bool) -> Result<(), String> {
            self.does(if new { "start new" } else { "start old" })
        }
        fn unswap(&mut self) -> Result<(), String> {
            self.does("unswap")
        }
        fn restore(&mut self) -> Result<(), String> {
            self.does("restore")
        }
        fn forget(&mut self) {
            self.did.push("forget".into());
        }
    }

    fn told(fails: &[&'static str]) -> (Phase, String) {
        let mut told = Told {
            fails: fails.to_vec(),
            ..Told::default()
        };
        (carry_out(&mut told), told.did.join(" "))
    }

    #[test]
    fn it_updates_and_undoes_what_does_not_start() {
        let good = "[Downloading] fetch keep [Installing] stop save swap [Restarting] start new";
        assert_eq!(told(&[]), (Phase::Success, format!("{good} forget [Success]")));
        assert_eq!(
            told(&["start new"]),
            (
                Phase::RolledBack,
                format!("{good} stop unswap restore start old forget [RolledBackno start new]")
            )
        );
        // What cannot be undone keeps its copies.
        let (phase, did) = told(&["start new", "restore"]);
        assert!(phase == Phase::RollbackFailed && !did.contains("forget"), "{did}");
    }

    #[test]
    fn until_the_binary_is_in_place_nothing_changes() {
        assert_eq!(
            told(&["fetch"]),
            (Phase::Failed, "[Downloading] fetch forget [Failedno fetch]".into())
        );
        for step in ["stop", "save", "swap"] {
            let (phase, did) = told(&[step]);
            assert_eq!(phase, Phase::Failed);
            assert!(
                did.contains("start old") && !did.contains("unswap") && !did.contains("restore"),
                "{did}"
            );
        }
    }

    #[test]
    fn it_takes_a_later_plain_version_alone() {
        assert_eq!(wanted("0.4.11", "0.4.10").as_deref(), Some("0.4.11"));
        for bad in [
            "",
            "0.4.10",
            "0.4.9",
            "v0.4.11",
            "0.4.11\n",
            "0.4.011",
            "0.4",
            "0.4.11.1",
            "0.4.11/..",
            "0.4.+11",
            "0.4.99999999999",
        ] {
            assert_eq!(wanted(bad, "0.4.10"), None, "{bad}");
        }
    }

    #[test]
    fn a_job_that_says_no_more_was_interrupted() {
        let text = r#"{"target":"0.4.11","phase":"installing"}"#;
        let now = read_job(text, Duration::ZERO).unwrap();
        assert!(now.busy && now.phase == Phase::Installing);
        let later = read_job(text, FORGOTTEN * 2).unwrap();
        assert!(!later.busy && later.phase == Phase::Interrupted);
        let done = r#"{"target":"0.4.11","phase":"rolledBack","error":"x"}"#;
        assert_eq!(read_job(done, FORGOTTEN * 2).unwrap().phase, Phase::RolledBack);
        assert_eq!(read_job("", Duration::ZERO), None);
    }

    #[test]
    fn databases_come_back_as_they_were() {
        let folder = std::env::temp_dir().join(format!("jackbird-databases-{}", std::process::id()));
        let library = folder.join("library");
        std::fs::create_dir_all(&library).unwrap();
        let config = folder.join("service.json");
        std::fs::write(
            &config,
            serde_json::json!({ "port": 4700, "library": library }).to_string(),
        )
        .unwrap();
        let people = folder.join("jackbird.db");
        let catalogue = library.join("catalogue.db");
        let journal = library.join("catalogue.db-wal");
        std::fs::write(&people, "people").unwrap();
        std::fs::write(&catalogue, "songs").unwrap();
        std::fs::write(&journal, "journal").unwrap();
        assert_eq!(databases("save", &config), Ok(4700));

        // What a new version may do to them: change one, and leave a journal where there was none.
        std::fs::write(&catalogue, "migrated").unwrap();
        std::fs::write(&journal, "other").unwrap();
        std::fs::write(library.join("catalogue.db-shm"), "index").unwrap();
        std::fs::write(folder.join("jackbird.db-wal"), "new").unwrap();
        databases("restore", &config).unwrap();
        assert_eq!(std::fs::read_to_string(&people).unwrap(), "people");
        assert_eq!(std::fs::read_to_string(&catalogue).unwrap(), "songs");
        assert_eq!(std::fs::read_to_string(&journal).unwrap(), "journal");
        assert!(!folder.join("jackbird.db-wal").exists() && !library.join("catalogue.db-shm").exists());

        databases("save", &config).unwrap();
        databases("forget", &config).unwrap();
        assert!(!copy_of(&catalogue).exists() && !copy_of(&people).exists());
        assert!(databases("else", &config).is_err());
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
