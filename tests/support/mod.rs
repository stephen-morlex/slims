#![allow(dead_code)]

use ladm_domain::{DeviceKind, Enrolment, LandClass, LandEvent, Parcel, RightGrant, RightType, SurveyMethod};
use laravel::str;
use laravel::testing::prelude::*;
use signing::DeviceKey;
use sync_core::{Bundle, ChainHead, Envelope, Outbox};

pub const DEVICE: &str = "tablet-7";
pub const OFFICE: &str = "terekeka-county";

/// A square boundary about 100 m on a side, `offset` boundaries east of a point near Juba.
pub fn square(offset: f64) -> String {
    let (x, y, side) = (31.58 + offset * 0.0009, 4.85, 0.0009);

    format!(
        "POLYGON(({x} {y},{x2} {y},{x2} {y2},{x} {y2},{x} {y}))",
        x2 = x + side,
        y2 = y + side
    )
}

pub fn parcel(boundary_wkt: String) -> Parcel {
    Parcel {
        parcel_id: str::uuid().to_string(),
        land_class: LandClass::Community,
        survey_method: SurveyMethod::HandheldGps,
        boundary_wkt,
        county: "Terekeka".into(),
        payam: "Gemmaiza".into(),
        accuracy_m: Some(5.0),
    }
}

pub fn ownership(parcel_id: &str, party_ref: &str) -> LandEvent {
    LandEvent::RightGranted(RightGrant {
        rrr_id: str::uuid().to_string(),
        parcel_id: parcel_id.into(),
        party_ref: party_ref.into(),
        right_type: RightType::CustomaryOwnership,
        terms: Default::default(),
    })
}

/// A field tablet with its own key and outbox, enrolled at the relay under test.
pub struct Tablet {
    pub outbox: Outbox,
    pub public_key: String,
}

impl Tablet {
    pub async fn enrolled() -> laravel::Result<Self> {
        Self::enrolled_as(DEVICE, OFFICE, DeviceKind::Tablet).await
    }

    pub async fn enrolled_as(device_id: &str, office_id: &str, kind: DeviceKind) -> laravel::Result<Self> {
        let tablet = Self::unenrolled_as(device_id, office_id);
        enroll(device_id, office_id, kind, &tablet.public_key).await?;

        Ok(tablet)
    }

    pub fn unenrolled() -> Self {
        Self::unenrolled_as(DEVICE, OFFICE)
    }

    pub fn unenrolled_as(device_id: &str, office_id: &str) -> Self {
        let key = DeviceKey::generate().unwrap();
        let public_key = key.public_key_base64();

        Self {
            outbox: Outbox::new(device_id, office_id, key, ChainHead::genesis()),
            public_key,
        }
    }

    pub fn bundle(&self, envelopes: &[Envelope]) -> String {
        let bundle = Bundle {
            device_id: self.outbox.device_id.clone(),
            envelopes: envelopes.to_vec(),
        };

        String::from_utf8(bundle.to_courier_bytes()).unwrap()
    }

    pub fn seal(&mut self, event: LandEvent) -> Envelope {
        self.outbox.seal(event, "2026-12-04T09:00:00Z")
    }

    pub fn record(&mut self, parcel: &Parcel) -> Envelope {
        self.seal(LandEvent::ParcelRecorded(parcel.clone()))
    }
}

pub fn bundle(envelopes: &[Envelope]) -> String {
    let bundle = Bundle {
        device_id: DEVICE.into(),
        envelopes: envelopes.to_vec(),
    };

    String::from_utf8(bundle.to_courier_bytes()).unwrap()
}

pub async fn admin_unit(path: &str, level: &str) -> laravel::Result<()> {
    let parent = path.rsplit_once('.').map(|(parent, _)| parent.to_string());
    let name = path.to_string();

    laravel::db::query!(
        "INSERT INTO admin_units (path, level, name, parent_path) VALUES ({path}, {level}, {name}, {parent})
         ON CONFLICT (path) DO NOTHING"
    )
    .insert()
    .await?;

    Ok(())
}

/// A user holding a role, granted directly so tests need not go through an administrator.
pub async fn officer(role_code: &str, jurisdiction_path: Option<&str>) -> laravel::Result<app::models::User> {
    let user = app::models::User::factory().create().await?;
    let user_id = user.id as i64;
    let now = laravel::now().timestamp();

    laravel::db::query!(
        "INSERT INTO role_assignments (user_id, role_code, jurisdiction_path, granted_by, granted_at)
         VALUES ({user_id}, {role_code}, {jurisdiction_path}, {user_id}, {now})"
    )
    .insert()
    .await?;

    Ok(user)
}

pub async fn enroll(device_id: &str, office_id: &str, kind: DeviceKind, public_key: &str) -> laravel::Result<()> {
    let enrolment = Enrolment {
        device_id: device_id.into(),
        office_id: office_id.into(),
        kind,
        public_key: public_key.into(),
    };
    let outcome = app::actions::devices::enroll(&app::support::actor::Actor::system(), &enrolment).await?;
    assert_eq!(outcome, app::actions::devices::Enrolled::Enrolled);

    Ok(())
}

/// A county relay this tier trusts, with the key it signs requests and courier packages with.
pub struct Relay {
    pub id: String,
    pub office_id: String,
    pub key: DeviceKey,
}

impl Relay {
    pub async fn enrolled(id: &str, office_id: &str) -> laravel::Result<Self> {
        let key = DeviceKey::generate().unwrap();
        enroll(id, office_id, DeviceKind::Relay, &key.public_key_base64()).await?;

        Ok(Self {
            id: id.into(),
            office_id: office_id.into(),
            key,
        })
    }

    pub fn headers(&self, method: &str, path: &str, body: &[u8]) -> [(&'static str, String); 3] {
        app::support::signed_request::sign_with(&self.key, &self.id, method, path, body)
    }
}

/// Sends a request to this app signed by a relay.
pub async fn signed(
    app: &Application,
    relay: &Relay,
    method: &str,
    path: &str,
    body: Option<serde_json::Value>,
) -> laravel::testing::TestResponse {
    let bytes = body
        .as_ref()
        .map(|body| serde_json::to_vec(body).unwrap())
        .unwrap_or_default();
    let mut request = match method {
        "GET" => app.get(path),
        "POST" => app.post(path),
        "DELETE" => app.delete(path),
        other => panic!("unsupported method {other}"),
    };
    for (name, value) in relay.headers(method, path, &bytes) {
        request = request.header(name, value);
    }
    if !bytes.is_empty() {
        request = request.header("content-type", "application/json").body(bytes);
    }

    request.await
}

/// The test hub's secret key; a county app built with [`county_app`] trusts its public key.
pub const HUB_SECRET: &str = "FWapDbo9vJ8IYy8sAwuyl7FyBAEb0eclFttfBZzgitk=";
pub const HUB_URL: &str = "https://ces-hub.test";

/// An app configured as a county relay below the test hub.
pub fn county_app() -> Application {
    let hub_public_key = DeviceKey::from_base64(HUB_SECRET).unwrap().public_key_base64();

    app::testing::configure()
        .with_envs([
            ("SYNC_TIER", "county".to_string()),
            ("SYNC_UPSTREAM_URL", HUB_URL.to_string()),
            ("SYNC_UPSTREAM_DEVICE_ID", "ces-hub".to_string()),
            ("SYNC_UPSTREAM_PUBLIC_KEY", hub_public_key),
        ])
        .create()
}

/// The tier above, as a test plays it: its device ID and the key that signs its feed.
pub struct Hub {
    pub id: &'static str,
    pub key: DeviceKey,
    pub feed: Outbox,
}

impl Hub {
    pub fn new() -> Self {
        let key = DeviceKey::from_base64(HUB_SECRET).unwrap();
        let feed_key = DeviceKey::from_base64(HUB_SECRET).unwrap();

        Self {
            id: "ces-hub",
            feed: Outbox::new("ces-hub#downstream", "ces-state", feed_key, ChainHead::genesis()),
            key,
        }
    }

    pub fn publish(&mut self, event: LandEvent) -> Envelope {
        self.feed.seal(event, "2026-12-04T09:00:00Z")
    }

    pub fn feed(&self, envelopes: &[Envelope]) -> serde_json::Value {
        serde_json::to_value(Bundle {
            device_id: "ces-hub#downstream".into(),
            envelopes: envelopes.to_vec(),
        })
        .unwrap()
    }
}

/// This app's own public key, from the test configuration.
pub fn own_public_key() -> String {
    app::config::sync::sync().key().unwrap().public_key_base64()
}
