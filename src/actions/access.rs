//! Roles held within a jurisdiction (BR-GEN-05), and their assignment by administrators (US-ADM-01).

use ladm_domain::jurisdiction_covers;
use laravel::db;
use serde::Serialize;

use crate::actions::audit::{self, Change};
use crate::models::User;
use crate::support::actor::Actor;

#[derive(Debug, Clone, PartialEq, Serialize, db::FromRow)]
pub struct Assignment {
    pub id: i64,
    pub role_code: String,
    pub role_name: String,
    pub jurisdiction_path: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Assigned {
    Assigned(i64),
    Refused(&'static str),
}

pub async fn assignments(user_id: u64) -> laravel::Result<Vec<Assignment>> {
    let user_id = user_id as i64;

    db::query!(
        "SELECT a.id, a.role_code, r.name AS role_name, a.jurisdiction_path
         FROM role_assignments a JOIN roles r ON r.code = a.role_code
         WHERE a.user_id = {user_id} AND a.revoked_at IS NULL
         ORDER BY a.role_code, a.jurisdiction_path"
    )
    .select_as()
    .await
}

/// Whether the user holds one of the roles with a jurisdiction covering the unit; `None` for a
/// national matter, which any assignment of the role covers.
pub async fn holds(user_id: u64, roles: &[&str], unit_path: Option<&str>) -> laravel::Result<bool> {
    let held = assignments(user_id).await?;

    Ok(held.iter().any(|assignment| {
        roles.contains(&assignment.role_code.as_str())
            && unit_path.is_none_or(|unit| jurisdiction_covers(assignment.jurisdiction_path.as_deref(), unit))
    }))
}

/// Officers who capture or review evidence (B1.11).
pub const EVIDENCE_ROLES: [&str; 11] = ["TA", "PLC", "CLA", "SUR", "INS", "REG", "SMA", "IA", "CC", "LC", "CRT"];

/// Officers who take rights-changing decisions and so request parcel locks (B2.12).
pub const LOCK_ROLES: [&str; 3] = ["CLA", "REG", "SMA"];

/// Officers who survey boundaries and so may upgrade a parcel's geometry (B3.3, US-SUR-02).
pub const SURVEY_ROLES: [&str; 1] = ["SUR"];

/// Registrars enter rights and encumbrances on folios (US-REG-01).
pub const REGISTRY_ROLES: [&str; 1] = ["REG"];

pub async fn surveys(user: &User) -> laravel::Result<bool> {
    holds(user.id, &SURVEY_ROLES, None).await
}

pub async fn registers(user: &User) -> laravel::Result<bool> {
    holds(user.id, &REGISTRY_ROLES, None).await
}

pub async fn handles_evidence(user: &User) -> laravel::Result<bool> {
    holds(user.id, &EVIDENCE_ROLES, None).await
}

pub async fn reads_evidence(user: &User) -> laravel::Result<bool> {
    Ok(handles_evidence(user).await? || is_auditor(user).await?)
}

pub async fn requests_locks(user: &User) -> laravel::Result<bool> {
    holds(user.id, &LOCK_ROLES, None).await
}

pub async fn is_admin(user: &User) -> laravel::Result<bool> {
    holds(user.id, &["ADM"], None).await
}

/// Officers, auditors and administrators may open the map viewer (B3.9).
pub async fn views_map(user: &User) -> laravel::Result<bool> {
    Ok(reads_evidence(user).await? || is_admin(user).await?)
}

pub async fn is_auditor(user: &User) -> laravel::Result<bool> {
    holds(user.id, &["AUD"], None).await
}

/// Gives a user a role within a jurisdiction whose level matches the role's scope.
pub async fn assign(
    admin: &User,
    actor: &Actor,
    user_id: u64,
    role_code: &str,
    jurisdiction_path: Option<&str>,
) -> laravel::Result<Assigned> {
    if !is_admin(admin).await? {
        return Ok(Assigned::Refused("only an administrator may assign roles"));
    }

    let Some(role) = db::query!("SELECT scope, is_business FROM roles WHERE code = {role_code}")
        .select_one()
        .await?
    else {
        return Ok(Assigned::Refused("there is no such role"));
    };
    let (scope, is_business): (String, bool) = (role.try_get("scope")?, role.try_get("is_business")?);

    if admin.id == user_id && is_business {
        return Ok(Assigned::Refused(
            "administrators cannot give themselves a business role",
        ));
    }

    if let Some(refusal) = check_jurisdiction(&scope, jurisdiction_path).await? {
        return Ok(Assigned::Refused(refusal));
    }

    db::transaction(async |_| {
        let (target, granted_by, now) = (user_id as i64, admin.id as i64, laravel::now().timestamp());

        let inserted = db::transaction(async |tx| {
            db::query!(
                tx,
                "INSERT INTO role_assignments (user_id, role_code, jurisdiction_path, granted_by, granted_at)
                 VALUES ({target}, {role_code}, {jurisdiction_path}, {granted_by}, {now}) RETURNING id"
            )
            .insert_returning_id()
            .await
        })
        .await;

        let id: i64 = match inserted {
            Ok(id) => id.expect("inserted assignment ID"),
            Err(error) if db::is_unique_violation(&error) => {
                return Ok(Assigned::Refused("the user already holds this role there"));
            }
            Err(error) => return Err(error),
        };

        let after = serde_json::json!({ "role": role_code, "jurisdiction": jurisdiction_path });
        audit::record(
            actor,
            Change {
                entity_type: "user",
                entity_id: &user_id.to_string(),
                action: "role_assigned",
                before: None,
                after: Some(&after),
                reason: None,
            },
        )
        .await?;

        Ok(Assigned::Assigned(id))
    })
    .await
}

pub async fn revoke(admin: &User, actor: &Actor, assignment_id: i64) -> laravel::Result<bool> {
    if !is_admin(admin).await? {
        return Ok(false);
    }

    db::transaction(async |_| {
        let (revoked_by, now) = (admin.id as i64, laravel::now().timestamp());
        let Some(row) = db::query!(
            "UPDATE role_assignments SET revoked_by = {revoked_by}, revoked_at = {now}
             WHERE id = {assignment_id} AND revoked_at IS NULL
             RETURNING user_id, role_code, jurisdiction_path"
        )
        .update_returning()
        .await?
        else {
            return Ok(false);
        };

        let user_id: i64 = row.try_get("user_id")?;
        let before = serde_json::json!({
            "role": row.try_get::<String>("role_code")?,
            "jurisdiction": row.try_get::<Option<String>>("jurisdiction_path")?,
        });
        audit::record(
            actor,
            Change {
                entity_type: "user",
                entity_id: &user_id.to_string(),
                action: "role_revoked",
                before: Some(&before),
                after: None,
                reason: None,
            },
        )
        .await?;

        Ok(true)
    })
    .await
}

async fn check_jurisdiction(scope: &str, jurisdiction_path: Option<&str>) -> laravel::Result<Option<&'static str>> {
    let needs_unit = matches!(scope, "boma" | "payam" | "county" | "state");

    let Some(path) = jurisdiction_path else {
        return Ok(needs_unit.then_some("this role needs a jurisdiction"));
    };

    let level = db::query!("SELECT level FROM admin_units WHERE path = {path}")
        .scalar::<String>()
        .await?;

    Ok(match level {
        None => Some("there is no such administrative unit"),
        Some(level) if needs_unit && level != scope => Some("the jurisdiction's level does not match the role"),
        Some(_) => None,
    })
}
