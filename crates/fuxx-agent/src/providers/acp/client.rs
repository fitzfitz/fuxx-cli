//! What speaks to an agent: `fuxx_acp`'s ACP client with the agent's profile, or `fuxx_codex`'s client for Codex's
//! app-server (M11ax) — both behind `fuxx_acp::AgentClient`. Owns: `Client`, and what counts as its answer. Must not: name an agent's details.

use crate::providers::{Catalog, Probe};
use fuxx_acp::{AcpClient, AcpProfile, AgentClient, OpenOptions};

/// What speaks to the agent.
#[derive(Clone, Copy)]
pub(super) enum Client {
    /// ACP, through `fuxx_acp` with the agent's profile.
    Acp(&'static dyn AcpProfile),
    /// Codex's own app-server, through `fuxx_codex`.
    Codex,
}

impl Client {
    pub(super) fn command(self) -> Vec<String> {
        match self {
            Client::Acp(profile) => profile.command(),
            Client::Codex => fuxx_codex::command(),
        }
    }

    pub(super) fn program(self) -> &'static str {
        match self {
            Client::Acp(profile) => profile.program(),
            Client::Codex => fuxx_codex::PROGRAM,
        }
    }

    /// The environment that starts the agent on an account's `folder` (M11aw); empty: it has only its own login.
    pub(super) fn account_env(self, folder: &std::path::Path) -> Vec<(String, String)> {
        match self {
            Client::Acp(profile) => profile.account_env(folder),
            Client::Codex => fuxx_codex::account_env(folder),
        }
    }

    /// The agent's own folder for a session started with `env`, where its sessions are kept (M11az).
    pub(super) fn session_home(
        self,
        env: &[(String, String)],
        home: &std::path::Path,
    ) -> Option<std::path::PathBuf> {
        match self {
            Client::Acp(profile) => profile.session_home(env, home),
            Client::Codex => Some(fuxx_codex::session_home(env, home)),
        }
    }

    /// The environment the agent's own process always needs (M11bj).
    pub(super) fn process_env(self) -> Vec<(String, String)> {
        match self {
            Client::Acp(profile) => profile.process_env(),
            Client::Codex => Vec::new(),
        }
    }

    /// The agent's own commands to log in, read its status and log out (M11aw).
    pub(super) fn account_ways(self) -> fuxx_acp::AccountWays {
        match self {
            Client::Acp(profile) => profile.account_ways(),
            Client::Codex => fuxx_codex::ACCOUNT_WAYS,
        }
    }

    /// The words the agent's session fails with when it isn't logged in (M11av), if it has them.
    pub(super) fn login_hint(self) -> Option<&'static str> {
        match self {
            Client::Acp(profile) => profile.login_hint(),
            Client::Codex => Some(fuxx_codex::LOGIN_HINT),
        }
    }

    /// The short process that lists its models without opening a session, when it can be asked so (M11bk).
    pub(super) fn models_probe(self) -> Option<Probe> {
        match self {
            Client::Acp(_) => None,
            Client::Codex => Some(Probe {
                argv: self.command(),
                stdin: fuxx_codex::list_models_lines(env!("CARGO_PKG_VERSION")),
                until: Some(|line| fuxx_codex::list_models_reply(line).is_some()),
                env: self.process_env(),
            }),
        }
    }

    /// Its first message (`hello`) and the answer to it.
    pub(super) fn hello_probe(self, hello: Vec<String>) -> Probe {
        Probe {
            argv: self.command(),
            stdin: hello,
            until: Some(is_result),
            env: self.process_env(),
        }
    }

    /// The list in what `models_probe` printed.
    pub(super) fn read_models(self, outputs: &[String]) -> Result<Catalog, String> {
        let answer = match self {
            Client::Acp(_) => None,
            Client::Codex => outputs
                .iter()
                .flat_map(|o| o.lines())
                .find_map(fuxx_codex::list_models_reply),
        };
        let menus = answer.unwrap_or_else(|| Err("no list".into()))?;
        Ok(super::catalog::app_catalog(&menus))
    }

    pub(super) fn open(self, opts: OpenOptions) -> Box<dyn AgentClient> {
        match self {
            Client::Acp(profile) => Box::new(AcpClient::new(profile, opts)),
            Client::Codex => Box::new(fuxx_codex::CodexClient::new(opts)),
        }
    }
}

/// Whether `line` answers a request with a result (not an error, nor something the agent says by itself).
fn is_result(line: &str) -> bool {
    #[derive(serde::Deserialize)]
    struct Answer {
        #[serde(rename = "id")]
        _id: serde::de::IgnoredAny,
        #[serde(rename = "result")]
        _result: serde::de::IgnoredAny,
    }
    serde_json::from_str::<Answer>(line).is_ok()
}
