//! Doppler Secrets Manager provider
//!
//! This provider integrates with Doppler to store and retrieve secrets using
//! the `doppler` CLI tool.
//!
//! # Authentication
//!
//! The Doppler CLI must be installed and authenticated:
//! - Install: <https://docs.doppler.com/docs/cli>
//! - Login: `doppler login`
//!
//! # URI Format
//!
//! `doppler://project/config`
//!
//! Where:
//! - `project` is your Doppler project name (e.g., "linear", "anthropic")
//! - `config` is the environment config (e.g., "dev", "stg", "prd")
//!
//! # Secret Naming
//!
//! Secrets are stored directly by key name. Unlike other providers, Doppler
//! uses a flat namespace within each project/config, so the secretspec project
//! and profile are not included in the key name.
//!
//! # Example
//!
//! ```bash
//! # Set up authentication
//! doppler login
//!
//! # Use with secretspec
//! secretspec config provider add doppler-linear "doppler://linear/dev"
//! secretspec set API_TOKEN --provider doppler-linear
//! secretspec check --provider doppler-linear
//! ```

use super::Provider;
use crate::config::Secret;
use crate::{Result, SecretSpecError};
use secrecy::{ExposeSecret, SecretString};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::io::Write;
use std::process::{Command, Stdio};
use url::Url;

/// Configuration for the Doppler provider.
///
/// Contains the Doppler project and config (environment) to use.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DopplerConfig {
    /// The Doppler project name (e.g., "linear", "anthropic")
    pub project: String,
    /// The Doppler config/environment (e.g., "dev", "stg", "prd")
    pub config: String,
}

impl Default for DopplerConfig {
    fn default() -> Self {
        Self {
            project: String::new(),
            config: String::new(),
        }
    }
}

impl TryFrom<&Url> for DopplerConfig {
    type Error = SecretSpecError;

    /// Creates a DopplerConfig from a URL.
    ///
    /// Parses a URL in the format `doppler://project/config`.
    ///
    /// # Examples
    ///
    /// ```ignore
    /// use url::Url;
    /// use secretspec::provider::doppler::DopplerConfig;
    ///
    /// let url = Url::parse("doppler://linear/dev").unwrap();
    /// let config: DopplerConfig = (&url).try_into().unwrap();
    /// assert_eq!(config.project, "linear");
    /// assert_eq!(config.config, "dev");
    /// ```
    fn try_from(url: &Url) -> std::result::Result<Self, Self::Error> {
        if url.scheme() != "doppler" {
            return Err(SecretSpecError::ProviderOperationFailed(format!(
                "Invalid scheme '{}' for doppler provider. Expected 'doppler'.",
                url.scheme()
            )));
        }

        // Extract project from host
        let project = url
            .host_str()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| {
                SecretSpecError::ProviderOperationFailed(
                    "Doppler project is required. Use format: doppler://project/config".to_string(),
                )
            })?
            .to_string();

        // Extract config from path (remove leading slash)
        let config = url
            .path()
            .trim_start_matches('/')
            .to_string();

        if config.is_empty() {
            return Err(SecretSpecError::ProviderOperationFailed(
                "Doppler config is required. Use format: doppler://project/config".to_string(),
            ));
        }

        Ok(Self { project, config })
    }
}

/// Doppler Secrets Manager provider.
///
/// This provider stores and retrieves secrets from Doppler using the
/// `doppler` CLI tool.
pub struct DopplerProvider {
    config: DopplerConfig,
}

crate::register_provider! {
    struct: DopplerProvider,
    config: DopplerConfig,
    name: "doppler",
    description: "Doppler secrets manager",
    schemes: ["doppler"],
    examples: ["doppler://project/config", "doppler://linear/dev"],
}

impl DopplerProvider {
    /// Creates a new DopplerProvider with the given configuration.
    pub fn new(config: DopplerConfig) -> Self {
        Self { config }
    }

    /// Executes a Doppler CLI command and returns its output.
    fn execute_doppler_command(&self, args: &[&str]) -> Result<String> {
        let mut cmd = Command::new("doppler");
        cmd.args(args);

        let output = match cmd.output() {
            Ok(output) => output,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Err(SecretSpecError::ProviderOperationFailed(
                    "Doppler CLI is not installed.\n\n\
                    To install it:\n  \
                    - macOS: brew install dopplerhq/cli/doppler\n  \
                    - Linux: See https://docs.doppler.com/docs/cli\n  \
                    - Nix: nix-env -iA nixpkgs.doppler\n\n\
                    After installation, run 'doppler login' to authenticate."
                        .to_string(),
                ));
            }
            Err(e) => return Err(e.into()),
        };

        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            if error_msg.contains("not logged in")
                || error_msg.contains("authentication")
                || error_msg.contains("token")
            {
                return Err(SecretSpecError::ProviderOperationFailed(
                    "Doppler authentication required. Please run 'doppler login' first."
                        .to_string(),
                ));
            }
            return Err(SecretSpecError::ProviderOperationFailed(
                error_msg.trim().to_string(),
            ));
        }

        String::from_utf8(output.stdout)
            .map_err(|e| SecretSpecError::ProviderOperationFailed(e.to_string()))
    }

    /// Gets a single secret value from Doppler.
    fn get_secret(&self, key: &str) -> Result<Option<String>> {
        let args = vec![
            "secrets",
            "get",
            key,
            "--plain",
            "--project",
            &self.config.project,
            "--config",
            &self.config.config,
        ];

        match self.execute_doppler_command(&args) {
            Ok(output) => {
                let value = output.trim();
                if value.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(value.to_string()))
                }
            }
            Err(SecretSpecError::ProviderOperationFailed(msg)) => {
                let msg_lower = msg.to_lowercase();
                // Only treat as "not found" if it's specifically about a secret, not project/config
                if msg_lower.contains("could not find requested secret")
                    || msg_lower.contains("secret not found")
                    || msg_lower.contains("secret does not exist")
                {
                    Ok(None)
                } else {
                    Err(SecretSpecError::ProviderOperationFailed(msg))
                }
            }
            Err(e) => Err(e),
        }
    }

    /// Downloads all secrets from Doppler as JSON.
    fn download_all_secrets(&self) -> Result<HashMap<String, String>> {
        let args = vec![
            "secrets",
            "download",
            "--format",
            "json",
            "--no-file",
            "--project",
            &self.config.project,
            "--config",
            &self.config.config,
        ];

        let output = self.execute_doppler_command(&args)?;
        let secrets: HashMap<String, String> = serde_json::from_str(&output).map_err(|e| {
            SecretSpecError::ProviderOperationFailed(format!(
                "Failed to parse Doppler secrets JSON: {}",
                e
            ))
        })?;

        // Filter out Doppler metadata keys
        Ok(secrets
            .into_iter()
            .filter(|(k, _)| !k.starts_with("DOPPLER_"))
            .collect())
    }
}

impl Provider for DopplerProvider {
    fn name(&self) -> &'static str {
        Self::PROVIDER_NAME
    }

    fn uri(&self) -> String {
        format!("doppler://{}/{}", self.config.project, self.config.config)
    }

    /// Retrieves a secret from Doppler.
    ///
    /// Note: The `project` and `profile` parameters from secretspec are ignored
    /// because Doppler uses its own project/config namespace specified in the URI.
    fn get(&self, _project: &str, key: &str, _profile: &str) -> Result<Option<SecretString>> {
        self.get_secret(key)
            .map(|opt| opt.map(|v| SecretString::new(v.into())))
    }

    /// Stores a secret in Doppler.
    ///
    /// Note: The `project` and `profile` parameters from secretspec are ignored
    /// because Doppler uses its own project/config namespace specified in the URI.
    fn set(&self, _project: &str, key: &str, value: &SecretString, _profile: &str) -> Result<()> {
        // Use doppler secrets set with stdin to avoid exposing value in process list
        let mut cmd = Command::new("doppler");
        cmd.args([
            "secrets",
            "set",
            key,
            "--project",
            &self.config.project,
            "--config",
            &self.config.config,
        ]);

        let mut child = cmd
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|e| {
                if e.kind() == std::io::ErrorKind::NotFound {
                    SecretSpecError::ProviderOperationFailed(
                        "Doppler CLI is not installed.".to_string(),
                    )
                } else {
                    e.into()
                }
            })?;

        if let Some(stdin) = child.stdin.as_mut() {
            stdin.write_all(value.expose_secret().as_bytes())?;
        }

        let output = child.wait_with_output()?;
        if !output.status.success() {
            let error_msg = String::from_utf8_lossy(&output.stderr);
            return Err(SecretSpecError::ProviderOperationFailed(
                error_msg.trim().to_string(),
            ));
        }

        Ok(())
    }

    fn allows_set(&self) -> bool {
        true
    }

    /// Discovers all secrets in the Doppler project/config.
    fn reflect(&self) -> Result<HashMap<String, Secret>> {
        let secrets = self.download_all_secrets()?;
        Ok(secrets
            .into_iter()
            .map(|(name, _)| {
                (
                    name.clone(),
                    Secret {
                        description: None,
                        required: Some(true),
                        default: None,
                        as_path: Some(false),
                        providers: None,
                    },
                )
            })
            .collect())
    }

    /// Batch retrieval of secrets from Doppler.
    ///
    /// Uses a single API call to download all secrets, then filters to requested keys.
    fn get_batch(
        &self,
        _project: &str,
        keys: &[&str],
        _profile: &str,
    ) -> Result<HashMap<String, SecretString>> {
        let all_secrets = self.download_all_secrets()?;
        Ok(all_secrets
            .into_iter()
            .filter(|(k, _)| keys.contains(&k.as_str()))
            .map(|(k, v)| (k, SecretString::new(v.into())))
            .collect())
    }
}

impl Default for DopplerProvider {
    fn default() -> Self {
        Self::new(DopplerConfig::default())
    }
}
