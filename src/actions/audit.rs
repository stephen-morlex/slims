//! The append-only audit log: every write is chained to the one before and signed by this tier's key (BR-AUD-01).

use laravel::db;
use serde::Serialize;
use serde_json::Value;

use crate::config::sync::Sync;
use crate::support::actor::Actor;

const GENESIS_HASH: &str = sync_core::GENESIS_HASH;

/// One change to record: what changed, its state before and after, and why.
pub struct Change<'a> {
    pub entity_type: &'a str,
    pub entity_id: &'a str,
    pub action: &'a str,
    pub before: Option<&'a Value>,
    pub after: Option<&'a Value>,
    pub reason: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct AuditEntry {
    pub sequence: i64,
    pub action: String,
    pub user_name: Option<String>,
    pub device_id: Option<String>,
    pub office_id: String,
    pub ip_address: Option<String>,
    pub reason: Option<String>,
    pub occurred_at: String,
    #[db(json)]
    pub after: Option<Value>,
    pub before_hash: Option<String>,
    pub after_hash: Option<String>,
}

#[derive(Serialize)]
struct Sealed<'a> {
    sequence: i64,
    event_id: &'a str,
    entity_type: &'a str,
    entity_id: &'a str,
    action: &'a str,
    before_hash: Option<&'a str>,
    after_hash: Option<&'a str>,
    reason: Option<&'a str>,
    user_id: Option<u64>,
    device_id: Option<&'a str>,
    office_id: &'a str,
    ip_address: Option<&'a str>,
    occurred_at: &'a str,
    prev_hash: &'a str,
}

/// Appends a change to the log, inside the caller's transaction when there is one.
pub async fn record(actor: &Actor, change: Change<'_>) -> laravel::Result<()> {
    let key = laravel::config().section::<Sync>().key()?;

    db::transaction(async |_| {
        db::query!("SELECT pg_advisory_xact_lock(hashtext('audit_events'))")
            .statement()
            .await?;

        let head = db::query!("SELECT sequence, hash FROM audit_events ORDER BY sequence DESC LIMIT 1")
            .select_one()
            .await?;
        let (prev_sequence, prev_hash) = match head {
            Some(row) => (row.try_get::<i64>("sequence")?, row.try_get::<String>("hash")?),
            None => (0, GENESIS_HASH.to_string()),
        };

        let sequence = prev_sequence + 1;
        let event_id = laravel::str::uuid().to_string();
        let occurred_at = authoritative_time()?.to_string();
        let before_hash = change.before.map(hash_of);
        let after_hash = change.after.map(hash_of);
        let after_json = change.after.map(Value::to_string);

        let sealed = Sealed {
            sequence,
            event_id: &event_id,
            entity_type: change.entity_type,
            entity_id: change.entity_id,
            action: change.action,
            before_hash: before_hash.as_deref(),
            after_hash: after_hash.as_deref(),
            reason: change.reason,
            user_id: actor.user_id,
            device_id: actor.device_id.as_deref(),
            office_id: &actor.office_id,
            ip_address: actor.ip_address.as_deref(),
            occurred_at: &occurred_at,
            prev_hash: &prev_hash,
        };
        let hash = signing::sha256_hex(&serde_json::to_vec(&sealed)?);
        let signature = key.sign(hash.as_bytes());

        let (entity_type, entity_id, action, reason) =
            (change.entity_type, change.entity_id, change.action, change.reason);
        let user_id = actor.user_id.map(|id| id as i64);
        let (device_id, office_id, ip_address) = (&actor.device_id, &actor.office_id, &actor.ip_address);

        db::query!(
            "INSERT INTO audit_events (sequence, event_id, entity_type, entity_id, action, before_hash, after_hash,
                 after, reason, user_id, device_id, office_id, ip_address, occurred_at, prev_hash, hash, signature)
             VALUES ({sequence}, CAST({event_id} AS uuid), {entity_type}, {entity_id}, {action}, {before_hash},
                 {after_hash}, CAST({after_json} AS jsonb), {reason}, {user_id}, {device_id}, {office_id},
                 {ip_address}, CAST({occurred_at} AS timestamptz), {prev_hash}, {hash}, {signature})"
        )
        .insert()
        .await?;

        Ok(())
    })
    .await
}

/// A record's full history, oldest first, with who, when, from which device and why (US-AUD-01).
pub async fn history(entity_type: &str, entity_id: &str) -> laravel::Result<Vec<AuditEntry>> {
    db::query!(
        "SELECT a.sequence, a.action, u.name AS user_name, a.device_id, a.office_id, a.ip_address, a.reason,
                to_char(a.occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS occurred_at,
                a.after, a.before_hash, a.after_hash
         FROM audit_events a LEFT JOIN users u ON u.id = a.user_id
         WHERE a.entity_type = {entity_type} AND a.entity_id = {entity_id}
         ORDER BY a.sequence"
    )
    .select_as()
    .await
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChainCheck {
    pub checked: u64,
    pub broken_at: Option<i64>,
}

/// Re-derives every hash and checks every signature and link against this tier's key (US-AUD-03).
pub async fn verify_chain() -> laravel::Result<ChainCheck> {
    let public_key = laravel::config().section::<Sync>().key()?.public_key_base64();
    let rows = db::query!(
        "SELECT sequence, event_id::text AS event_id, entity_type, entity_id, action, before_hash, after_hash,
                reason, user_id, device_id, office_id, ip_address,
                to_char(occurred_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS occurred_at,
                prev_hash, hash, signature
         FROM audit_events ORDER BY sequence"
    )
    .select()
    .await?;

    let mut expected_prev = GENESIS_HASH.to_string();
    let mut checked = 0;

    for row in &rows {
        let sequence: i64 = row.try_get("sequence")?;
        let stored: String = row.try_get("hash")?;
        let prev_hash: String = row.try_get("prev_hash")?;
        let signature: String = row.try_get("signature")?;

        let recomputed = recompute(row, sequence, &prev_hash)?;
        let linked = prev_hash == expected_prev;
        let signed = signing::verify(&public_key, stored.as_bytes(), &signature).is_ok();

        if !linked || !signed || recomputed.as_deref() != Some(stored.as_str()) {
            return Ok(ChainCheck {
                checked,
                broken_at: Some(sequence),
            });
        }

        expected_prev = stored;
        checked += 1;
    }

    Ok(ChainCheck {
        checked,
        broken_at: None,
    })
}

/// The hash a row was sealed with; `None` when the stored time cannot be read back exactly.
fn recompute(row: &db::AnyRow, sequence: i64, prev_hash: &str) -> laravel::Result<Option<String>> {
    let occurred_at: String = row.try_get("occurred_at")?;
    let Ok(timestamp) = occurred_at.parse::<laravel::time::Timestamp>() else {
        return Ok(None);
    };
    let user_id: Option<i64> = row.try_get("user_id")?;
    let strings = |column: &str| -> laravel::Result<Option<String>> { row.try_get(column) };

    let (event_id, entity_type, entity_id, action, office_id): (String, String, String, String, String) = (
        row.try_get("event_id")?,
        row.try_get("entity_type")?,
        row.try_get("entity_id")?,
        row.try_get("action")?,
        row.try_get("office_id")?,
    );
    let (before_hash, after_hash, reason) = (strings("before_hash")?, strings("after_hash")?, strings("reason")?);
    let (device_id, ip_address) = (strings("device_id")?, strings("ip_address")?);
    let occurred_at = timestamp.to_string();

    let sealed = Sealed {
        sequence,
        event_id: &event_id,
        entity_type: &entity_type,
        entity_id: &entity_id,
        action: &action,
        before_hash: before_hash.as_deref(),
        after_hash: after_hash.as_deref(),
        reason: reason.as_deref(),
        user_id: user_id.map(|id| id as u64),
        device_id: device_id.as_deref(),
        office_id: &office_id,
        ip_address: ip_address.as_deref(),
        occurred_at: &occurred_at,
        prev_hash,
    };

    Ok(Some(signing::sha256_hex(&serde_json::to_vec(&sealed)?)))
}

/// This tier's clock at the database's microsecond precision, so the sealed time reads back exactly (BR-GEN-07).
fn authoritative_time() -> laravel::Result<laravel::time::Timestamp> {
    let micros = laravel::now().timestamp().as_microsecond();

    laravel::time::Timestamp::from_microsecond(micros).map_err(|error| laravel::Error::msg(error.to_string()))
}

fn hash_of(value: &Value) -> String {
    signing::sha256_hex(value.to_string().as_bytes())
}
