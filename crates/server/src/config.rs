use std::{
    env,
    net::{AddrParseError, SocketAddr},
};

#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub bind_address: SocketAddr,
}

impl Config {
    pub fn from_env() -> Result<Self, AddrParseError> {
        let address = env::var("BIND_ADDRESS").unwrap_or_else(|_| "127.0.0.1:3000".into());

        Ok(Self {
            bind_address: address.parse()?,
        })
    }
}
