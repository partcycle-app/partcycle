//! The app as the platform runs it: the binary in a process of its own.

use std::{
    net::{SocketAddr, TcpListener},
    process::{ExitStatus, Stdio},
    time::Duration,
};

use sqlx::PgPool;
use tokio::{
    net::TcpStream,
    process::{Child, Command},
};

pub struct App {
    pub addr: SocketAddr,
    process: Child,
    _spool: tempfile::TempDir,
}

impl App {
    /// Starts it on the test's database and waits until it listens.
    pub async fn start(db: &PgPool, env: &[(&str, &str)]) -> Self {
        let addr = {
            let free = TcpListener::bind("127.0.0.1:0").expect("no free port");
            free.local_addr().expect("no address")
        };
        let mut url = std::env::var("DATABASE_URL").expect("DATABASE_URL");
        let name = db
            .connect_options()
            .get_database()
            .expect("no database")
            .to_owned();
        url.truncate(url.rfind('/').expect("no path") + 1);
        url.push_str(&name);

        let spool = tempfile::tempdir().expect("no temp dir");
        let process = Command::new(env!("CARGO_BIN_EXE_api"))
            .env("DATABASE_URL", url)
            .env("LISTEN_ADDR", addr.to_string())
            .env("LOG_EMAILS", "true")
            .env("WEB_URL", "http://localhost")
            .env("SPOOL_DIR", spool.path())
            .envs(env.iter().copied())
            .stdout(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .expect("the app does not start");
        let mut app = Self {
            addr,
            process,
            _spool: spool,
        };
        app.connect().await;
        app
    }

    pub async fn connect(&mut self) -> TcpStream {
        loop {
            let ended = self.process.try_wait().expect("no status");
            assert_eq!(ended, None, "the app ended");
            if let Ok(stream) = TcpStream::connect(self.addr).await {
                return stream;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Asks it to stop, like the platform does, and waits for that.
    pub async fn stop(mut self) -> ExitStatus {
        let pid = self.process.id().expect("the app ended").to_string();
        let asked = Command::new("kill")
            .arg(pid)
            .status()
            .await
            .expect("no kill");
        assert!(asked.success());
        tokio::time::timeout(Duration::from_secs(15), self.process.wait())
            .await
            .expect("the app still runs")
            .expect("no status")
    }
}
