//! OpenCode has no hooks that run a command. Its window loads this file instead, which runs the
//! same script with the same command.

/// Goes up with every change of the text, as that of the script. It is also in the first line.
pub const REVISION: u32 = 1;
pub const TEXT: &str = include_str!("opencode.ts");
/// In the folder with the settings of OpenCode. Its own folder is all that is needed: no file of a
/// person has to name it.
pub const PATH: &str = "plugins/mremotex/tui.ts";
