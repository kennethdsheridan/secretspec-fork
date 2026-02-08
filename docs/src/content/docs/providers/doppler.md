---
title: Doppler Provider
description: Doppler secrets manager integration
---

The Doppler provider integrates with Doppler for centralized secrets management across teams and environments.

## Prerequisites

Install Doppler CLI:
```bash
# macOS
brew install dopplerhq/cli/doppler

# Linux
curl -sLf --retry 3 --tlsv1.2 --proto "=https" 'https://packages.doppler.com/public/cli/gpg.DE2A7741A397C129.key' | sudo gpg --dearmor -o /usr/share/keyrings/doppler-archive-keyring.gpg
echo "deb [signed-by=/usr/share/keyrings/doppler-archive-keyring.gpg] https://packages.doppler.com/public/cli/deb/debian any-version main" | sudo tee /etc/apt/sources.list.d/doppler-cli.list
sudo apt update && sudo apt install doppler

# Nix
nix-env -iA nixpkgs.doppler
```

## Configuration

### URI Format

```bash
doppler://project/config
```

Where:
- `project` is your Doppler project name (e.g., "my-app", "backend")
- `config` is the environment config (e.g., "dev", "stg", "prd")

### Authentication

```bash
# Interactive login
doppler login

# Service token (CI/CD)
export DOPPLER_TOKEN=dp.st.xxxx
```

## Usage

```bash
# Set a secret
secretspec set API_KEY --provider doppler://my-app/dev
Enter value for API_KEY: sk-123456

# Get a secret
secretspec get API_KEY --provider doppler://my-app/dev

# Run with secrets
secretspec run --provider doppler://my-app/dev -- npm start

# Check all secrets
secretspec check --provider doppler://my-app/prd

# Different environments
secretspec run --provider doppler://my-app/dev -- npm run dev
secretspec run --provider doppler://my-app/prd -- npm start
```

## Provider Aliases

Configure aliases for easier access:

```bash
secretspec config provider add dev "doppler://my-app/dev"
secretspec config provider add prod "doppler://my-app/prd"
```

Then use:
```bash
secretspec run --provider dev -- npm start
```

## Notes

- Secrets are stored directly by key name in Doppler's project/config namespace
- The secretspec project and profile are not included in the Doppler key name
- Batch operations use `doppler secrets download` for efficiency
- Secret values are passed via stdin to avoid exposure in process lists
