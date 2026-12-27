//! All files as one list of blocks. What an `Include` brings stands in its place.

use super::lines::Line;

/// No `Debug`: it holds somebody's servers.
#[derive(Default)]
pub(super) struct Config {
    pub(super) scopes: Vec<Scope>,
    pub(super) blocks: Vec<Block>,
    /// Every name that stands for one server, as often as it is there.
    pub(super) names: Vec<String>,
    /// Settings without a meaning here, and how often they are there.
    pub(super) others: Vec<(String, usize)>,
    /// Paths out of `Include` that were not read.
    pub(super) refused: Vec<String>,
}

/// For whom the lines after a `Host` are.
#[derive(Default)]
pub(super) struct Scope {
    /// That of the `Include` which has brought this one. It must fit, too. None: all.
    pub(super) parent: Option<usize>,
    pub(super) names: Vec<String>,
    pub(super) patterns: Vec<String>,
    /// Without the `!`. Whoever fits here is out.
    pub(super) negated: Vec<String>,
}

/// The first value of each setting between two lines that change the scope.
#[derive(Default)]
pub(super) struct Block {
    pub(super) scope: Option<usize>,
    pub(super) host: Option<String>,
    pub(super) user: Option<String>,
    pub(super) port: Option<Port>,
    pub(super) keys: Vec<String>,
    pub(super) proxy: Option<Proxy>,
}

impl Block {
    /// False: the setting has no meaning here.
    pub(super) fn take(&mut self, line: &Line) -> bool {
        let Some(value) = line.args.first() else {
            // Only `takes_one` promises a value.
            return is_proxy(&line.keyword);
        };
        let proxy = |proxy| {
            if value.eq_ignore_ascii_case("none") {
                Proxy::None
            } else {
                proxy
            }
        };
        match &*line.keyword {
            "hostname" => _ = self.host.get_or_insert_with(|| value.clone()),
            "user" => _ = self.user.get_or_insert_with(|| value.clone()),
            "port" => _ = self.port.get_or_insert_with(|| port(value)),
            "identityfile" | "identityfile2" => self.keys.push(value.clone()),
            "proxyjump" => _ = self.proxy.get_or_insert(proxy(Proxy::Jump)),
            "proxycommand" => _ = self.proxy.get_or_insert(proxy(Proxy::Command)),
            _ => return false,
        }
        true
    }

    pub(super) fn says_something(&self) -> bool {
        let has_text = self.host.is_some() || self.user.is_some() || !self.keys.is_empty();
        has_text || self.port.is_some() || self.proxy.is_some()
    }
}

/// None: it is not a port.
pub(super) type Port = Option<u16>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Proxy {
    /// Said to be none.
    None,
    Jump,
    Command,
}

/// Settings that have exactly one argument.
pub(super) fn takes_one(keyword: &str) -> bool {
    let all = ["hostname", "user", "port", "identityfile", "identityfile2"];
    all.contains(&keyword)
}

fn is_proxy(keyword: &str) -> bool {
    matches!(keyword, "proxyjump" | "proxycommand")
}

fn port(text: &str) -> Port {
    // The only service whose number is the same everywhere.
    if text == "ssh" {
        return Some(22);
    }
    // `parse` alone would also take "+22".
    let is_number = text.bytes().all(|byte| byte.is_ascii_digit());
    text.parse().ok().filter(|&port| is_number && port != 0)
}
