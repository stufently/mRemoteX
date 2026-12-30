//! The script that the hooks of agents run, on servers with five versions of tmux and in three
//! shells. The agents here only have the names of the real ones.

mod cells;
mod clock;
#[path = "../../../mrx-ssh/tests/common/mod.rs"]
mod common;
mod input;
mod order;
mod panes;
mod process;
mod quiet;
mod stand;
mod table;
