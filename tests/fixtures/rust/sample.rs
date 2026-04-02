use std::collections::HashMap;
use std::io::{self, Read};

const MAX_RETRIES: usize = 3;
static COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

pub struct Config {
    pub name: String,
    pub debug: bool,
    pub options: HashMap<String, String>,
}

pub enum Status {
    Active,
    Inactive,
    Error(String),
}

pub trait Configurable {
    fn configure(&mut self, config: &Config) -> Result<()>;
    fn name(&self) -> &str;
}

pub trait Serializable: Configurable {
    fn serialize(&self) -> Vec<u8>;
    fn deserialize(data: &[u8]) -> Result<Self>
    where
        Self: Sized;
}

impl Config {
    pub fn new(name: String) -> Self {
        Self {
            name,
            debug: false,
            options: HashMap::new(),
        }
    }

    pub fn with_debug(mut self) -> Self {
        self.debug = true;
        self
    }

    pub fn set_option(&mut self, key: String, value: String) {
        self.options.insert(key, value);
    }
}

impl Configurable for Config {
    fn configure(&mut self, config: &Config) -> Result<()> {
        self.name = config.name.clone();
        Ok(())
    }

    fn name(&self) -> &str {
        &self.name
    }
}

pub fn run(config: Config) -> Result<()> {
    let _name = config.name();
    Ok(())
}

pub fn create_default() -> Config {
    Config::new("default".to_string())
}

mod internal {
    pub fn helper() -> i32 {
        42
    }
}
