//! What the real `ssh` says, and what is read here, in the same form.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use mrx_core::{Expect, NodeKind};
use tempfile::TempDir;

use super::super::resolve::Resolver;
use super::super::{Machine, nodes, read};

#[derive(PartialEq, Debug, Default)]
pub(super) struct Answer {
    pub(super) host: String,
    pub(super) user: String,
    pub(super) port: String,
    /// `ProxyJump`, `ProxyCommand` or nothing.
    pub(super) proxy: String,
    /// As they stand in the file.
    pub(super) keys: Vec<String>,
}

pub(super) fn machine() -> Machine {
    let name = Command::new("id").arg("-un").output().unwrap().stdout;
    let env = ["HOME", "SECRET_TOKEN"].map(|name| (name.to_owned(), std::env::var(name)));
    let env = env
        .into_iter()
        .filter_map(|(name, value)| Some((name, value.ok()?)));
    Machine {
        home: std::env::var_os("HOME").unwrap().into(),
        user: String::from_utf8(name).unwrap().trim().to_owned(),
        env: env.collect(),
    }
}

/// None: `ssh` refuses the file. `has_keys`: otherwise it names the standard ones.
pub(super) fn theirs(file: &Path, name: &str, has_keys: bool) -> Option<Answer> {
    let mut ssh = Command::new("ssh");
    let output = ssh.arg("-G").arg("-F").arg(file).arg(name).output();
    let output = output.unwrap();
    if !output.status.success() {
        return None;
    }
    let mut answer = Answer::default();
    for line in String::from_utf8(output.stdout).unwrap().lines() {
        let (setting, value) = line.split_once(' ').unwrap_or((line, ""));
        let value = value.to_owned();
        match setting {
            "hostname" => answer.host = value,
            "user" => answer.user = value,
            "port" => answer.port = value,
            "proxyjump" => answer.proxy = "ProxyJump".to_owned(),
            "proxycommand" => answer.proxy = "ProxyCommand".to_owned(),
            "identityfile" if has_keys => answer.keys.push(value),
            _ => {}
        }
    }
    Some(answer)
}

/// Of every server in the file.
pub(super) fn ours(file: &Path, machine: &Machine) -> Option<BTreeMap<String, Answer>> {
    let config = read::read(file, machine).ok()?;
    let contents = nodes::contents(&config, machine).ok()?;
    let mut resolver = Resolver::new(&config);
    let mut answers = BTreeMap::new();
    for node in contents.import.nodes {
        let NodeKind::Server { host, .. } = node.kind else {
            continue;
        };
        let expects = node.expects.unwrap();
        let settings = resolver.settings(&node.origin.key).ok()??;
        let Expect::Exactly(port) = expects.port else {
            panic!("a port from a folder");
        };
        let user = match expects.user {
            Expect::Exactly(user) => user.unwrap_or_default(),
            Expect::FromFolder => machine.user.clone(),
        };
        let needs = node.description.strip_prefix("Needs ");
        let proxy = needs.and_then(|text| Some(text.split_once(':')?.0));
        let answer = Answer {
            host,
            user,
            port: port.to_string(),
            proxy: proxy.unwrap_or_default().to_owned(),
            keys: settings.keys.into_iter().map(str::to_owned).collect(),
        };
        answers.insert(node.origin.key, answer);
    }
    Some(answers)
}

pub(super) struct Folder(TempDir);

impl Folder {
    /// In `~/.ssh`, where a relative `Include` begins.
    pub(super) fn new(machine: &Machine) -> Self {
        fs::create_dir_all(machine.ssh_dir()).unwrap();
        Self(TempDir::new_in(machine.ssh_dir()).unwrap())
    }

    /// `@` in a text stands for the name of this folder.
    pub(super) fn write(&self, name: &str, text: &str) -> PathBuf {
        let folder = self.0.path().file_name().unwrap().to_str().unwrap();
        let path = self.0.path().join(name);
        fs::write(&path, text.replace('@', folder)).unwrap();
        path
    }
}
