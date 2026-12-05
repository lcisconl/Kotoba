//! Admin screen (role admin; Expo `app/admin/index.tsx`): invites, users, jobs, server stats.

use crate::error::CoreError;
use crate::model::{
    AdminJob, AdminJobsQuery, AdminStats, AdminUser, AdminUserPatch, CreateInviteRequest, Invite,
};

use super::KotobaCore;

#[uniffi::export(async_runtime = "tokio")]
impl KotobaCore {
    /// Whether the signed-in user may open the admin screen.
    pub fn is_admin(&self) -> bool {
        self.session.user().is_some_and(|u| u.role == crate::model::UserRole::Admin)
    }

    pub async fn admin_list_invites(&self) -> Result<Vec<Invite>, CoreError> {
        self.api.list_invites().await
    }

    pub async fn admin_create_invite(&self, request: CreateInviteRequest) -> Result<Invite, CoreError> {
        self.api.create_invite(&request).await
    }

    pub async fn admin_delete_invite(&self, code: String) -> Result<(), CoreError> {
        self.api.delete_invite(&code).await
    }

    pub async fn admin_list_users(&self) -> Result<Vec<AdminUser>, CoreError> {
        self.api.list_users().await
    }

    pub async fn admin_update_user(&self, id: i64, patch: AdminUserPatch) -> Result<AdminUser, CoreError> {
        self.api.update_user(id, &patch).await
    }

    pub async fn admin_list_jobs(&self, query: AdminJobsQuery) -> Result<Vec<AdminJob>, CoreError> {
        self.api.list_jobs(&query).await
    }

    pub async fn admin_stats(&self) -> Result<AdminStats, CoreError> {
        self.api.admin_stats().await
    }
}
