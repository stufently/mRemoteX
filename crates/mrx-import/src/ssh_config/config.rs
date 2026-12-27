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
    /// The first line of each of the two settings.
    pub(super) proxies: Vec<Proxy>,
}

impl Block {
    /// False: the setting has no meaning here.
    pub(super) fn take(&mut self, line: &Line) -> bool {
        // The whole line counts, with quotes and comments: `none %h` is a command.
        let is_none = line.rest.trim_start_matches([' ', '\t', '=']);
        let is_none = is_none.eq_ignore_ascii_case("none");
        let empty = String::new();
        // Only `takes_one` promises a value.
        let value = line.args.first().unwrap_or(&empty);
        match &*line.keyword {
            "hostname" => _ = self.host.get_or_insert_with(|| value.clone()),
            "user" => _ = self.user.get_or_insert_with(|| value.clone()),
            "port" => _ = self.port.get_or_insert_with(|| port(value)),
            "identityfile" | "identityfile2" => self.keys.push(value.clone()),
            "proxyjump" => self.add_proxy(if is_none { Proxy::NoJump } else { Proxy::Jump }),
            "proxycommand" => self.add_proxy(if is_none { Proxy::None } else { Proxy::Command }),
            _ => return false,
        }
        true
    }

    fn add_proxy(&mut self, proxy: Proxy) {
        let is_jump = |proxy| matches!(proxy, Proxy::Jump | Proxy::NoJump);
        let mut all = self.proxies.iter();
        if !all.any(|&other| is_jump(other) == is_jump(proxy)) {
            self.proxies.push(proxy);
        }
    }

    pub(super) fn says_something(&self) -> bool {
        let has_text = self.host.is_some() || self.user.is_some() || !self.keys.is_empty();
        has_text || self.port.is_some() || !self.proxies.is_empty()
    }
}

/// None: it is not a port.
pub(super) type Port = Option<u16>;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Proxy {
    /// `ProxyCommand none`: neither of the two.
    None,
    /// `ProxyJump none`: a `ProxyCommand` below still counts.
    NoJump,
    Jump,
    Command,
}

/// What counts after one more line.
pub(super) fn first_proxy(first: Option<Proxy>, next: Proxy) -> Proxy {
    match (first, next) {
        (None, _) | (Some(Proxy::NoJump), Proxy::None | Proxy::Command) => next,
        (Some(first), _) => first,
    }
}

/// Settings that have exactly one argument.
pub(super) fn takes_one(keyword: &str) -> bool {
    let all = ["hostname", "user", "port", "identityfile", "identityfile2"];
    all.contains(&keyword)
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
