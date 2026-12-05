use crate::error::ApiError;
use sqlx::PgPool;
use uuid::Uuid;

pub(super) async fn require_workspace_role(
    pool: &PgPool,
    user_id: Uuid,
    workspace_id: Uuid,
    require_owner: bool,
) -> Result<(), ApiError> {
    let exists =
        sqlx::query_scalar::<_, bool>("SELECT EXISTS(SELECT 1 FROM workspaces WHERE id = $1)")
            .bind(workspace_id)
            .fetch_one(pool)
            .await?;
    if !exists {
        return Err(ApiError::NotFound("Workspace not found".to_owned()));
    }

    let role = sqlx::query_scalar::<_, String>(
        "SELECT role FROM workspace_members WHERE workspace_id = $1 AND user_id = $2",
    )
    .bind(workspace_id)
    .bind(user_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| ApiError::Forbidden("Not a member of this workspace".to_owned()))?;

    if require_owner && !matches!(role.as_str(), "owner" | "admin") {
        return Err(ApiError::Forbidden(
            "Owner or admin role required".to_owned(),
        ));
    }

    Ok(())
}
