use crate::config::sync::Sync;
use crate::models::User;

/// Who caused a write, for the audit trail: an officer, an enrolled device, or this tier itself.
#[derive(Debug, Clone, PartialEq)]
pub struct Actor {
    pub user_id: Option<u64>,
    pub device_id: Option<String>,
    pub office_id: String,
    pub ip_address: Option<String>,
}

impl Actor {
    pub fn user(user: &User, ip_address: Option<String>) -> Self {
        Self {
            user_id: Some(user.id),
            device_id: None,
            office_id: this_office(),
            ip_address,
        }
    }

    pub fn device(device_id: &str, office_id: &str) -> Self {
        Self {
            user_id: None,
            device_id: Some(device_id.to_string()),
            office_id: office_id.to_string(),
            ip_address: None,
        }
    }

    pub fn system() -> Self {
        Self {
            user_id: None,
            device_id: None,
            office_id: this_office(),
            ip_address: None,
        }
    }
}

fn this_office() -> String {
    laravel::config().section::<Sync>().office_id.clone()
}
