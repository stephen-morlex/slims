use laravel::config::Section;

/// How officers sign in (B1.5).
#[derive(Debug, Clone, Section)]
pub struct Login {
    /// Whether a one-time SMS code follows the password; off until SMS delivery is in place.
    #[env("LOGIN_SMS_CODE", default = false)]
    pub sms_code: bool,
}

pub fn login() -> Login {
    laravel::config().section::<Login>().clone()
}
