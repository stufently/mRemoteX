//! What counts for one name: the first value of each setting, and all key files.

use std::collections::HashMap;

use super::SshConfigError;
use super::config::{Config, Port, Proxy, first_proxy};
use super::glob::matches;

/// Every name is compared with every pattern. A real file needs a thousandth of this.
const MAX_STEPS: usize = 50_000_000;
/// More are an error for `ssh`.
const MAX_KEYS: usize = 100;

/// As in the file, nothing is replaced yet.
#[derive(Default)]
pub(super) struct Settings<'a> {
    pub(super) host: Option<&'a str>,
    pub(super) user: Option<&'a str>,
    pub(super) port: Option<Port>,
    /// Each one once. `none` is still there.
    pub(super) keys: Vec<&'a str>,
    pub(super) has_more_keys: bool,
    pub(super) proxy: Option<Proxy>,
}

pub(super) struct Resolver<'a> {
    config: &'a Config,
    /// The scopes that have this very name.
    by_name: HashMap<&'a str, Vec<usize>>,
    with_patterns: Vec<usize>,
    /// The numbers of the blocks in each scope, and of those for all.
    blocks: Vec<Vec<usize>>,
    for_all: Vec<usize>,
    steps: usize,
}

impl<'a> Resolver<'a> {
    pub(super) fn new(config: &'a Config) -> Self {
        let mut by_name: HashMap<&str, Vec<usize>> = HashMap::new();
        let mut with_patterns = Vec::new();
        for (number, scope) in config.scopes.iter().enumerate() {
            for name in &scope.names {
                by_name.entry(name).or_default().push(number);
            }
            if !scope.patterns.is_empty() {
                with_patterns.push(number);
            }
        }
        let mut blocks = vec![Vec::new(); config.scopes.len()];
        let mut for_all = Vec::new();
        for (number, block) in config.blocks.iter().enumerate() {
            if block.says_something() {
                block
                    .scope
                    .map_or(&mut for_all, |scope| &mut blocks[scope])
                    .push(number);
            }
        }
        Self {
            config,
            by_name,
            with_patterns,
            blocks,
            for_all,
            steps: 0,
        }
    }

    /// None: every `Host` with this name is in an `Include` for others, or has the name
    /// with a `!`, too.
    pub(super) fn settings(&mut self, name: &str) -> Result<Option<Settings<'a>>, SshConfigError> {
        let named = self.by_name.get(name).cloned().unwrap_or_default();
        let mut scopes = named.clone();
        scopes.extend(&self.with_patterns);
        // An `Include` stands before what is in it, so its scope is decided first.
        scopes.sort_unstable();
        scopes.dedup();
        let mut fitting = Vec::new();
        for scope in scopes {
            if self.fits(name, scope, &named, &fitting)? {
                fitting.push(scope);
            }
        }
        if !named
            .iter()
            .any(|scope| fitting.binary_search(scope).is_ok())
        {
            return Ok(None);
        }
        let mut blocks = self.for_all.clone();
        for scope in fitting {
            blocks.extend(&self.blocks[scope]);
        }
        blocks.sort_unstable();
        let mut settings = Settings::default();
        for number in blocks {
            self.work(1)?;
            let block = &self.config.blocks[number];
            settings.host = settings.host.or(block.host.as_deref());
            settings.user = settings.user.or(block.user.as_deref());
            settings.port = settings.port.or(block.port);
            for &proxy in &block.proxies {
                settings.proxy = Some(first_proxy(settings.proxy, proxy));
            }
            for key in &block.keys {
                self.work(1 + settings.keys.len())?;
                if settings.keys.contains(&&**key) {
                    continue;
                }
                if settings.keys.len() == MAX_KEYS {
                    settings.has_more_keys = true;
                    break;
                }
                settings.keys.push(key);
            }
        }
        Ok(Some(settings))
    }

    fn fits(
        &mut self,
        name: &str,
        number: usize,
        named: &[usize],
        fitting: &[usize],
    ) -> Result<bool, SshConfigError> {
        let scope = &self.config.scopes[number];
        let is_outside = |parent: usize| fitting.binary_search(&parent).is_err();
        self.work(1)?;
        if scope.parent.is_some_and(is_outside) {
            return Ok(false);
        }
        for pattern in &scope.negated {
            if self.matches(name, pattern)? {
                return Ok(false);
            }
        }
        if named.binary_search(&number).is_ok() {
            return Ok(true);
        }
        for pattern in &scope.patterns {
            if self.matches(name, pattern)? {
                return Ok(true);
            }
        }
        Ok(false)
    }

    fn matches(&mut self, name: &str, pattern: &str) -> Result<bool, SshConfigError> {
        let mut steps = 0;
        let result = matches(name, pattern, &mut steps);
        self.work(steps)?;
        Ok(result)
    }

    fn work(&mut self, steps: usize) -> Result<(), SshConfigError> {
        self.steps += steps;
        if self.steps > MAX_STEPS {
            return Err(SshConfigError::TooBig);
        }
        Ok(())
    }
}
