//! Admin endpoints (role `admin`).

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::enums::{JobStatus, JobType, UserRole};
use super::query::QueryPairs;
use super::time::ms;

/// An invite code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct Invite {
    pub code: String,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub expires_at: i64,
    pub max_uses: i32,
    pub uses: i32,
}

/// `POST /admin/invites` body (server defaults: 7 days, 1 use).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct CreateInviteRequest {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub expires_in_days: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub max_uses: Option<i32>,
}

/// Per-user quota.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct UserQuota {
    pub ocr_per_day: i32,
    pub storage_mb: i32,
}

/// A user row of `GET /admin/users`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    pub id: i64,
    pub username: String,
    pub role: UserRole,
    #[serde(default)]
    pub disabled: bool,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(default)]
    pub word_count: i32,
    #[serde(default)]
    pub ocr_today: i32,
    pub quota: UserQuota,
}

/// Partial quota of [`AdminUserPatch`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct QuotaPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub ocr_per_day: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub storage_mb: Option<i32>,
}

/// `PATCH /admin/users/{id}` body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize, uniffi::Record)]
pub struct AdminUserPatch {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub role: Option<UserRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub disabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[uniffi(default)]
    pub quota: Option<QuotaPatch>,
}

/// A job row of `GET /admin/jobs` (a `Job` without `result`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AdminJob {
    pub id: i64,
    #[serde(rename = "type")]
    pub job_type: JobType,
    pub status: JobStatus,
    #[serde(default)]
    pub error: Option<String>,
    #[serde(with = "ms")]
    pub created_at: i64,
    #[serde(with = "ms")]
    pub updated_at: i64,
}

/// `GET /admin/stats`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, uniffi::Record)]
#[serde(rename_all = "camelCase")]
pub struct AdminStats {
    pub users: i32,
    pub words: i32,
    pub sources: i32,
    /// Queued + running jobs per worker queue name.
    #[serde(default)]
    pub queue: HashMap<String, i32>,
    pub disk_mb: i64,
}

/// `GET /admin/jobs` query.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, uniffi::Record)]
pub struct AdminJobsQuery {
    #[uniffi(default)]
    pub status: Option<JobStatus>,
}

impl AdminJobsQuery {
    pub fn query_pairs(&self) -> Vec<(String, String)> {
        let mut q = QueryPairs::default();
        q.opt("status", self.status.map(|v| v.as_str()));
        q.into_vec()
    }
}
