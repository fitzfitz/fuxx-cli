//! Your login shell's environment, read once per run: what an SSH session starts from, and where
//! the agents' programs are looked for. Must not: be asked on the UI thread the first time (it runs
//! a shell).

use std::ffi::OsStr;
use std::sync::OnceLock;
use std::time::Duration;

/// At most this long for the login shell to print its environment (once per run).
const LOGIN_ENV_CAP: Duration = Duration::from_secs(3);

/// The variables in `env -0` output, in order. Each is `NAME=value` ended by a NUL (a value may
/// hold newlines); text an rc file printed before them is dropped, as is anything after the
/// last NUL and a name that isn't one. The login shell's own `PWD`, `OLDPWD`, `SHLVL` and `_`
/// are left out: they describe that shell, not the session.
pub fn parse_env(text: &str) -> Vec<(String, String)> {
    let Some((records, _unended)) = text.rsplit_once('\0') else {
        return Vec::new();
    };
    records
        .split('\0')
        .filter_map(|record| {
            let (name, value) = record.split_once('=')?;
            // A name never holds a newline: before one is what an rc file printed.
            let name = name.rsplit('\n').next().unwrap_or(name);
            let valid = name.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            let own = matches!(name, "PWD" | "OLDPWD" | "SHLVL" | "_");
            (valid && !own).then(|| (name.to_string(), value.to_string()))
        })
        .collect()
}

/// The environment `shell` gives an interactive login (`shell -ilc 'command env -0'`, no
/// stdin), as your terminal's sessions get it. `None` if it fails, prints none, or takes longer
/// than `timeout` (it is killed then). Blocks, so off the UI thread.
pub fn capture_login_env(shell: &OsStr, timeout: Duration) -> Option<Vec<(String, String)>> {
    let mut command = std::process::Command::new(shell);
    command.args(["-ilc", "command env -0"]);
    let (ok, text) = fuxx_base::proc::run_plain(&mut command, timeout)?;
    let env = parse_env(&text);
    (ok && !env.is_empty()).then_some(env)
}

/// Your login shell's environment, read once per run (the first call blocks up to
/// `LOGIN_ENV_CAP`, so off the UI thread): SSH sessions start from it, so ssh finds what it
/// would in your terminal (`PATH` for a ProxyCommand's tools, `SSH_AUTH_SOCK`, …). `None` if it
/// couldn't be read: fuxx's own is used.
pub fn login_env() -> Option<&'static [(String, String)]> {
    LOGIN_ENV
        .get_or_init(|| {
            let shell = portable_pty::CommandBuilder::new_default_prog().get_shell();
            let env = capture_login_env(OsStr::new(&shell), LOGIN_ENV_CAP);
            if env.is_none() {
                eprintln!("[fuxx] ssh: could not read {shell}'s environment; using fuxx's own");
            }
            env
        })
        .as_deref()
}

/// `login_env` if it has been read already; never blocks.
pub fn login_env_read() -> Option<&'static [(String, String)]> {
    LOGIN_ENV.get().and_then(Option::as_deref)
}

static LOGIN_ENV: OnceLock<Option<Vec<(String, String)>>> = OnceLock::new();

#[cfg(test)]
#[path = "login_env_tests.rs"]
mod tests;
