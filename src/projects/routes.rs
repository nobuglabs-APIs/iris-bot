use super::{
    access::require_workspace_role,
    models::{
        project_json, resolve_created_project_type, resolve_updated_project_type, ProjectCreate,
        ProjectRow, ProjectUpdate, PROJECT_COLUMNS,
    },
};
use crate::{auth, config::AppConfig, error::ApiError};
use actix_web::{delete, get, patch, post, web, HttpRequest, HttpResponse};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[get("/workspaces/{workspace_id}/projects/")]
async fn list_projects(
    request: HttpRequest,
    path: web::Path<Uuid>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    let user_id = auth::current_user_id(&request, &pool, &config).await?;
    let workspace_id = path.into_inner();
    require_workspace_role(&pool, user_id, workspace_id, false).await?;

    let rows = sqlx::query_as::<_, ProjectRow>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE workspace_id = $1"
    ))
    .bind(workspace_id)
    .fetch_all(pool.get_ref())
    .await?;

    Ok(HttpResponse::Ok().json(
        rows.into_iter()
            .map(|row| project_json(row, true))
            .collect::<Vec<_>>(),
    ))
}

#[post("/workspaces/{workspace_id}/projects/")]
async fn create_project(
    request: HttpRequest,
    path: web::Path<Uuid>,
    payload: web::Json<ProjectCreate>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    let user_id = auth::current_user_id(&request, &pool, &config).await?;
    let workspace_id = path.into_inner();
    require_workspace_role(&pool, user_id, workspace_id, true).await?;

    let project_type =
        resolve_created_project_type(payload.project_type, payload.custom_project_type.as_deref())?;
    let project_id = Uuid::new_v4();

    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        "INSERT INTO projects
            (id, workspace_id, name, project_type, url, description, max_users, industry, region,
             mission, vision, \"values\", founded_year, company_size)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14)
         RETURNING {PROJECT_COLUMNS}"
    ))
    .bind(project_id)
    .bind(workspace_id)
    .bind(&payload.name)
    .bind(project_type)
    .bind(&payload.url)
    .bind(&payload.description)
    .bind(payload.max_users)
    .bind(&payload.industry)
    .bind(&payload.region)
    .bind(&payload.mission)
    .bind(&payload.vision)
    .bind(&payload.values)
    .bind(payload.founded_year)
    .bind(&payload.company_size)
    .fetch_one(pool.get_ref())
    .await?;

    Ok(HttpResponse::Ok().json(project_json(row, false)))
}

#[get("/workspaces/{workspace_id}/projects/{project_id}")]
async fn get_project(
    request: HttpRequest,
    path: web::Path<(Uuid, Uuid)>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    let user_id = auth::current_user_id(&request, &pool, &config).await?;
    let (workspace_id, project_id) = path.into_inner();
    require_workspace_role(&pool, user_id, workspace_id, false).await?;

    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE id = $1 AND workspace_id = $2"
    ))
    .bind(project_id)
    .bind(workspace_id)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::NotFound("Project not found".to_owned()))?;

    Ok(HttpResponse::Ok().json(project_json(row, true)))
}

#[patch("/workspaces/{workspace_id}/projects/{project_id}")]
async fn update_project(
    request: HttpRequest,
    path: web::Path<(Uuid, Uuid)>,
    payload: web::Json<ProjectUpdate>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    let user_id = auth::current_user_id(&request, &pool, &config).await?;
    let (workspace_id, project_id) = path.into_inner();
    require_workspace_role(&pool, user_id, workspace_id, true).await?;

    let current = sqlx::query_as::<_, ProjectRow>(&format!(
        "SELECT {PROJECT_COLUMNS} FROM projects WHERE id = $1 AND workspace_id = $2"
    ))
    .bind(project_id)
    .bind(workspace_id)
    .fetch_optional(pool.get_ref())
    .await?
    .ok_or_else(|| ApiError::NotFound("Project not found".to_owned()))?;

    let name = match payload.name.as_ref() {
        Some(Some(name)) => name.as_str(),
        Some(None) => return Err(ApiError::Unprocessable("name cannot be null".to_owned())),
        None => current.name.as_str(),
    };
    let project_type = match payload.project_type {
        Some(Some(project_type)) => {
            resolve_updated_project_type(project_type, payload.custom_project_type.as_deref())
        }
        Some(None) => {
            return Err(ApiError::Unprocessable(
                "project_type cannot be null".to_owned(),
            ))
        }
        None => current.project_type.clone(),
    };
    let url = payload
        .url
        .as_ref()
        .map_or(current.url.as_ref(), |value| value.as_ref());
    let description = payload
        .description
        .as_ref()
        .map_or(current.description.as_ref(), |value| value.as_ref());
    let max_users = payload
        .max_users
        .as_ref()
        .map_or(current.max_users, |value| *value);
    let industry = payload
        .industry
        .as_ref()
        .map_or(current.industry.as_ref(), |value| value.as_ref());
    let region = payload
        .region
        .as_ref()
        .map_or(current.region.as_ref(), |value| value.as_ref());
    let mission = payload
        .mission
        .as_ref()
        .map_or(current.mission.as_ref(), |value| value.as_ref());
    let vision = payload
        .vision
        .as_ref()
        .map_or(current.vision.as_ref(), |value| value.as_ref());
    let project_values = payload
        .values
        .as_ref()
        .map_or(current.project_values.as_ref(), |value| value.as_ref());
    let founded_year = payload
        .founded_year
        .as_ref()
        .map_or(current.founded_year, |value| *value);
    let company_size = payload
        .company_size
        .as_ref()
        .map_or(current.company_size.as_ref(), |value| value.as_ref());

    let row = sqlx::query_as::<_, ProjectRow>(&format!(
        r#"UPDATE projects
           SET name = $3, project_type = $4, url = $5, description = $6,
               max_users = $7, industry = $8, region = $9, mission = $10,
               vision = $11, "values" = $12, founded_year = $13,
               company_size = $14, updated_at = NOW()
           WHERE id = $1 AND workspace_id = $2
           RETURNING {PROJECT_COLUMNS}"#
    ))
    .bind(project_id)
    .bind(workspace_id)
    .bind(name)
    .bind(project_type)
    .bind(url)
    .bind(description)
    .bind(max_users)
    .bind(industry)
    .bind(region)
    .bind(mission)
    .bind(vision)
    .bind(project_values)
    .bind(founded_year)
    .bind(company_size)
    .fetch_one(pool.get_ref())
    .await?;

    Ok(HttpResponse::Ok().json(project_json(row, false)))
}

#[delete("/workspaces/{workspace_id}/projects/{project_id}")]
async fn delete_project(
    request: HttpRequest,
    path: web::Path<(Uuid, Uuid)>,
    pool: web::Data<PgPool>,
    config: web::Data<AppConfig>,
) -> Result<HttpResponse, ApiError> {
    let user_id = auth::current_user_id(&request, &pool, &config).await?;
    let (workspace_id, project_id) = path.into_inner();
    require_workspace_role(&pool, user_id, workspace_id, true).await?;

    let deleted = sqlx::query("DELETE FROM projects WHERE id = $1 AND workspace_id = $2")
        .bind(project_id)
        .bind(workspace_id)
        .execute(pool.get_ref())
        .await?
        .rows_affected();

    if deleted == 0 {
        return Err(ApiError::NotFound("Project not found".to_owned()));
    }

    Ok(HttpResponse::Ok().json(json!({ "status": "deleted" })))
}

pub fn configure(config: &mut web::ServiceConfig) {
    config
        .service(list_projects)
        .service(create_project)
        .service(get_project)
        .service(update_project)
        .service(delete_project);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::AppConfig;
    use actix_web::{http::StatusCode, test, App};
    use jsonwebtoken::Algorithm;
    use sqlx::postgres::PgPoolOptions;

    #[actix_web::test]
    async fn project_routes_require_a_bearer_token() {
        let pool = PgPoolOptions::new()
            .connect_lazy("postgresql://postgres:postgres@localhost:5432/unused")
            .unwrap();
        let config = AppConfig {
            database_url: "postgresql://unused".to_owned(),
            jwt_secret: "test-secret".to_owned(),
            jwt_algorithm: Algorithm::HS256,
            email_verify_required: true,
            cors_origins: vec!["*".to_owned()],
            host: "127.0.0.1".to_owned(),
            port: 8081,
        };
        let app = test::init_service(
            App::new()
                .app_data(web::Data::new(pool))
                .app_data(web::Data::new(config))
                .configure(configure),
        )
        .await;

        let response = test::call_service(
            &app,
            test::TestRequest::get()
                .uri(&format!("/workspaces/{}/projects/", Uuid::new_v4()))
                .to_request(),
        )
        .await;

        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
