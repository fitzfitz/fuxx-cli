//! fuxx's agent browser without its window (Arch 4a, design 2026-12-27, layer 1): how scripts are run in a
//! page and its outline as text (`scripts`), what an agent does there and hears of it (`drive`), what is a web address or a local page (`address`), the
//! shims that bring a program's own browser opening to fuxx (`open_shims`), a `browser.*` request read
//! into a command (`command`), its answer as text (`answer`), a part of a page someone picked (`pick`), where it
//! is in your code (`source`), the two tools an agent tab gets (`tools`), what an agent is told of it (`message`), and the comments kept on a page
//! until they are sent (`comments`), and Chrome's DevTools protocol, spoken without IO (`cdp`), the screens a page is shown as on (`device`), and what the program that finds or downloads one
//! says (`getting`). The pages and windows are
//! `fuxx-browser-ui`'s.
//! Must not: depend on GPUI, on WebKit or on the app.

pub mod address;
pub mod answer;
pub mod cdp;
pub mod command;
pub mod comments;
pub mod device;
pub mod dialog;
pub mod drive;
pub mod getting;
pub mod message;
pub mod open_shims;
pub mod pick;
pub mod scripts;
pub mod source;
pub mod tools;
