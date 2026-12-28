//! The actions more than one feature answers or asks for (Arch 4b): each keeps the name its keys, the palette and the
//! shortcuts page know it by. Must not: hold an action only one feature has, or act on any.

use gpui::actions;

actions!(
    terminal,
    [
        /// ⌘C: the focused surface's selection, wherever it is (a terminal, a file tab, an agent tab).
        Copy
    ]
);

actions!(
    context_menu,
    [
        /// ⇧F10 (and the context-menu key): the focused surface's menu, at its caret or
        /// selection.
        ShowMenu
    ]
);

actions!(
    workspace,
    [
        /// The branch switcher, for the followed terminal's repo.
        SwitchBranch
    ]
);
