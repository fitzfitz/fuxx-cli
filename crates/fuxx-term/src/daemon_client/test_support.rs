//! Helpers for tests of the service and its client, here and in the app (`test-support`): a
//! socket path in a temp folder, a service started on it with a quiet host, a `Create` for
//! `/bin/sh`.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::daemon::{self, Running};
use fuxx_wire::daemon::{CellPx as WireCell, Create, Dims};

/// A fresh socket path in its own temp folder.
pub fn temp_sock(name: &str) -> PathBuf {
    let dir = fuxx_base::test_temp::dir(&format!("fuxxc-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("d.sock")
}

/// An in-process daemon at a temp socket.
pub fn daemon(name: &str) -> (Running, PathBuf) {
    let path = temp_sock(name);
    (
        daemon::start(&path, daemon::IDLE_EXIT, daemon::quiet()).unwrap(),
        path,
    )
}

/// `Create` for `/bin/sh` with a `$ ` prompt: quick and the same everywhere.
pub fn sh_create(cols: u16, rows: u16) -> Create {
    let mut env: BTreeMap<String, String> = std::env::vars().collect();
    env.insert("SHELL".into(), "/bin/sh".into());
    env.insert("PS1".into(), "$ ".into());
    Create {
        cwd: None,
        startup: None,
        env,
        dims: Dims { cols, rows },
        cell_px: WireCell { w: 8, h: 16 },
        name: None,
        project: None,
        preset: None,
        program: None,
    }
}
