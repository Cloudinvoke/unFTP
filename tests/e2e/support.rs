use std::{
    env, fmt, fs,
    net::{SocketAddr, TcpListener},
    path::Path,
    process::{Child, Command, ExitStatus, Stdio},
    thread,
    time::{Duration, Instant},
};
use tempfile::TempDir;

pub const PAYLOAD: &[u8] = b"real FTP client interoperability\n";
pub const TLS: &[&str] = &[
    "--ftps-certs-file",
    "server.pem",
    "--ftps-key-file",
    "server.key",
];
const CLIENT_TIMEOUT: Duration = Duration::from_secs(30);

pub struct Fixture {
    dir: TempDir,
}

impl Fixture {
    pub fn new() -> Self {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("root")).unwrap();
        fs::write(dir.path().join("root/payload"), PAYLOAD).unwrap();
        Self { dir }
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    // Generate short-lived certificates with a local CA and an unrelated client
    // certificate. Curl verifies the server's loopback IP against its SAN.
    pub fn certificates(&self, mutual: bool) {
        self.run(
            "openssl",
            &[
                "req",
                "-x509",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-days",
                "1",
                "-subj",
                "/CN=unFTP e2e CA",
                "-addext",
                "basicConstraints=critical,CA:TRUE",
                "-addext",
                "keyUsage=critical,keyCertSign,cRLSign",
                "-keyout",
                "ca.key",
                "-out",
                "ca.pem",
            ],
        )
        .success();

        self.sign_certificate(
            "server",
            "extendedKeyUsage=serverAuth\nsubjectAltName=IP:127.0.0.1\n",
        );
        if mutual {
            self.sign_certificate("client", "extendedKeyUsage=clientAuth\n");
            self.run(
                "openssl",
                &[
                    "req",
                    "-x509",
                    "-newkey",
                    "rsa:2048",
                    "-nodes",
                    "-days",
                    "1",
                    "-subj",
                    "/CN=Untrusted e2e client",
                    "-addext",
                    "extendedKeyUsage=clientAuth",
                    "-keyout",
                    "untrusted.key",
                    "-out",
                    "untrusted.pem",
                ],
            )
            .success();
        }
    }

    fn sign_certificate(&self, name: &str, extensions: &str) {
        let key = format!("{name}.key");
        let csr = format!("{name}.csr");
        let cert = format!("{name}.pem");
        let ext = format!("{name}.ext");
        fs::write(self.path().join(&ext), extensions).unwrap();
        self.run(
            "openssl",
            &[
                "req",
                "-new",
                "-newkey",
                "rsa:2048",
                "-nodes",
                "-subj",
                &format!("/CN={name}"),
                "-keyout",
                &key,
                "-out",
                &csr,
            ],
        )
        .success();
        self.run(
            "openssl",
            &[
                "x509",
                "-req",
                "-in",
                &csr,
                "-CA",
                "ca.pem",
                "-CAkey",
                "ca.key",
                "-CAcreateserial",
                "-days",
                "1",
                "-extfile",
                &ext,
                "-out",
                &cert,
            ],
        )
        .success();
    }

    pub fn start(&self, args: &[&str], vars: &[(&str, &str)]) -> Server<'_> {
        // Reserve both addresses together so parallel fixtures cannot pick the
        // same port while choosing their addresses. The binary binds them after
        // spawn, so a released port can still be claimed by another process.
        // Passive sockets use port 0 and are assigned by the OS on each transfer.
        let ftp = TcpListener::bind("127.0.0.1:0").unwrap();
        let http = TcpListener::bind("127.0.0.1:0").unwrap();
        let ftp_addr = ftp.local_addr().unwrap();
        let http_addr = http.local_addr().unwrap();
        let log = self.path().join("unftp.log");
        let log_file = fs::File::create(&log).unwrap();
        let mut command = Command::new(env!("CARGO_BIN_EXE_unftp"));
        command
            .current_dir(self.path())
            .args([
                "--bind-address",
                &ftp_addr.to_string(),
                "--bind-address-http",
                &http_addr.to_string(),
                "--root-dir",
                "root",
                "--passive-ports",
                "0-0",
                "--log-level",
                "info",
            ])
            .args(args)
            .stdin(Stdio::null())
            .stdout(log_file.try_clone().unwrap())
            .stderr(log_file);
        for (key, _) in env::vars_os() {
            if key.to_string_lossy().starts_with("UNFTP_") {
                command.env_remove(key);
            }
        }
        command.envs(vars.iter().copied());
        drop((ftp, http));
        let child = command
            .spawn()
            .unwrap_or_else(|error| panic!("could not start {command:?}: {error}"));
        let mut server = Server {
            fixture: self,
            child,
            ftp_addr,
            http_addr,
        };
        let deadline = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = server.child.try_wait().unwrap() {
                panic!("unFTP exited during startup with {status}\n{command:?}");
            }
            if fs::read_to_string(&log)
                .unwrap()
                .contains("Address already in use")
            {
                panic!("unFTP could not bind its test ports\n{command:?}");
            }
            // /health probes the FTP listener and only returns 200 once both
            // servers can respond. /ready alone doesn't probe FTP.
            let ready = Command::new(executable("curl"))
                .args([
                    "--disable",
                    "--noproxy",
                    "*",
                    "--fail",
                    "--silent",
                    "--max-time",
                    "1",
                ])
                .arg(server.http_url("health"))
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .unwrap_or_else(|error| {
                    panic!("could not run curl for the HTTP health probe: {error}")
                });
            if ready.success() {
                return server;
            }
            assert!(
                Instant::now() < deadline,
                "unFTP did not become healthy\n{command:?}"
            );
            thread::sleep(Duration::from_millis(30));
        }
    }

    pub fn run(&self, program: &str, args: &[&str]) -> ClientOutput {
        let stdout = tempfile::tempfile().unwrap();
        let stderr = tempfile::tempfile().unwrap();
        let mut command = Command::new(executable(program));
        command
            .current_dir(self.path())
            .args(args)
            .stdin(Stdio::null())
            .stdout(stdout.try_clone().unwrap())
            .stderr(stderr.try_clone().unwrap())
            .env("NO_PROXY", "*")
            .env("no_proxy", "*")
            .env("LC_ALL", "C");
        let description = format!("{command:?}");
        let mut child = command
            .spawn()
            .unwrap_or_else(|error| panic!("could not run {description}: {error}"));
        let deadline = Instant::now() + CLIENT_TIMEOUT;
        let (status, timed_out) = loop {
            if let Some(status) = child.try_wait().unwrap() {
                break (status, false);
            }
            if Instant::now() >= deadline {
                let _ = child.kill();
                break (child.wait().unwrap(), true);
            }
            thread::sleep(Duration::from_millis(20));
        };
        // Files keep verbose clients from blocking on a full pipe.
        use std::io::{Read, Seek};
        fn bytes(mut file: fs::File) -> Vec<u8> {
            file.rewind().unwrap();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            data
        }
        let output = ClientOutput {
            description,
            status,
            stdout: bytes(stdout),
            stderr: bytes(stderr),
        };
        assert!(
            !timed_out,
            "client timed out after {CLIENT_TIMEOUT:?}\n{output}"
        );
        output
    }
}

fn executable(program: &str) -> std::ffi::OsString {
    env::var_os(format!("UNFTP_E2E_{}", program.to_ascii_uppercase()))
        .unwrap_or_else(|| program.into())
}

pub struct ClientOutput {
    description: String,
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl ClientOutput {
    pub fn success(&self) {
        assert!(self.status.success(), "{self}");
    }

    pub fn equals(&self, bytes: &[u8]) {
        self.success();
        assert_eq!(self.stdout, bytes, "{self}");
    }

    pub fn rejected(&self, reply: &str) {
        assert!(
            !self.status.success() && String::from_utf8_lossy(&self.stderr).contains(reply),
            "expected {reply}\n{self}"
        );
    }

    pub fn assert_reply(&self, command: &str, code: u16) {
        let trace = String::from_utf8_lossy(&self.stderr);
        let sent = format!("> {command}");
        let expected = format!("< {code} ");
        let reply = trace
            .lines()
            .skip_while(|line| !line.starts_with(&sent))
            .find(|line| line.starts_with("< "));
        assert!(
            reply.is_some_and(|line| line.starts_with(&expected)),
            "expected {code} after {command}\n{self}"
        );
    }
}

impl fmt::Display for ClientOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}\nexit: {}\nstdout:\n{}\nstderr:\n{}",
            self.description,
            self.status,
            String::from_utf8_lossy(&self.stdout),
            String::from_utf8_lossy(&self.stderr)
        )
    }
}

pub struct Server<'a> {
    fixture: &'a Fixture,
    child: Child,
    pub ftp_addr: SocketAddr,
    http_addr: SocketAddr,
}

impl Server<'_> {
    pub fn url(&self, scheme: &str, path: &str) -> String {
        format!("{scheme}://{}/{path}", self.ftp_addr)
    }

    pub fn http_url(&self, path: &str) -> String {
        format!("http://{}/{path}", self.http_addr)
    }

    pub fn curl(&self, path: &str, args: &[&str]) -> ClientOutput {
        let mut command = vec![
            "--disable",
            "--verbose",
            "--silent",
            "--show-error",
            "--noproxy",
            "*",
            "--user",
            "anonymous:test",
        ];
        let url = self.url("ftp", path);
        command.extend_from_slice(args);
        command.push(&url);
        self.fixture.run("curl", &command)
    }

    pub fn lftp(&self, script: &str) -> ClientOutput {
        let script = format!(
            "set cmd:fail-exit yes; set net:timeout 5; set net:max-retries 1; set xfer:timeout 8; \
             set ssl:ca-file ca.pem; open -u anonymous,test ftp://{}; {script}; bye",
            self.ftp_addr
        );
        self.fixture.run("lftp", &["--norc", "-d", "-c", &script])
    }

    pub fn python(&self, scenario: &str, args: &[&str]) -> ClientOutput {
        let port = self.ftp_addr.port().to_string();
        let mut command = vec![
            "-I",
            "-c",
            include_str!("ftplib_checks.py"),
            &port,
            scenario,
        ];
        command.extend_from_slice(args);
        self.fixture.run("python3", &command)
    }

    pub fn wget(&self, scheme: &str, args: &[&str]) -> ClientOutput {
        let mut command = vec![
            "--no-config",
            "--no-proxy",
            "--tries=1",
            "--timeout=8",
            "--server-response",
        ];
        let url = self.url(scheme, "payload");
        command.extend_from_slice(args);
        command.push(&url);
        self.fixture.run("wget", &command)
    }
}

impl Drop for Server<'_> {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
        if thread::panicking() {
            let log = fs::read_to_string(self.fixture.path().join("unftp.log"));
            eprintln!(
                "unFTP logs:\n{}",
                log.unwrap_or_else(|error| error.to_string())
            );
        }
    }
}
