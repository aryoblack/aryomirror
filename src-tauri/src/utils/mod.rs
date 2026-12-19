use std::ffi::OsStr;
use std::process::Command;

use chrono::Utc;
use tokio::process::Command as TokioCommand;
use tracing_subscriber::{fmt, EnvFilter};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

pub fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("aryomirror=info,warn"));

    let _ = fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}

pub fn now_utc_rfc3339() -> String {
    Utc::now().to_rfc3339()
}

/// Spawns a `std::process::Command` without flashing a console window on Windows.
pub fn hidden_command<S: AsRef<OsStr>>(program: S) -> Command {
    let mut cmd = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}

/// Spawns a `tokio::process::Command` without flashing a console window on Windows.
pub fn hidden_tokio_command<S: AsRef<OsStr>>(program: S) -> TokioCommand {
    let mut cmd = TokioCommand::new(program);
    #[cfg(windows)]
    {
        cmd.creation_flags(CREATE_NO_WINDOW);
    }
    cmd
}
