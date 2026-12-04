use ladm_domain::{LandEvent, LockGrant, LockRelease};
use laravel::db;
use laravel::http::Method;

use crate::actions::audit::{self, Change};
use crate::actions::{downstream, rule_sets};
use crate::config::sync::sync;
use crate::support::actor::Actor;
use crate::support::signed_request;

#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize, db::FromRow)]
pub struct ParcelLock {
    pub id: String,
    pub parcel_id: String,
    pub office_id: String,
    pub case_ref: String,
    pub expires_at: String,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Acquired {
    Granted(ParcelLock),
    HeldBy(ParcelLock),
    UnknownParcel,
    /// The state hub could not be asked, so no lock is held.
    Unavailable(String),
}

/// Reserves a parcel for one office's rights-changing decision, so two disconnected offices
/// can never approve the same land. Only the state hub issues locks; a county relay asks it.
pub async fn acquire(actor: &Actor, parcel_id: &str, office_id: &str, case_ref: &str) -> laravel::Result<Acquired> {
    let Some(_) = find_parcel(parcel_id).await? else {
        return Ok(Acquired::UnknownParcel);
    };

    if !sync().issues_locks() {
        return request_from_upstream(actor, parcel_id, case_ref).await;
    }

    let acquired = issue(actor, parcel_id, office_id, case_ref).await?;
    if let Acquired::Granted(lock) = &acquired {
        downstream::publish(LandEvent::LockGranted(LockGrant {
            lock_id: lock.id.clone(),
            parcel_id: lock.parcel_id.clone(),
            office_id: lock.office_id.clone(),
            case_ref: lock.case_ref.clone(),
            expires_at: lock.expires_at.clone(),
        }))
        .await?;
    }

    Ok(acquired)
}

async fn issue(actor: &Actor, parcel_id: &str, office_id: &str, case_ref: &str) -> laravel::Result<Acquired> {
    let now = laravel::now().timestamp();
    let minutes = rule_sets::current().await?.parcel_lock_minutes();

    db::query!(
        "UPDATE parcel_locks SET released_at = expires_at
         WHERE parcel_id = CAST({parcel_id} AS uuid) AND released_at IS NULL AND expires_at <= {now}"
    )
    .update()
    .await?;

    let id = laravel::str::uuid().to_string();
    let inserted = db::transaction(async |tx| {
        db::query!(
            tx,
            "INSERT INTO parcel_locks (id, parcel_id, office_id, case_ref, acquired_at, expires_at)
             VALUES (CAST({id} AS uuid), CAST({parcel_id} AS uuid), {office_id}, {case_ref},
                     {now}, {now} + make_interval(mins => {minutes}))"
        )
        .insert()
        .await
    })
    .await;

    match inserted {
        Ok(_) => {
            let lock = find(&id).await?.expect("lock was just inserted");
            audit_lock(actor, &lock, "locked").await?;

            Ok(Acquired::Granted(lock))
        }
        Err(error) if db::is_unique_violation(&error) => Ok(Acquired::HeldBy(
            active_for(parcel_id).await?.expect("a lock holds the parcel"),
        )),
        Err(error) => Err(error),
    }
}

/// Whether the office holds an unexpired lock on the parcel right now.
pub async fn is_held_by(parcel_id: &str, office_id: &str) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();

    let held = db::query!(
        "SELECT EXISTS (
            SELECT 1 FROM parcel_locks
            WHERE parcel_id = CAST({parcel_id} AS uuid) AND office_id = {office_id}
              AND released_at IS NULL AND expires_at > {now}
         )"
    )
    .scalar::<bool>()
    .await?;

    Ok(held.unwrap_or(false))
}

/// Gives a lock back before it expires; a county relay tells the state hub first.
pub async fn release(actor: &Actor, lock_id: &str) -> laravel::Result<bool> {
    if !sync().issues_locks() {
        let Some(upstream) = sync().upstream() else {
            return Ok(false);
        };
        let response =
            signed_request::send(&upstream, Method::DELETE, &format!("/api/parcel-locks/{lock_id}"), None).await?;
        if !response.successful() && response.status() != 404 {
            return Err(laravel::Error::msg(format!(
                "the state hub refused to release the lock with status {}",
                response.status()
            )));
        }
    }

    let released = release_here(actor, lock_id).await?;
    if released && sync().issues_locks() {
        announce_release(lock_id).await?;
    }

    Ok(released)
}

async fn release_here(actor: &Actor, lock_id: &str) -> laravel::Result<bool> {
    let now = laravel::now().timestamp();

    let released = db::query!(
        "UPDATE parcel_locks SET released_at = {now}
         WHERE id = CAST({lock_id} AS uuid) AND released_at IS NULL"
    )
    .update()
    .await?;

    if let Some(lock) = find(lock_id).await?.filter(|_| released > 0) {
        audit_lock(actor, &lock, "released").await?;
    }

    Ok(released > 0)
}

async fn audit_lock(actor: &Actor, lock: &ParcelLock, action: &str) -> laravel::Result<()> {
    let after = serde_json::to_value(lock)?;

    audit::record(
        actor,
        Change {
            entity_type: "parcel",
            entity_id: &lock.parcel_id,
            action,
            before: None,
            after: Some(&after),
            reason: Some(&lock.case_ref),
        },
    )
    .await
}

/// Consumes the office's lock once its rights-changing event is applied.
pub async fn release_for(parcel_id: &str, office_id: &str) -> laravel::Result<()> {
    let now = laravel::now().timestamp();

    let released = db::query!(
        "UPDATE parcel_locks SET released_at = {now}
         WHERE parcel_id = CAST({parcel_id} AS uuid) AND office_id = {office_id} AND released_at IS NULL
         RETURNING id::text"
    )
    .select_as::<String>()
    .await?;

    if sync().issues_locks() {
        for lock_id in released {
            announce_release(&lock_id).await?;
        }
    }

    Ok(())
}

async fn announce_release(lock_id: &str) -> laravel::Result<()> {
    let Some(lock) = find(lock_id).await? else {
        return Ok(());
    };

    downstream::publish(LandEvent::LockReleased(LockRelease {
        lock_id: lock.id,
        parcel_id: lock.parcel_id,
    }))
    .await?;

    Ok(())
}

/// Asks the state hub for a lock, and keeps a copy here so this relay can apply the decision.
async fn request_from_upstream(actor: &Actor, parcel_id: &str, case_ref: &str) -> laravel::Result<Acquired> {
    let Some(upstream) = sync().upstream() else {
        return Ok(Acquired::Unavailable("this relay has no state hub configured".into()));
    };

    let body = serde_json::to_vec(&serde_json::json!({ "parcel_id": parcel_id, "case_ref": case_ref }))?;
    let response = match signed_request::send(&upstream, Method::POST, "/api/parcel-locks", Some(body)).await {
        Ok(response) => response,
        Err(_) => {
            return Ok(Acquired::Unavailable(
                "the state hub can't be reached; try again when the link is up".into(),
            ));
        }
    };

    match response.status().as_u16() {
        201 => {
            let lock: ParcelLock = response.json()?;
            keep_copy(actor, &lock).await?;
            Ok(Acquired::Granted(lock))
        }
        409 => {
            let held: serde_json::Value = response.json()?;
            Ok(Acquired::HeldBy(serde_json::from_value(held["lock"].clone())?))
        }
        404 => Ok(Acquired::UnknownParcel),
        status => Ok(Acquired::Unavailable(format!(
            "the state hub answered with status {status}"
        ))),
    }
}

async fn keep_copy(actor: &Actor, lock: &ParcelLock) -> laravel::Result<()> {
    let (id, parcel_id, office_id, case_ref, expires_at, now) = (
        &lock.id,
        &lock.parcel_id,
        &lock.office_id,
        &lock.case_ref,
        &lock.expires_at,
        laravel::now().timestamp(),
    );

    db::query!(
        "UPDATE parcel_locks SET released_at = {now}
         WHERE parcel_id = CAST({parcel_id} AS uuid) AND released_at IS NULL AND id <> CAST({id} AS uuid)"
    )
    .update()
    .await?;
    db::query!(
        "INSERT INTO parcel_locks (id, parcel_id, office_id, case_ref, acquired_at, expires_at)
         VALUES (CAST({id} AS uuid), CAST({parcel_id} AS uuid), {office_id}, {case_ref}, {now},
                 CAST({expires_at} AS timestamptz))
         ON CONFLICT (id) DO NOTHING"
    )
    .insert()
    .await?;

    audit_lock(actor, lock, "locked").await
}

/// The locks an office holds now, soonest to expire first, with minutes left for expiry warnings.
pub async fn held_by(office_id: &str) -> laravel::Result<Vec<HeldLock>> {
    let now = laravel::now().timestamp();

    db::query!(
        "SELECT l.id::text AS id, l.parcel_id::text AS parcel_id, p.county, p.payam, l.case_ref,
                to_char(l.expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at,
                floor(extract(epoch FROM (l.expires_at - {now})) / 60)::bigint AS minutes_left
         FROM parcel_locks l JOIN parcels p ON p.id = l.parcel_id
         WHERE l.office_id = {office_id} AND l.released_at IS NULL AND l.expires_at > {now}
         ORDER BY l.expires_at"
    )
    .select_as()
    .await
}

#[derive(Debug, Clone, PartialEq, serde::Serialize, db::FromRow)]
pub struct HeldLock {
    pub id: String,
    pub parcel_id: String,
    pub county: String,
    pub payam: String,
    pub case_ref: String,
    pub expires_at: String,
    pub minutes_left: i64,
}

pub async fn find_held(lock_id: &str, office_id: &str) -> laravel::Result<Option<ParcelLock>> {
    if laravel::str::Uuid::parse_str(lock_id).is_err() {
        return Ok(None);
    }

    Ok(find(lock_id).await?.filter(|lock| lock.office_id == office_id))
}

async fn find(lock_id: &str) -> laravel::Result<Option<ParcelLock>> {
    db::query!(
        "SELECT id::text AS id, parcel_id::text AS parcel_id, office_id, case_ref,
                to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at
         FROM parcel_locks WHERE id = CAST({lock_id} AS uuid)"
    )
    .select_one_as()
    .await
}

async fn active_for(parcel_id: &str) -> laravel::Result<Option<ParcelLock>> {
    db::query!(
        "SELECT id::text AS id, parcel_id::text AS parcel_id, office_id, case_ref,
                to_char(expires_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS expires_at
         FROM parcel_locks WHERE parcel_id = CAST({parcel_id} AS uuid) AND released_at IS NULL"
    )
    .select_one_as()
    .await
}

async fn find_parcel(parcel_id: &str) -> laravel::Result<Option<String>> {
    let parsed = laravel::str::Uuid::parse_str(parcel_id);
    let Ok(_) = parsed else {
        return Ok(None);
    };

    db::query!("SELECT id::text FROM parcels WHERE id = CAST({parcel_id} AS uuid)")
        .scalar::<String>()
        .await
}
