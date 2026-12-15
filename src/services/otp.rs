use chrono::{Duration, Utc};
use sea_orm::{
    ActiveModelTrait, ColumnTrait, DatabaseConnection, EntityTrait, QueryFilter, QueryOrder, Set,
};
use uuid::Uuid;

use crate::{
    error::AppError,
    models::otp,
    utils::{
        hash::{hmac_sha256_hex, verify_hmac_sha256_hex},
        token::generate_otp_code,
    },
};

pub const PURPOSE_EMAIL_VERIFICATION: &str = "email_verification";
pub const PURPOSE_ADMIN_LOGIN: &str = "admin_login";

pub struct OtpService;

impl OtpService {
    pub async fn create_email_verification_otp(
        db: &DatabaseConnection,
        user_id: Uuid,
        ttl_minutes: i64,
        max_attempts: i32,
        secret: &str,
    ) -> Result<String, AppError> {
        create_otp(
            db,
            user_id,
            PURPOSE_EMAIL_VERIFICATION,
            ttl_minutes,
            max_attempts,
            secret,
        )
        .await
    }

    pub async fn verify_email_otp(
        db: &DatabaseConnection,
        user_id: Uuid,
        code: &str,
        max_attempts: i32,
        secret: &str,
    ) -> Result<(), AppError> {
        verify_otp(
            db,
            user_id,
            PURPOSE_EMAIL_VERIFICATION,
            code,
            max_attempts,
            secret,
        )
        .await
    }

    pub async fn can_resend(
        db: &DatabaseConnection,
        user_id: Uuid,
        cooldown_seconds: i64,
    ) -> Result<bool, AppError> {
        can_resend_for_purpose(db, user_id, PURPOSE_EMAIL_VERIFICATION, cooldown_seconds).await
    }

    pub async fn create_admin_login_otp(
        db: &DatabaseConnection,
        user_id: Uuid,
        ttl_minutes: i64,
        max_attempts: i32,
        secret: &str,
    ) -> Result<String, AppError> {
        create_otp(
            db,
            user_id,
            PURPOSE_ADMIN_LOGIN,
            ttl_minutes,
            max_attempts,
            secret,
        )
        .await
    }

    pub async fn verify_admin_login_otp(
        db: &DatabaseConnection,
        user_id: Uuid,
        code: &str,
        max_attempts: i32,
        secret: &str,
    ) -> Result<(), AppError> {
        verify_otp(db, user_id, PURPOSE_ADMIN_LOGIN, code, max_attempts, secret).await
    }

    pub async fn can_resend_admin_login_otp(
        db: &DatabaseConnection,
        user_id: Uuid,
        cooldown_seconds: i64,
    ) -> Result<bool, AppError> {
        can_resend_for_purpose(db, user_id, PURPOSE_ADMIN_LOGIN, cooldown_seconds).await
    }
}

async fn create_otp(
    db: &DatabaseConnection,
    user_id: Uuid,
    purpose: &str,
    ttl_minutes: i64,
    max_attempts: i32,
    secret: &str,
) -> Result<String, AppError> {
    let now = Utc::now();

    // Invalidate existing active OTPs for this purpose.
    let active_otps = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq(purpose))
        .filter(otp::Column::ConsumedAt.is_null())
        .all(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

    for otp_model in active_otps {
        let mut active: otp::ActiveModel = otp_model.into();
        active.consumed_at = Set(Some(now));
        active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
    }

    let code = generate_otp_code();
    let model = otp::ActiveModel {
        id: Set(Uuid::new_v4()),
        user_id: Set(user_id),
        code_hash: Set(hmac_sha256_hex(secret, &code)),
        purpose: Set(purpose.to_string()),
        expires_at: Set(now + Duration::minutes(ttl_minutes)),
        consumed_at: Set(None),
        attempts: Set(0),
        max_attempts: Set(max_attempts),
        created_at: Set(now),
    };

    model
        .insert(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

    Ok(code)
}

async fn verify_otp(
    db: &DatabaseConnection,
    user_id: Uuid,
    purpose: &str,
    code: &str,
    max_attempts: i32,
    secret: &str,
) -> Result<(), AppError> {
    let now = Utc::now();
    let otp_model = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq(purpose))
        .filter(otp::Column::ConsumedAt.is_null())
        .order_by_desc(otp::Column::CreatedAt)
        .one(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?
        .ok_or_else(|| AppError::bad_request("No active OTP found. Please request a new code."))?;

    if otp_model.expires_at < now {
        let mut active: otp::ActiveModel = otp_model.into();
        active.consumed_at = Set(Some(now));
        let _ = active.update(db).await;
        return Err(AppError::bad_request(
            "OTP has expired. Please request a new code.",
        ));
    }

    if otp_model.attempts >= max_attempts || otp_model.attempts >= otp_model.max_attempts {
        let mut active: otp::ActiveModel = otp_model.into();
        active.consumed_at = Set(Some(now));
        let _ = active.update(db).await;
        return Err(AppError::bad_request(
            "Too many invalid OTP attempts. Please request a new code.",
        ));
    }

    if !verify_hmac_sha256_hex(secret, code, &otp_model.code_hash) {
        let attempts = otp_model.attempts + 1;
        let mut active: otp::ActiveModel = otp_model.into();
        active.attempts = Set(attempts);
        if attempts >= max_attempts {
            active.consumed_at = Set(Some(now));
        }
        active
            .update(db)
            .await
            .map_err(|e| AppError::internal(format!("db error: {e}")))?;
        return Err(AppError::bad_request("Invalid OTP code."));
    }

    let mut active: otp::ActiveModel = otp_model.into();
    active.consumed_at = Set(Some(now));
    active
        .update(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

    Ok(())
}

async fn can_resend_for_purpose(
    db: &DatabaseConnection,
    user_id: Uuid,
    purpose: &str,
    cooldown_seconds: i64,
) -> Result<bool, AppError> {
    let now = Utc::now();
    let latest = otp::Entity::find()
        .filter(otp::Column::UserId.eq(user_id))
        .filter(otp::Column::Purpose.eq(purpose))
        .order_by_desc(otp::Column::CreatedAt)
        .one(db)
        .await
        .map_err(|e| AppError::internal(format!("db error: {e}")))?;

    if let Some(otp_model) = latest
        && otp_model.created_at + Duration::seconds(cooldown_seconds) > now
    {
        return Ok(false);
    }
    Ok(true)
}
