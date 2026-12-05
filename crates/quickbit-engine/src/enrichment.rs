use serde::{Deserialize, Serialize};

pub const COARSE_CATEGORIES: &[&str] = &[
    "login/auth",
    "billing/payments",
    "onboarding",
    "performance",
    "stability/crash",
    "ui/ux",
    "feature request",
    "data/export",
    "api/integration",
    "notifications",
    "security/privacy",
    "other",
];

/// Normalize a provider category to the public coarse category contract.
/// Unknown non-empty values become `other`, matching the Python engine.
pub fn normalize_category(raw: Option<&str>) -> Option<String> {
    let value = raw?.trim().to_lowercase();
    if value.is_empty() {
        return None;
    }

    Some(
        COARSE_CATEGORIES
            .iter()
            .find(|candidate| {
                value.as_str() == **candidate
                    || value.contains(**candidate)
                    || (**candidate).contains(value.as_str())
            })
            .copied()
            .unwrap_or("other")
            .to_owned(),
    )
}

const NEGATIVE: &[&str] = &[
    "bug",
    "slow",
    "error",
    "fail",
    "broken",
    "crash",
    "bad",
    "terrible",
    "awful",
    "hate",
    "problem",
    "issue",
    "can't",
    "cannot",
    "doesn't work",
    "does not work",
    "failed",
    "frustrated",
    "unresponsive",
    "missing",
    "incomplete",
    "spam",
    "never",
    "wrong",
    "unusable",
    "unable",
    "useless",
    "missed",
    "blocked",
    "lost",
    "stuck",
];

const POSITIVE: &[&str] = &["love", "great", "excellent", "awesome", "amazing", "nice"];

const CATEGORY_KEYWORDS: &[(&str, &[&str])] = &[
    (
        "login/auth",
        &[
            "login",
            "signin",
            "password",
            "authentication",
            "verify",
            "otp",
            "2fa",
            "sso",
        ],
    ),
    (
        "billing/payments",
        &[
            "billing",
            "invoice",
            "payment",
            "checkout",
            "card",
            "charge",
            "refund",
            "subscription",
        ],
    ),
    (
        "onboarding",
        &[
            "onboarding",
            "signup",
            "register",
            "setup",
            "welcome",
            "first time",
        ],
    ),
    (
        "performance",
        &[
            "slow",
            "lag",
            "delay",
            "loading",
            "takes too long",
            "freeze",
            "hang",
        ],
    ),
    (
        "stability/crash",
        &[
            "error",
            "crash",
            "broken",
            "fail",
            "unresponsive",
            "exception",
            "segfault",
            "stack",
        ],
    ),
    (
        "ui/ux",
        &[
            "layout",
            "button",
            "ui",
            "design",
            "usability",
            "click",
            "menu",
            "styling",
        ],
    ),
    (
        "feature request",
        &[
            "feature",
            "wish",
            "would like",
            "add",
            "request",
            "enhancement",
        ],
    ),
    (
        "data/export",
        &[
            "export",
            "csv",
            "excel",
            "download",
            "import",
            "spreadsheet",
            "column",
        ],
    ),
    (
        "api/integration",
        &["api", "endpoint", "integration", "webhook", "sdk"],
    ),
    (
        "notifications",
        &[
            "notification",
            "notifications",
            "email",
            "alert",
            "push",
            "spam",
            "inbox",
        ],
    ),
    (
        "security/privacy",
        &[
            "security",
            "privacy",
            "hack",
            "unauthorized",
            "suspicious",
            "leak",
            "pii",
        ],
    ),
];

const INTENT_KEYWORDS: &[(&str, &[&str])] = &[
    (
        "bug",
        &[
            "error",
            "crash",
            "broken",
            "doesn't work",
            "fail",
            "bug",
            "missing",
            "incomplete",
        ],
    ),
    (
        "performance",
        &["slow", "delay", "loading", "takes too long"],
    ),
    (
        "feature_request",
        &["feature", "should", "wish", "would like", "add", "request"],
    ),
    ("praise", &["love", "great", "excellent", "awesome"]),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Enrichment {
    pub language: String,
    pub sentiment: String,
    pub sentiment_confidence: f64,
    pub sentiment_nuance: Option<String>,
    pub category: Option<String>,
    pub category_confidence: f64,
    pub topic: Option<String>,
    pub intent: Option<String>,
    pub urgency: f64,
    pub urgency_reason: Option<String>,
    pub quality: String,
    pub entities: Vec<String>,
    pub pii_flags: Vec<String>,
    pub summary: Option<String>,
    pub source: String,
}

impl Default for Enrichment {
    fn default() -> Self {
        Self {
            language: "unknown".to_owned(),
            sentiment: "neutral".to_owned(),
            sentiment_confidence: 0.0,
            sentiment_nuance: None,
            category: None,
            category_confidence: 0.0,
            topic: None,
            intent: None,
            urgency: 0.0,
            urgency_reason: None,
            quality: "low".to_owned(),
            entities: Vec::new(),
            pii_flags: Vec::new(),
            summary: None,
            source: "rules".to_owned(),
        }
    }
}

impl Enrichment {
    pub fn is_llm(&self) -> bool {
        matches!(
            self.source.as_str(),
            "groq" | "openrouter" | "openai" | "local_rules+llm"
        )
    }
}

/// Reproduce the deterministic fallback used by the Python EnrichStage.
pub fn enrich_with_rules(content: &str) -> Enrichment {
    let text = content.to_lowercase();
    let negative = matches_any(&text, NEGATIVE);
    let positive = matches_any(&text, POSITIVE);

    let category = CATEGORY_KEYWORDS
        .iter()
        .find(|(_, keywords)| matches_any(&text, keywords))
        .map(|(category, _)| (*category).to_owned());
    let intent = INTENT_KEYWORDS
        .iter()
        .find(|(_, keywords)| matches_any(&text, keywords))
        .map(|(intent, _)| (*intent).to_owned());

    Enrichment {
        language: detect_language(&text),
        sentiment: if negative {
            "negative".to_owned()
        } else if positive {
            "positive".to_owned()
        } else {
            "neutral".to_owned()
        },
        sentiment_confidence: if negative || positive { 0.75 } else { 0.3 },
        category_confidence: if category.is_some() { 0.75 } else { 0.3 },
        summary: truncate_chars(content, 120).filter(|summary| !summary.is_empty()),
        category,
        intent,
        ..Enrichment::default()
    }
}

/// Merge provider output with deterministic rules, keeping rule matches
/// authoritative for sentiment, category, and intent.
pub fn combine_enrichment(rules: Enrichment, llm: Option<Enrichment>) -> Enrichment {
    let Some(llm) = llm.filter(Enrichment::is_llm) else {
        return rules;
    };

    let (sentiment, sentiment_confidence) =
        if matches!(rules.sentiment.as_str(), "negative" | "positive") {
            (
                rules.sentiment.clone(),
                rules.sentiment_confidence.max(llm.sentiment_confidence),
            )
        } else if matches!(
            llm.sentiment.as_str(),
            "negative" | "positive" | "neutral" | "mixed"
        ) && llm.sentiment_confidence >= 0.65
        {
            (llm.sentiment.clone(), llm.sentiment_confidence)
        } else {
            (rules.sentiment.clone(), rules.sentiment_confidence)
        };

    let provider_category = normalize_category(llm.category.as_deref());
    let (category, category_confidence) = if let Some(category) = rules.category.as_ref() {
        (
            Some(category.clone()),
            rules.category_confidence.max(llm.category_confidence),
        )
    } else if let Some(category) = provider_category {
        (Some(category.clone()), llm.category_confidence)
    } else {
        (None, rules.category_confidence)
    };

    Enrichment {
        language: llm.language,
        sentiment,
        sentiment_confidence,
        sentiment_nuance: llm.sentiment_nuance,
        category,
        category_confidence,
        topic: llm.topic,
        intent: rules.intent.or(llm.intent),
        urgency: llm.urgency.clamp(0.0, 1.0),
        urgency_reason: llm.urgency_reason,
        quality: llm.quality,
        entities: llm.entities,
        pii_flags: llm.pii_flags,
        summary: llm.summary,
        source: llm.source,
    }
}

fn matches_any(text: &str, keywords: &[&str]) -> bool {
    keywords
        .iter()
        .any(|keyword| contains_word_or_phrase(text, keyword))
}

fn contains_word_or_phrase(text: &str, keyword: &str) -> bool {
    for (start, _) in text.match_indices(keyword) {
        let end = start + keyword.len();
        let left_is_word = text[..start]
            .chars()
            .next_back()
            .is_some_and(is_word_character);
        let right_is_word = text[end..].chars().next().is_some_and(is_word_character);
        if !left_is_word && !right_is_word {
            return true;
        }
    }
    false
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn truncate_chars(value: &str, limit: usize) -> Option<String> {
    Some(value.chars().take(limit).collect())
}

// The Python service uses langdetect. This lightweight deterministic detector
// covers the product's primary languages until the shared provider layer moves.
fn detect_language(text: &str) -> String {
    let words = text
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>();
    let candidates = [
        (
            "pt",
            ["não", "que", "com", "para", "uma", "está", "erro", "falha"],
        ),
        (
            "es",
            [
                "que", "con", "para", "pero", "una", "está", "error", "fallo",
            ],
        ),
        (
            "fr",
            [
                "que", "avec", "mais", "une", "est", "pas", "erreur", "bonjour",
            ],
        ),
        (
            "en",
            ["the", "is", "with", "and", "for", "not", "error", "page"],
        ),
    ];
    let mut best_language = "unknown";
    let mut best_score = 0;
    for (language, terms) in candidates {
        let score = words
            .iter()
            .copied()
            .filter(|word| terms.contains(word))
            .count();
        if score > best_score {
            best_language = language;
            best_score = score;
        }
    }

    best_language.to_owned()
}
