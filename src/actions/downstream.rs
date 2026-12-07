//! Downstream sync (B2.9): each tier seals the locks, rule sets, decisions and trust changes it
//! issues into a feed of its own, and each lower tier pulls that feed, applies it and passes it on
//! to its own relays and devices.

use ladm_domain::LandEvent;
use laravel::db;
use laravel::http::client;
use serde::Serialize;
use sync_core::{Bundle, ChainHead, Envelope, Keyring, Outbox};

use crate::actions::audit::{self, Change};
use crate::actions::{devices, zoning};
use crate::config::sync::{Upstream, sync};
use crate::support::actor::Actor;
use crate::support::signed_request;

/// The most envelopes one pull returns.
pub const PAGE: i64 = 500;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Applied {
    pub applied: usize,
    pub duplicates: usize,
    pub head_sequence: u64,
    pub stopped: Option<sync_core::ChainError>,
}

/// Seals an event this tier issues onto its downstream feed.
pub async fn publish(event: LandEvent) -> laravel::Result<Envelope> {
    let sync = sync();
    let key = sync.key()?;

    db::transaction(async |_| {
        db::query!("SELECT pg_advisory_xact_lock(hashtext('sync_downstream'))")
            .statement()
            .await?;

        let head = feed_head().await?;
        let mut outbox = Outbox::new(sync.downstream_chain(), &sync.office_id, key, head);
        let envelope = outbox.seal(event, laravel::now().timestamp().to_string());

        let (sequence, event_id, hash) = (envelope.sequence as i64, &envelope.event_id, &envelope.hash);
        let json = serde_json::to_string(&envelope)?;
        db::query!(
            "INSERT INTO sync_downstream (sequence, event_id, hash, envelope)
             VALUES ({sequence}, CAST({event_id} AS uuid), {hash}, CAST({json} AS jsonb))"
        )
        .insert()
        .await?;

        Ok(envelope)
    })
    .await
}

/// The feed after `after`, at most one page, for a lower tier or a device to apply.
pub async fn feed(after: u64) -> laravel::Result<Bundle> {
    let after = after as i64;
    let rows = db::query!(
        "SELECT envelope::text FROM sync_downstream WHERE sequence > {after} ORDER BY sequence LIMIT {PAGE}"
    )
    .select_as::<String>()
    .await?;

    Ok(Bundle {
        device_id: sync().downstream_chain(),
        envelopes: rows
            .iter()
            .map(|json| serde_json::from_str(json))
            .collect::<Result<Vec<Envelope>, _>>()?,
    })
}

/// Pulls the tier above's feed until it is caught up; `None` when there is no tier above.
pub async fn pull() -> laravel::Result<Option<Applied>> {
    let Some(upstream) = sync().upstream() else {
        return Ok(None);
    };

    let mut total = Applied {
        applied: 0,
        duplicates: 0,
        head_sequence: head_of(&upstream).await?.sequence,
        stopped: None,
    };

    loop {
        let path = format!("/api/sync/downstream?after={}", total.head_sequence);
        let response = client::get(format!("{}{path}", upstream.url))
            .headers(signed_request::headers("GET", &path, b"")?)
            .accept_json()
            .await?;
        if !response.successful() {
            return Err(laravel::Error::msg(format!(
                "the tier above refused the feed request with status {}",
                response.status()
            )));
        }

        let bundle: Bundle = response.json()?;
        let page = bundle.envelopes.len();
        let applied = apply(&bundle, &upstream).await?;

        total.applied += applied.applied;
        total.duplicates += applied.duplicates;
        total.head_sequence = applied.head_sequence;
        total.stopped = applied.stopped;

        if total.stopped.is_some() || (page as i64) < PAGE {
            return Ok(Some(total));
        }
    }
}

/// Applies a page of the tier above's feed, verified against its key, and passes each event on.
pub async fn apply(bundle: &Bundle, upstream: &Upstream) -> laravel::Result<Applied> {
    let chain = format!("{}#downstream", upstream.device_id);
    if bundle.device_id != chain {
        return Ok(Applied {
            applied: 0,
            duplicates: 0,
            head_sequence: head_of(upstream).await?.sequence,
            stopped: Some(sync_core::ChainError::WrongDevice {
                sequence: 0,
                found: bundle.device_id.clone(),
            }),
        });
    }

    db::transaction(async |_| {
        db::query!("SELECT pg_advisory_xact_lock(hashtext({chain}))")
            .statement()
            .await?;

        let head = head_of(upstream).await?;
        let verified = sync_core::verify(bundle, &Keyring::single(&upstream.public_key), &head);

        for envelope in &verified.fresh {
            apply_event(&envelope.event, &envelope.office_id).await?;
            publish(envelope.event.clone()).await?;
        }

        let (sequence, hash, now) = (
            verified.head.sequence as i64,
            &verified.head.hash,
            laravel::now().timestamp(),
        );
        db::query!(
            "INSERT INTO sync_heads (chain, sequence, hash, updated_at) VALUES ({chain}, {sequence}, {hash}, {now})
             ON CONFLICT (chain) DO UPDATE SET sequence = EXCLUDED.sequence, hash = EXCLUDED.hash,
                                               updated_at = EXCLUDED.updated_at"
        )
        .insert()
        .await?;

        Ok(Applied {
            applied: verified.fresh.len(),
            duplicates: verified.duplicates,
            head_sequence: verified.head.sequence,
            stopped: verified.stopped,
        })
    })
    .await
}

/// Brings this tier's copy in line with one event issued above it.
async fn apply_event(event: &LandEvent, office_id: &str) -> laravel::Result<()> {
    let actor = Actor {
        office_id: office_id.to_string(),
        ..Actor::system()
    };

    match event {
        LandEvent::LockGranted(lock) => {
            let parcel_id = &lock.parcel_id;
            let known = db::query!("SELECT EXISTS (SELECT 1 FROM parcels WHERE id::text = {parcel_id})")
                .scalar::<bool>()
                .await?
                .unwrap_or(false);
            if !known {
                return Ok(());
            }

            let (lock_id, holder, case_ref, expires_at) =
                (&lock.lock_id, &lock.office_id, &lock.case_ref, &lock.expires_at);
            let now = laravel::now().timestamp();
            db::query!(
                "UPDATE parcel_locks SET released_at = {now}
                 WHERE parcel_id = CAST({parcel_id} AS uuid) AND released_at IS NULL AND id <> CAST({lock_id} AS uuid)"
            )
            .update()
            .await?;
            db::query!(
                "INSERT INTO parcel_locks (id, parcel_id, office_id, case_ref, acquired_at, expires_at)
                 VALUES (CAST({lock_id} AS uuid), CAST({parcel_id} AS uuid), {holder}, {case_ref}, {now},
                         CAST({expires_at} AS timestamptz))
                 ON CONFLICT (id) DO NOTHING"
            )
            .insert()
            .await?;
        }
        LandEvent::LockReleased(release) => {
            let (lock_id, now) = (&release.lock_id, laravel::now().timestamp());
            db::query!(
                "UPDATE parcel_locks SET released_at = {now}
                 WHERE id::text = {lock_id} AND released_at IS NULL"
            )
            .update()
            .await?;
        }
        LandEvent::RuleSetPublished(rule_set) => {
            let (version, effective_from, gazette_ref) = (
                rule_set.version as i32,
                &rule_set.effective_from,
                rule_set.gazette_ref.clone().unwrap_or_default(),
            );
            let now = laravel::now().timestamp();
            let id = db::query!(
                "INSERT INTO rule_sets (version, status, effective_from, gazette_ref, created_at, received_from_upstream)
                 VALUES ({version}, 'published', CAST({effective_from} AS timestamptz), {gazette_ref}, {now}, true)
                 ON CONFLICT (version) DO NOTHING RETURNING id"
            )
            .insert_returning_id()
            .await?;

            if let Some(id) = id {
                for (key, value) in &rule_set.values {
                    db::query!("INSERT INTO rule_parameters (rule_set_id, key, value) VALUES ({id}, {key}, {value})")
                        .insert()
                        .await?;
                }
            }
        }
        LandEvent::ZoningPlanAdopted(plan) => zoning::apply_adoption(plan).await?,
        LandEvent::DecisionRecorded(decision) => {
            let (id, kind, subject_type, subject_id, outcome, decided_at) = (
                &decision.decision_id,
                &decision.kind,
                &decision.subject_type,
                &decision.subject_id,
                &decision.outcome,
                &decision.decided_at,
            );
            db::query!(
                "INSERT INTO upstream_decisions (decision_id, kind, subject_type, subject_id, outcome, decided_at)
                 VALUES (CAST({id} AS uuid), {kind}, {subject_type}, {subject_id}, {outcome},
                         CAST({decided_at} AS timestamptz))
                 ON CONFLICT (decision_id) DO NOTHING"
            )
            .insert()
            .await?;
        }
        LandEvent::DeviceEnrolled(enrolment) => {
            devices::apply_enrolment(&actor, enrolment).await?;
        }
        LandEvent::DeviceRevoked(revocation) => {
            devices::apply_revocation(&actor, revocation).await?;
        }
        LandEvent::UpstreamRefused(refusal) => flag_refused(&actor, refusal).await?,
        _ => {}
    }

    Ok(())
}

/// Marks this tier's copy of an event the tier above refused, and withdraws a right it registered.
async fn flag_refused(actor: &Actor, refusal: &ladm_domain::UpstreamRefusal) -> laravel::Result<()> {
    let (event_id, reason) = (&refusal.event_id, &refusal.reason);

    let inbox = db::query!(
        "UPDATE sync_inbox SET upstream_outcome = 'refused', upstream_reason = {reason}
         WHERE event_id::text = {event_id} AND upstream_outcome IS NULL RETURNING envelope::text"
    )
    .select_as::<String>()
    .await?;
    let outbox = db::query!(
        "UPDATE sync_outbox SET upstream_outcome = 'refused', upstream_reason = {reason}
         WHERE event_id::text = {event_id} AND upstream_outcome IS NULL RETURNING envelope::text"
    )
    .select_as::<String>()
    .await?;

    for json in inbox.iter().chain(outbox.iter()) {
        let envelope: Envelope = serde_json::from_str(json)?;
        let LandEvent::RightGranted(grant) = &envelope.event else {
            continue;
        };

        let rrr_id = &grant.rrr_id;
        let withdrawn =
            db::query!("UPDATE rights SET status = 'refused_upstream' WHERE id::text = {rrr_id} AND status = 'live'")
                .update()
                .await?;

        if withdrawn > 0 {
            let after = serde_json::json!({ "rrr_id": rrr_id, "status": "refused_upstream" });
            audit::record(
                actor,
                Change {
                    entity_type: "parcel",
                    entity_id: &grant.parcel_id,
                    action: "right_refused_upstream",
                    before: None,
                    after: Some(&after),
                    reason: Some(reason),
                },
            )
            .await?;
        }
    }

    Ok(())
}

/// Where this tier is in the tier above's feed.
pub async fn head_of(upstream: &Upstream) -> laravel::Result<ChainHead> {
    let chain = format!("{}#downstream", upstream.device_id);
    let row = db::query!("SELECT sequence, hash FROM sync_heads WHERE chain = {chain}")
        .select_one()
        .await?;

    let Some(row) = row else {
        return Ok(ChainHead::genesis());
    };
    let sequence: i64 = row.try_get("sequence")?;

    Ok(ChainHead {
        sequence: sequence as u64,
        hash: row.try_get("hash")?,
    })
}

async fn feed_head() -> laravel::Result<ChainHead> {
    let row = db::query!("SELECT sequence, hash FROM sync_downstream ORDER BY sequence DESC LIMIT 1")
        .select_one()
        .await?;

    let Some(row) = row else {
        return Ok(ChainHead::genesis());
    };
    let sequence: i64 = row.try_get("sequence")?;

    Ok(ChainHead {
        sequence: sequence as u64,
        hash: row.try_get("hash")?,
    })
}
