use laravel::config::Section;

/// This tier's identity in the store-and-forward chain.
#[derive(Debug, Clone, Section)]
pub struct Sync {
    /// The ID this relay seals its own outbox events under.
    #[env("SYNC_DEVICE_ID", default = "county-relay")]
    pub device_id: String,

    /// The office this relay belongs to.
    #[env("SYNC_OFFICE_ID", default = "county-office")]
    pub office_id: String,

    /// The relay's base64 Ed25519 secret key, which signs its outbox and audit log; generate one with `cargo run -- sync:key`.
    #[env("SYNC_SIGNING_KEY")]
    pub signing_key: Option<String>,

    /// This server's tier: `county` (relay), `state` (hub, which issues parcel locks) or `national`.
    #[env("SYNC_TIER", default = "county")]
    pub tier: String,

    /// The base URL of the tier above, such as `https://ces-hub.example.org`; empty at the top tier.
    #[env("SYNC_UPSTREAM_URL")]
    pub upstream_url: Option<String>,

    /// The tier above's device ID, which signs its downstream feed and courier packages.
    #[env("SYNC_UPSTREAM_DEVICE_ID")]
    pub upstream_device_id: Option<String>,

    /// The tier above's base64 public key.
    #[env("SYNC_UPSTREAM_PUBLIC_KEY")]
    pub upstream_public_key: Option<String>,
}

/// The three tiers of the store-and-forward chain (B1.4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Tier {
    /// A county relay: serves field tablets, asks its state hub for locks.
    County,
    /// A state hub: issues parcel locks and serves its county relays.
    State,
    /// The national tier: receives from state hubs and publishes national rule sets.
    National,
}

impl Tier {
    pub fn parse(value: &str) -> Option<Self> {
        match value.trim().to_ascii_lowercase().as_str() {
            "county" => Some(Self::County),
            "state" => Some(Self::State),
            "national" => Some(Self::National),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::County => "County relay",
            Self::State => "State hub",
            Self::National => "National",
        }
    }
}

/// What a tier is allowed to do.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Authority {
    pub issues_locks: bool,
    pub publishes_rule_sets: bool,
    pub serves_relays: bool,
    pub serves_field_devices: bool,
}

/// One tier above this one, as configured.
#[derive(Debug, Clone)]
pub struct Upstream {
    pub url: String,
    pub device_id: String,
    pub public_key: String,
}

impl Sync {
    pub fn key(&self) -> laravel::Result<signing::DeviceKey> {
        signing::DeviceKey::from_base64(self.signing_key.as_deref().unwrap_or_default())
            .map_err(|error| laravel::Error::msg(format!("SYNC_SIGNING_KEY: {error}")))
    }

    /// This server's tier, or `None` when `SYNC_TIER` names none of them.
    pub fn tier(&self) -> Option<Tier> {
        Tier::parse(&self.tier)
    }

    /// Only the state hub issues parcel locks (BR-SYN-02).
    pub fn issues_locks(&self) -> bool {
        self.tier() == Some(Tier::State)
    }

    /// What this tier may do, from its tier and whether a tier sits above it (B1.4).
    pub fn authority(&self) -> Authority {
        let tier = self.tier();
        let top = self.upstream().is_none();

        Authority {
            issues_locks: tier == Some(Tier::State),
            publishes_rule_sets: top,
            serves_relays: matches!(tier, Some(Tier::State | Tier::National)),
            serves_field_devices: tier == Some(Tier::County),
        }
    }

    /// Everything wrong with this tier's settings; empty when it can run (B1.4).
    pub fn problems(&self) -> Vec<String> {
        let mut problems = Vec::new();

        match self.tier() {
            None => problems.push(format!(
                "SYNC_TIER is \"{}\"; it must be county, state or national.",
                self.tier
            )),
            Some(Tier::County) if self.upstream().is_none() => problems.push(
                "A county relay needs its state hub: set SYNC_UPSTREAM_URL, SYNC_UPSTREAM_DEVICE_ID and SYNC_UPSTREAM_PUBLIC_KEY."
                    .into(),
            ),
            Some(Tier::National) if self.upstream().is_some() => {
                problems.push("The national tier is the top tier: leave SYNC_UPSTREAM_* empty.".into())
            }
            _ => {}
        }

        if let Some(upstream) = self.upstream()
            && !signing::is_public_key(&upstream.public_key)
        {
            problems.push("SYNC_UPSTREAM_PUBLIC_KEY is not a base64 Ed25519 public key.".into());
        }
        if self.key().is_err() {
            problems.push("SYNC_SIGNING_KEY is missing or invalid; generate one with `cargo run -- sync:key`.".into());
        }

        problems
    }

    /// The tier above, when its URL, device ID and key are all set.
    pub fn upstream(&self) -> Option<Upstream> {
        let present = |value: &Option<String>| {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(String::from)
        };

        Some(Upstream {
            url: present(&self.upstream_url)?.trim_end_matches('/').to_string(),
            device_id: present(&self.upstream_device_id)?,
            public_key: present(&self.upstream_public_key)?,
        })
    }

    /// The chain this tier's downstream feed is sealed under, kept apart from its upstream outbox chain.
    pub fn downstream_chain(&self) -> String {
        format!("{}#downstream", self.device_id)
    }
}

pub fn sync() -> Sync {
    laravel::config().section::<Sync>().clone()
}
