//! One-time sign-in codes sent by SMS, the second step after the password (B1.5).

use laravel::db;
use laravel::sms;

use crate::models::User;

const MAX_ATTEMPTS: i32 = 5;
const VALID_MINUTES: i32 = 10;

#[derive(Debug, Clone, PartialEq)]
pub enum Checked {
    Valid,
    Wrong,
    Expired,
}

/// Sends a fresh code to the user's phone, replacing any code still outstanding.
pub async fn send(user: &User, phone: &str) -> laravel::Result<()> {
    let code = format!("{:06}", laravel::str::uuid().as_u128() % 1_000_000);
    let salt = laravel::str::random(16);
    let code_hash = format!("{salt}:{}", digest(&salt, &code));
    let (user_id, now) = (user.id as i64, laravel::now().timestamp());

    db::query!("UPDATE login_codes SET used_at = {now} WHERE user_id = {user_id} AND used_at IS NULL")
        .update()
        .await?;
    db::query!(
        "INSERT INTO login_codes (user_id, code_hash, expires_at)
         VALUES ({user_id}, {code_hash}, {now} + make_interval(mins => {VALID_MINUTES}))"
    )
    .insert()
    .await?;

    sms::to(phone)
        .queue(format!(
            "Your SLIMS sign-in code is {code}. It expires in {VALID_MINUTES} minutes."
        ))
        .await?;

    Ok(())
}

/// Checks a code; five wrong tries or ten minutes and the code is spent.
pub async fn check(user_id: u64, code: &str) -> laravel::Result<Checked> {
    let (user_id, now) = (user_id as i64, laravel::now().timestamp());

    let Some(row) = db::query!(
        "SELECT id, code_hash, attempts, expires_at > {now} AS is_live FROM login_codes
         WHERE user_id = {user_id} AND used_at IS NULL ORDER BY id DESC LIMIT 1"
    )
    .select_one()
    .await?
    else {
        return Ok(Checked::Expired);
    };

    let (id, code_hash, attempts, is_live): (i64, String, i32, bool) = (
        row.try_get("id")?,
        row.try_get("code_hash")?,
        row.try_get("attempts")?,
        row.try_get("is_live")?,
    );
    if !is_live || attempts >= MAX_ATTEMPTS {
        return Ok(Checked::Expired);
    }

    let (salt, expected) = code_hash.split_once(':').unwrap_or_default();
    if digest(salt, code.trim()) != expected {
        db::query!("UPDATE login_codes SET attempts = attempts + 1 WHERE id = {id}")
            .update()
            .await?;

        return Ok(Checked::Wrong);
    }

    db::query!("UPDATE login_codes SET used_at = {now} WHERE id = {id}")
        .update()
        .await?;

    Ok(Checked::Valid)
}

fn digest(salt: &str, code: &str) -> String {
    signing::sha256_hex(format!("{salt}{code}").as_bytes())
}
