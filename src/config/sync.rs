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

    /// Only the state hub issues parcel locks (BR-SYN-02).
    pub fn issues_locks(&self) -> bool {
        self.tier == "state"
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
