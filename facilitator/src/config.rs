//! Chain-specific configuration types for the x402 facilitator server.
//!
//! This module provides chain-specific configuration types that extend the base
//! [`x402_types::config::Config`] with support for multiple blockchain families
//! (EVM, Solana, Aptos).
//!
//! The core configuration loading logic, environment variable resolution, and CLI
//! argument parsing are provided by [`x402_types::config`]. This module adds:
//!
//! - [`ChainConfig`] - Enum representing chain-specific configuration variants
//! - [`ChainsConfig`] - Collection of chain configurations with custom serialization
//! - [`Config`] - Type alias combining base config with chain-specific types
//!
//! # Configuration File Format
//!
//! See [`x402_types::config`] for the full configuration file format. The `chains`
//! section uses CAIP-2 chain identifiers as keys:
//!
//! ```json
//! {
//!   "chains": {
//!     "eip155:84532": {
//!       "rpc_url": "https://sepolia.base.org",
//!       "signer_private_key": "0x..."
//!     },
//!     "solana:5eykt4UsFv8P8NJdTREpY1vzqKqZKvdp": {
//!       "rpc_url": "https://api.devnet.solana.com",
//!       "signer_private_key": "base58..."
//!     }
//!   }
//! }
//! ```

use serde::{Deserialize, Serialize};
use std::ops::Deref;
use x402_types::chain::ChainId;

#[cfg(feature = "chain-aptos")]
use x402_chain_aptos::chain as aptos;
#[cfg(feature = "chain-aptos")]
use x402_chain_aptos::chain::config::{AptosChainConfig, AptosChainConfigInner};
#[cfg(feature = "chain-eip155")]
use x402_chain_eip155::chain as eip155;
#[cfg(feature = "chain-eip155")]
use x402_chain_eip155::chain::config::{Eip155ChainConfig, Eip155ChainConfigInner};
#[cfg(feature = "chain-solana")]
use x402_chain_solana::chain as solana;
#[cfg(feature = "chain-solana")]
use x402_chain_solana::chain::config::{SolanaChainConfig, SolanaChainConfigInner};
#[cfg(feature = "chain-tron")]
use x402_chain_tron::chain as tron;
#[cfg(feature = "chain-tron")]
use x402_chain_tron::chain::config::{TronChainConfig, TronChainConfigInner};

/// Server configuration.
///
/// Fields use serde defaults that fall back to environment variables,
/// then to hardcoded defaults.
pub type Config = x402_types::config::Config<ChainsConfig>;

/// Configuration for a specific chain.
///
/// This enum represents chain-specific configuration that varies by chain family
/// (EVM vs Solana vs Aptos). The chain family is determined by the CAIP-2 prefix of the
/// chain identifier key (e.g., "eip155:" for EVM, "solana:" for Solana, "aptos:" for Aptos).
#[derive(Debug, Clone)]
pub enum ChainConfig {
    /// EVM chain configuration (for chains with "eip155:" prefix).
    #[cfg(feature = "chain-eip155")]
    Eip155(Box<Eip155ChainConfig>),
    /// Solana chain configuration (for chains with "solana:" prefix).
    #[cfg(feature = "chain-solana")]
    Solana(Box<SolanaChainConfig>),
    /// Aptos chain configuration (for chains with "aptos:" prefix).
    #[cfg(feature = "chain-aptos")]
    Aptos(Box<AptosChainConfig>),
    /// TRON chain configuration (for chains with "tron:" prefix).
    #[cfg(feature = "chain-tron")]
    Tron(Box<TronChainConfig>),
}

/// Configuration for chains.
///
/// This is a wrapper around `Vec<ChainConfig>` that provides custom serialization
/// as a map where keys are CAIP-2 chain identifiers.
#[derive(Debug, Clone, Default)]
pub struct ChainsConfig(pub Vec<ChainConfig>);

impl Deref for ChainsConfig {
    type Target = Vec<ChainConfig>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl Serialize for ChainsConfig {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        use serde::ser::SerializeMap;

        let chains = &self.0;
        #[allow(unused_mut)] // For when no chain features enabled
        let mut map = serializer.serialize_map(Some(chains.len()))?;
        for chain_config in chains {
            match chain_config {
                #[cfg(feature = "chain-eip155")]
                ChainConfig::Eip155(config) => {
                    let chain_id = config.chain_id();
                    let inner = &config.inner;
                    map.serialize_entry(&chain_id, inner)?;
                }
                #[cfg(feature = "chain-solana")]
                ChainConfig::Solana(config) => {
                    let chain_id = config.chain_id();
                    let inner = &config.inner;
                    map.serialize_entry(&chain_id, inner)?;
                }
                #[cfg(feature = "chain-aptos")]
                ChainConfig::Aptos(config) => {
                    let chain_id = config.chain_id();
                    let inner = &config.inner;
                    map.serialize_entry(&chain_id, inner)?;
                }
                #[cfg(feature = "chain-tron")]
                ChainConfig::Tron(config) => {
                    let chain_id = config.chain_id();
                    let inner = &config.inner;
                    map.serialize_entry(&chain_id, inner)?;
                }
                #[allow(unreachable_patterns)] // For when no chain features enabled
                _ => unreachable!("ChainConfig variant not enabled in this build"),
            }
        }
        map.end()
    }
}

impl<'de> Deserialize<'de> for ChainsConfig {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        use serde::de::{MapAccess, Visitor};
        use std::fmt;

        struct ChainsVisitor;

        impl<'de> Visitor<'de> for ChainsVisitor {
            type Value = ChainsConfig;

            fn expecting(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
                formatter.write_str("a map of chain identifiers to chain configurations")
            }

            fn visit_map<M>(self, mut access: M) -> Result<Self::Value, M::Error>
            where
                M: MapAccess<'de>,
            {
                #[allow(unused_mut)] // For when no chain features enabled
                let mut chains = Vec::with_capacity(access.size_hint().unwrap_or(0));

                while let Some(chain_id) = access.next_key::<ChainId>()? {
                    let namespace = chain_id.namespace();
                    #[allow(unused_variables)] // For when no chain features enabled
                    let config = match namespace {
                        #[cfg(feature = "chain-eip155")]
                        eip155::EIP155_NAMESPACE => {
                            let inner: Eip155ChainConfigInner = access.next_value()?;
                            let config = Eip155ChainConfig {
                                chain_reference: chain_id
                                    .try_into()
                                    .map_err(|e| serde::de::Error::custom(format!("{}", e)))?,
                                inner,
                            };
                            ChainConfig::Eip155(Box::new(config))
                        }
                        #[cfg(feature = "chain-solana")]
                        solana::SOLANA_NAMESPACE => {
                            let inner: SolanaChainConfigInner = access.next_value()?;
                            let config = SolanaChainConfig {
                                chain_reference: chain_id
                                    .try_into()
                                    .map_err(|e| serde::de::Error::custom(format!("{}", e)))?,
                                inner,
                            };
                            ChainConfig::Solana(Box::new(config))
                        }
                        #[cfg(feature = "chain-aptos")]
                        aptos::APTOS_NAMESPACE => {
                            let inner: AptosChainConfigInner = access.next_value()?;
                            let config = AptosChainConfig {
                                chain_reference: chain_id
                                    .try_into()
                                    .map_err(|e| serde::de::Error::custom(format!("{}", e)))?,
                                inner,
                            };
                            ChainConfig::Aptos(Box::new(config))
                        }
                        #[cfg(feature = "chain-tron")]
                        tron::TRON_NAMESPACE => {
                            let inner: TronChainConfigInner = access.next_value()?;
                            let chain_reference = tron::TronChainReference::try_from(&chain_id)
                                .map_err(|e| serde::de::Error::custom(format!("{e}")))?;
                            let config = TronChainConfig {
                                chain_reference,
                                inner,
                            };
                            ChainConfig::Tron(Box::new(config))
                        }
                        _ => {
                            return Err(serde::de::Error::custom(format!(
                                "Unexpected namespace: {}",
                                namespace
                            )));
                        }
                    };
                    #[allow(unreachable_code)] // For when no chain features enabled
                    chains.push(config)
                }

                Ok(ChainsConfig(chains))
            }
        }

        deserializer.deserialize_map(ChainsVisitor)
    }
}

#[cfg(all(test, feature = "chain-eip155"))]
mod tests {
    use super::*;
    use x402_chain_eip155::{KnownNetworkEip155, KnownSonicEip155};

    #[test]
    fn sonic_example_loads_with_v2_exact_only() {
        let mut json: serde_json::Value =
            serde_json::from_str(include_str!("../config.sonic.json.example")).unwrap();
        json["chains"]["eip155:146"]["signers"] = serde_json::json!([
            "0x0000000000000000000000000000000000000000000000000000000000000001"
        ]);
        json["chains"]["eip155:146"]["rpc"][0]["http"] = serde_json::json!("http://localhost:8545");
        let config: Config = serde_json::from_value(json).unwrap();

        assert_eq!(config.chains().len(), 1);
        let chains = serde_json::to_value(config.chains()).unwrap();
        assert!(chains.get(ChainId::sonic().to_string()).is_some());
        assert_eq!(config.schemes().len(), 1);
        let scheme = &config.schemes()[0];
        assert!(scheme.enabled);
        assert_eq!(scheme.id, "v2-eip155-exact");
        assert!(scheme.chains.matches(&ChainId::sonic()));
        assert!(!scheme.chains.matches(&ChainId::base()));
    }
}
