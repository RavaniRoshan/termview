use std::io::IsTerminal;

pub trait Env {
    fn get(&self, key: &str) -> Option<String>;
    fn stdout_is_tty(&self) -> bool;
    fn is_wsl(&self) -> bool;
}

#[derive(Debug, Clone, Copy)]
pub struct ProcessEnv;

impl Env for ProcessEnv {
    fn get(&self, key: &str) -> Option<String> {
        std::env::var(key).ok()
    }

    fn stdout_is_tty(&self) -> bool {
        std::io::stdout().is_terminal()
    }

    fn is_wsl(&self) -> bool {
        if self.get("WSL_DISTRO_NAME").is_some() || self.get("WSL_INTEROP").is_some() {
            return true;
        }
        std::fs::read_to_string("/proc/version")
            .map(|s| s.to_ascii_lowercase().contains("microsoft"))
            .unwrap_or(false)
    }
}

#[cfg(test)]
#[derive(Debug, Clone, Default)]
pub struct MapEnv {
    pub vars: std::collections::HashMap<String, String>,
    pub is_tty: bool,
    pub is_wsl: bool,
}

#[cfg(test)]
impl MapEnv {
    pub fn new(pairs: &[(&str, &str)], is_tty: bool) -> Self {
        Self {
            vars: pairs
                .iter()
                .map(|(k, v)| ((*k).to_string(), (*v).to_string()))
                .collect(),
            is_tty,
            is_wsl: false,
        }
    }

    pub fn wsl(mut self) -> Self {
        self.is_wsl = true;
        self
    }
}

#[cfg(test)]
impl Env for MapEnv {
    fn get(&self, key: &str) -> Option<String> {
        self.vars.get(key).cloned()
    }

    fn stdout_is_tty(&self) -> bool {
        self.is_tty
    }

    fn is_wsl(&self) -> bool {
        self.is_wsl
    }
}
