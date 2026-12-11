use crate::models::KnowledgeRow;
use serde_json::Value;

pub const MAX_TAXONOMY_ENTRIES: usize = 50;
pub const MAX_TAXONOMY_NAME_CHARS: usize = 64;
pub const MAX_TAXONOMY_DESCRIPTION_CHARS: usize = 500;
pub const MAX_TAXONOMY_KEYWORDS: usize = 20;
pub const MAX_INSTRUCTIONS_CHARS: usize = 8_000;
pub const MAX_KNOWLEDGE_TITLE_CHARS: usize = 200;
pub const MAX_KNOWLEDGE_CONTENT_CHARS: usize = 20_000;
pub const KNOWLEDGE_PROMPT_BUDGET_CHARS: usize = 6_000;
const KNOWLEDGE_DOCUMENT_BUDGET_CHARS: usize = 2_500;

/// A per-project taxonomy is a small, declarative list of categories the host
/// uses for its own product language. It guides the assistant and is surfaced
/// in the console; the Engine keeps its own stable coarse categories.
pub fn validate_taxonomy(taxonomy: &Value) -> Result<(), String> {
    let Some(entries) = taxonomy.as_array() else {
        return Err("taxonomy must be an array of categories".to_owned());
    };
    if entries.len() > MAX_TAXONOMY_ENTRIES {
        return Err(format!(
            "taxonomy supports at most {MAX_TAXONOMY_ENTRIES} categories"
        ));
    }
    if taxonomy.to_string().len() > 20_000 {
        return Err("taxonomy is too large".to_owned());
    }
    let mut names = std::collections::HashSet::new();
    for entry in entries {
        let Some(object) = entry.as_object() else {
            return Err("each taxonomy entry must be an object".to_owned());
        };
        let name = object
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or_default();
        let count = name.chars().count();
        if count == 0 || count > MAX_TAXONOMY_NAME_CHARS {
            return Err(format!(
                "taxonomy names must contain between 1 and {MAX_TAXONOMY_NAME_CHARS} characters"
            ));
        }
        if !names.insert(name.to_lowercase()) {
            return Err(format!("taxonomy category '{name}' is duplicated"));
        }
        if let Some(description) = object.get("description") {
            let Some(description) = description.as_str() else {
                return Err("taxonomy descriptions must be strings".to_owned());
            };
            if description.chars().count() > MAX_TAXONOMY_DESCRIPTION_CHARS {
                return Err(format!(
                    "taxonomy descriptions support at most {MAX_TAXONOMY_DESCRIPTION_CHARS} characters"
                ));
            }
        }
        if let Some(keywords) = object.get("keywords") {
            let Some(keywords) = keywords.as_array() else {
                return Err("taxonomy keywords must be an array of strings".to_owned());
            };
            if keywords.len() > MAX_TAXONOMY_KEYWORDS
                || keywords.iter().any(|keyword| {
                    keyword
                        .as_str()
                        .map(str::trim)
                        .map(|keyword| keyword.is_empty() || keyword.chars().count() > 64)
                        .unwrap_or(true)
                })
            {
                return Err(format!(
                    "taxonomy keywords must contain at most {MAX_TAXONOMY_KEYWORDS} non-empty strings"
                ));
            }
        }
    }
    Ok(())
}

pub fn validate_instructions(instructions: &str) -> Result<(), String> {
    if instructions.chars().count() > MAX_INSTRUCTIONS_CHARS {
        return Err(format!(
            "instructions support at most {MAX_INSTRUCTIONS_CHARS} characters"
        ));
    }
    Ok(())
}

pub fn validate_knowledge(title: &str, content: &str) -> Result<(), String> {
    let title_count = title.chars().count();
    if title_count == 0 || title_count > MAX_KNOWLEDGE_TITLE_CHARS {
        return Err(format!(
            "knowledge titles must contain between 1 and {MAX_KNOWLEDGE_TITLE_CHARS} characters"
        ));
    }
    let content_count = content.chars().count();
    if content_count == 0 || content_count > MAX_KNOWLEDGE_CONTENT_CHARS {
        return Err(format!(
            "knowledge content must contain between 1 and {MAX_KNOWLEDGE_CONTENT_CHARS} characters"
        ));
    }
    Ok(())
}

pub fn validate_rate_limits(project: i32, visitor: i32) -> Result<(), String> {
    if !(1..=10_000).contains(&project) {
        return Err("chat_rate_limit_per_minute must be between 1 and 10000".to_owned());
    }
    if !(1..=10_000).contains(&visitor) {
        return Err("visitor_rate_limit_per_minute must be between 1 and 10000".to_owned());
    }
    if visitor > project {
        return Err(
            "visitor_rate_limit_per_minute cannot be greater than chat_rate_limit_per_minute"
                .to_owned(),
        );
    }
    Ok(())
}

/// Selects the most relevant enabled knowledge documents for a turn. Title
/// matches weigh more than body matches. Only documents that match the
/// message are injected; when nothing matches, the single most recent document
/// is used as general project context. The result is bounded by a prompt
/// budget so a large knowledge base cannot flood the prompt.
pub fn relevant_knowledge<'a>(
    message: &str,
    documents: &'a [KnowledgeRow],
) -> Vec<&'a KnowledgeRow> {
    let tokens = tokens(message);
    let mut scored = documents
        .iter()
        .filter(|document| document.enabled)
        .map(|document| {
            let title = document.title.to_lowercase();
            let content = document.content.to_lowercase();
            let score = tokens
                .iter()
                .map(|token| {
                    usize::from(content.contains(token)) + 3 * usize::from(title.contains(token))
                })
                .sum::<usize>();
            (score, document)
        })
        .filter(|(score, _)| *score > 0)
        .collect::<Vec<_>>();
    scored.sort_by(|left, right| {
        right
            .0
            .cmp(&left.0)
            .then_with(|| right.1.created_at.cmp(&left.1.created_at))
    });

    if scored.is_empty() {
        // No match: fall back to the newest document as general context.
        return documents
            .iter()
            .filter(|document| document.enabled)
            .max_by_key(|document| document.created_at)
            .map(|document| vec![document])
            .unwrap_or_default();
    }

    let mut selected = Vec::new();
    let mut used = 0_usize;
    for (_, document) in scored {
        let size = document
            .title
            .chars()
            .count()
            .min(MAX_KNOWLEDGE_TITLE_CHARS)
            + document
                .content
                .chars()
                .count()
                .min(KNOWLEDGE_DOCUMENT_BUDGET_CHARS);
        if used + size > KNOWLEDGE_PROMPT_BUDGET_CHARS && !selected.is_empty() {
            continue;
        }
        used += size;
        selected.push(document);
        if used >= KNOWLEDGE_PROMPT_BUDGET_CHARS {
            break;
        }
    }
    selected
}

pub fn render_knowledge(documents: &[&KnowledgeRow]) -> String {
    let mut output = String::new();
    for document in documents {
        if !output.is_empty() {
            output.push_str("\n\n");
        }
        output.push_str("### ");
        output.push_str(document.title.trim());
        output.push('\n');
        output.push_str(
            &document
                .content
                .chars()
                .take(KNOWLEDGE_DOCUMENT_BUDGET_CHARS)
                .collect::<String>(),
        );
        if document.content.chars().count() > KNOWLEDGE_DOCUMENT_BUDGET_CHARS {
            output.push('…');
        }
    }
    output
}

fn tokens(message: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    for token in message
        .to_lowercase()
        .split(|character: char| !character.is_alphanumeric())
        .filter(|token| token.chars().count() >= 3)
        .take(40)
    {
        if !tokens.iter().any(|existing| existing == token) {
            tokens.push(token.to_owned());
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Utc;
    use uuid::Uuid;

    fn document(title: &str, content: &str, age_seconds: i64) -> KnowledgeRow {
        KnowledgeRow {
            id: Uuid::new_v4(),
            project_id: Uuid::new_v4(),
            title: title.to_owned(),
            content: content.to_owned(),
            enabled: true,
            created_at: Utc::now() - chrono::Duration::seconds(age_seconds),
            updated_at: Utc::now(),
        }
    }

    #[test]
    fn taxonomy_accepts_named_categories_and_rejects_duplicates() {
        assert!(validate_taxonomy(&serde_json::json!([
            {"name": "billing", "description": "Invoices and refunds", "keywords": ["invoice"]},
            {"name": "login", "description": "Authentication"}
        ]))
        .is_ok());
        assert!(validate_taxonomy(&serde_json::json!([
            {"name": "billing"},
            {"name": "Billing"}
        ]))
        .is_err());
        assert!(validate_taxonomy(&serde_json::json!({"name": "billing"})).is_err());
        assert!(validate_taxonomy(&serde_json::json!([{"name": ""}])).is_err());
    }

    #[test]
    fn knowledge_prefers_matching_documents() {
        let documents = vec![
            document("Refund policy", "Refunds take five days.", 10),
            document("Shipping", "Orders ship in two days.", 20),
        ];
        let selected = relevant_knowledge("How long does a refund take?", &documents);
        assert_eq!(selected[0].title, "Refund policy");
    }

    #[test]
    fn knowledge_falls_back_to_the_newest_document() {
        let documents = vec![
            document("Older", "General information.", 20),
            document("Newer", "More general information.", 10),
        ];
        let selected = relevant_knowledge("hello there", &documents);
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].title, "Newer");
    }

    #[test]
    fn rate_limits_are_bounded_and_ordered() {
        assert!(validate_rate_limits(60, 20).is_ok());
        assert!(validate_rate_limits(0, 20).is_err());
        assert!(validate_rate_limits(20, 60).is_err());
    }
}
