mod agents;
mod alerting;
mod answer_first;
mod answers;
mod asking;
mod check_boxes;
mod chosen_key;
mod click_outside;
mod clipboard;
mod close_key;
mod closing;
mod conflict;
mod connecting;
mod connections;
mod copying;
mod dark_colors;
mod data;
mod description;
mod drop_marks;
mod editing;
mod files;
mod find;
mod find_links;
mod find_over;
mod find_spoken;
mod fixture;
mod foreign;
mod full_screen;
mod import;
mod interrupted;
mod jobs;
mod key_list;
mod launch;
mod leaks;
mod line;
mod links;
mod locked;
mod login_limits;
mod logins;
mod master;
mod master_agreed;
mod master_files;
mod master_saving;
mod master_still_open;
mod master_unreadable;
mod master_warnings;
mod meanwhile;
mod new_secrets;
mod passwords;
mod preferences;
mod problems;
mod properties;
mod questions;
mod quick;
mod quick_line;
mod quick_secret;
mod refused;
mod refused_connecting;
mod remembering;
mod replacing;
mod report;
mod restoring;
mod saving;
mod screen_reader;
mod search;
mod secrets;
mod sessions;
mod settings_file;
mod shell_ends;
mod shell_fixture;
mod shells;
mod side;
mod side_properties;
mod side_questions;
mod sizes;
mod state;
mod tab_bar;
mod tab_names;
mod tmux;
mod top_level;
mod tree;
mod tries;
mod trusted_again;
mod under_output;

use std::io::Read;
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::time::Instant;

use gpui_kit::component::WindowExt as _;
use gpui_kit::test::TestWindowExt as _;
use gpui_kit::{AnyWindowHandle, App, TestAppContext, WindowOptions, px, size};
use mrx_ssh::{HostId, HostKeyPrompt as _, HostKeyQuestion, HostKeyStore, SessionEvent, SshError};
use tokio::sync::oneshot;

use super::keys::NextTab;
use super::questions::QUESTION_TICK;
use super::sizes::{RESIZE_DELAY, RESIZE_PAUSE};
use super::*;
use crate::host_keys::Notice;
use crate::session_tab::TabState;
use crate::strings;
use fixture::Fixture;

/// A server that accepts connections and says nothing.
fn silent_server() -> (TcpListener, u16) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    // An earlier server can have had the same one.
    while crate::started::take(port) {}
    (listener, port)
}

/// Waits until the other side closes the connection.
fn wait_for_end(mut connection: TcpStream) {
    let limit = Some(Duration::from_secs(10));
    connection.set_read_timeout(limit).unwrap();
    let mut greeting = Vec::new();
    match connection.read_to_end(&mut greeting) {
        Ok(_) => {}
        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {}
        Err(error) => panic!("still open: {error}"),
    }
}

fn no_answer(answer: &mut oneshot::Receiver<bool>) -> bool {
    answer.try_recv() == Err(oneshot::error::TryRecvError::Empty)
}
