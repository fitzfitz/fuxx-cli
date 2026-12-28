//! The terminal's own actions, bound to its "Terminal" key context. Must not: act; the view does.

use gpui::actions;

// Bound in main.rs with the "Terminal" key context. GPUI runs key bindings before `on_key_down`,
// so these win over the byte mapping. The command-block actions (M11l): ⇧⌘↑ / ⇧⌘↓ / ⇧⌘C; Copy
// Command, Copy Command and Output and Rerun Command have no keys (the palette, the chip).
actions!(
    terminal,
    [
        Paste,
        ScrollPageUp,
        ScrollPageDown,
        PrevCommand,
        NextCommand,
        CopyCommandOutput,
        CopyCommand,
        CopyCommandAndOutput,
        RerunCommand
    ]
);
