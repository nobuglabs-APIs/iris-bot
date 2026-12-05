use crate::error::ApiError;
use chrono::{DateTime, SecondsFormat, Utc};
use serde::{de::Deserializer, Deserialize, Serialize};
use serde_json::{json, Value};
use sqlx::FromRow;
use uuid::Uuid;

#[derive(Clone, Copy, Default, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum ProjectType {
    Saas,
    Ecommerce,
    Banking,
    News,
    Social,
    Healthtech,
    Edtech,
    Fintech,
    Gaming,
    Marketplace,
    Logistics,
    Telecom,
    Govtech,
    Insurance,
    RealEstate,
    Media,
    Enterprise,
    Nonprofit,
    #[default]
    Other,
}

impl ProjectType {
    fn as_str(self) -> &'static str {
        match self {
            Self::Saas => "saas",
            Self::Ecommerce => "ecommerce",
            Self::Banking => "banking",
            Self::News => "news",
            Self::Social => "social",
            Self::Healthtech => "healthtech",
            Self::Edtech => "edtech",
            Self::Fintech => "fintech",
            Self::Gaming => "gaming",
            Self::Marketplace => "marketplace",
            Self::Logistics => "logistics",
            Self::Telecom => "telecom",
            Self::Govtech => "govtech",
            Self::Insurance => "insurance",
            Self::RealEstate => "real_estate",
            Self::Media => "media",
            Self::Enterprise => "enterprise",
            Self::Nonprofit => "nonprofit",
            Self::Other => "other",
        }
    }
}

#[derive(Deserialize)]
pub(super) struct ProjectCreate {
    pub(super) name: String,
    #[serde(default)]
    pub(super) project_type: ProjectType,
    pub(super) custom_project_type: Option<String>,
    pub(super) url: Option<String>,
    pub(super) description: Option<String>,
    pub(super) max_users: Option<i32>,
    pub(super) industry: Option<String>,
    pub(super) region: Option<String>,
    pub(super) mission: Option<String>,
    pub(super) vision: Option<String>,
    pub(super) values: Option<String>,
    pub(super) founded_year: Option<i32>,
    pub(super) company_size: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct ProjectUpdate {
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) name: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) project_type: Option<Option<ProjectType>>,
    pub(super) custom_project_type: Option<String>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) url: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) description: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) max_users: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) industry: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) region: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) mission: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) vision: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) values: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) founded_year: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_patch_field")]
    pub(super) company_size: Option<Option<String>>,
}

fn deserialize_patch_field<'de, D, T>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de>,
{
    Option::<T>::deserialize(deserializer).map(Some)
}

#[derive(FromRow)]
pub(super) struct ProjectRow {
    pub(super) id: Uuid,
    pub(super) name: String,
    pub(super) project_type: String,
    pub(super) url: Option<String>,
    pub(super) description: Option<String>,
    pub(super) max_users: Option<i32>,
    pub(super) logo_url: Option<String>,
    pub(super) industry: Option<String>,
    pub(super) region: Option<String>,
    pub(super) mission: Option<String>,
    pub(super) vision: Option<String>,
    pub(super) project_values: Option<String>,
    pub(super) founded_year: Option<i32>,
    pub(super) company_size: Option<String>,
    pub(super) created_at: Option<DateTime<Utc>>,
}

pub(super) const PROJECT_COLUMNS: &str = r#"
    id, name, project_type, url, description, max_users, logo_url,
    industry, region, mission, vision, "values" AS project_values,
    founded_year, company_size, created_at
"#;

pub(super) fn resolve_created_project_type(
    project_type: ProjectType,
    custom_project_type: Option<&str>,
) -> Result<String, ApiError> {
    if matches!(project_type, ProjectType::Other) {
        return custom_project_type
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| {
                ApiError::Unprocessable(
                    "custom_project_type is required when project_type is 'other'".to_owned(),
                )
            });
    }

    Ok(project_type.as_str().to_owned())
}

pub(super) fn resolve_updated_project_type(
    project_type: ProjectType,
    custom_project_type: Option<&str>,
) -> String {
    if matches!(project_type, ProjectType::Other) {
        return custom_project_type
            .filter(|value| !value.is_empty())
            .unwrap_or("other")
            .to_owned();
    }

    project_type.as_str().to_owned()
}

pub(super) fn project_json(row: ProjectRow, include_created_at: bool) -> Value {
    let created_at = row
        .created_at
        .map(|timestamp| timestamp.to_rfc3339_opts(SecondsFormat::AutoSi, false));
    let mut response = json!({
        "id": row.id.to_string(),
        "name": row.name,
        "project_type": row.project_type,
        "url": row.url,
        "description": row.description,
        "max_users": row.max_users,
        "logo_url": row.logo_url,
        "industry": row.industry,
        "region": row.region,
    });

    if include_created_at {
        response["created_at"] = created_at.map_or(Value::Null, Value::String);
    }

    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn custom_project_type_is_required_for_other() {
        assert!(resolve_created_project_type(ProjectType::Other, None).is_err());
        assert!(resolve_created_project_type(ProjectType::Other, Some("")).is_err());
        assert_eq!(
            resolve_created_project_type(ProjectType::Other, Some("custom")).unwrap(),
            "custom"
        );
    }

    #[test]
    fn known_project_type_keeps_its_api_value() {
        assert_eq!(
            resolve_created_project_type(ProjectType::Healthtech, None).unwrap(),
            "healthtech"
        );
    }

    #[test]
    fn project_update_keeps_python_custom_type_behavior() {
        assert_eq!(
            resolve_updated_project_type(ProjectType::Other, None),
            "other"
        );
        assert_eq!(
            resolve_updated_project_type(ProjectType::Other, Some("custom")),
            "custom"
        );
    }

    #[test]
    fn project_patch_distinguishes_omitted_fields_from_nulls() {
        let omitted: ProjectUpdate = serde_json::from_value(json!({})).unwrap();
        let cleared: ProjectUpdate = serde_json::from_value(json!({ "url": null })).unwrap();
        let updated: ProjectUpdate =
            serde_json::from_value(json!({ "url": "https://example.test" })).unwrap();

        assert_eq!(omitted.url, None);
        assert_eq!(cleared.url, Some(None));
        assert_eq!(updated.url, Some(Some("https://example.test".to_owned())));
    }
}
