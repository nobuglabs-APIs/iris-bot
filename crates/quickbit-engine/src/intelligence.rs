use regex::{Regex, RegexBuilder};
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};
use std::sync::OnceLock;

use crate::LlmClient;

const VERSION: &str = "3.1";
const CATEGORIES: &[(&str, &[&str])] = &[
    (
        "login",
        &[
            "login",
            "log in",
            "signin",
            "sign in",
            "password",
            "authentication",
            "auth",
            "logar",
            "entrar",
        ],
    ),
    (
        "checkout",
        &[
            "checkout",
            "check out",
            "cart",
            "order",
            "purchase",
            "payment page",
            "pagamento",
            "compra",
            "pedido",
            "carrinho",
            "pagar",
        ],
    ),
    (
        "billing",
        &[
            "billing",
            "invoice",
            "subscription",
            "charge",
            "payment",
            "refund",
            "fatura",
            "assinatura",
            "cobrança",
            "cobranca",
        ],
    ),
    ("export", &["export", "csv", "download"]),
    ("dashboard", &["dashboard"]),
    ("search", &["search", "find", "busca"]),
    (
        "settings",
        &["settings", "configuration", "configuração", "configuracao"],
    ),
    ("api", &["api", "endpoint", "webhook"]),
    (
        "notifications",
        &[
            "notification",
            "alert",
            "email",
            "notificação",
            "notificacao",
        ],
    ),
    (
        "ui",
        &[
            "button",
            "layout",
            "design",
            "interface",
            "color",
            "font",
            "visual",
            "ugly",
            "feio",
            "feia",
            "botão",
            "botao",
        ],
    ),
];

const INTENTS: &[(&str, &[&str])] = &[
    (
        "bug",
        &[
            "broken",
            "break",
            "broke",
            "error",
            "fail",
            "fails",
            "failed",
            "crash",
            "cannot",
            "can't",
            "unable",
            "doesn't work",
            "does not work",
            "not working",
            "issue",
            "exception",
            "falhando",
            "falha",
            "falhou",
            "quebrado",
            "quebrou",
            "erro",
            "ruim",
        ],
    ),
    (
        "performance",
        &[
            "slow",
            "latency",
            "lag",
            "takes too long",
            "timeout",
            "timed out",
            "lento",
            "lenta",
            "demorado",
        ],
    ),
    (
        "usability",
        &[
            "confusing",
            "confuso",
            "hard to use",
            "ugly",
            "feio",
            "feia",
            "layout",
            "design",
            "button",
            "botão",
            "botao",
        ],
    ),
    (
        "request",
        &[
            "add",
            "need",
            "would like",
            "feature",
            "please",
            "support",
            "quero",
            "gostaria",
        ],
    ),
    (
        "praise",
        &[
            "love",
            "great",
            "excellent",
            "awesome",
            "amazing",
            "ótimo",
            "ótima",
            "excelente",
        ],
    ),
];

const NEGATIVE: &[&str] = &[
    "broken", "broke", "bad", "error", "fail", "failed", "crash", "cannot", "can't", "unable",
    "ugly", "feio", "feia", "issue", "slow", "timeout", "falhando", "falha", "falhou", "quebrado",
    "quebrou", "erro", "ruim", "lento", "demorado",
];
const POSITIVE: &[&str] = &[
    "love",
    "great",
    "excellent",
    "awesome",
    "amazing",
    "fast",
    "easy",
    "ótimo",
    "ótima",
    "excelente",
    "rápido",
    "fácil",
];
const TRANSACTIONAL: &[&str] = &[
    "checkout",
    "payment",
    "billing",
    "cart",
    "order",
    "subscription",
    "purchase",
];
const TECH_PATTERNS: &[(&str, &str)] = &[
    (
        "javascript_runtime_error",
        r"\b(?:typeerror|referenceerror|syntaxerror|rangeerror|uncaught)\b",
    ),
    (
        "undefined_reference",
        r"\b(?:undefined|not defined|is not defined)\b",
    ),
    (
        "http_5xx",
        r"\b5\d\d\b|\b(?:internal server error|server error)\b",
    ),
    (
        "http_4xx",
        r"\b4\d\d\b|\b(?:unauthorized|forbidden|not found)\b",
    ),
    ("timeout", r"\b(?:timeout|timed out|timing out)\b"),
    (
        "database_error",
        r"\b(?:database|sql|query|deadlock|constraint violation)\b",
    ),
    (
        "network_error",
        r"\b(?:network|connection refused|connection reset|dns)\b",
    ),
    (
        "performance_degradation",
        r"\b(?:slow|latency|takes \d+ ?(?:s|sec|seconds|ms)|too long|lag)\b",
    ),
];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct IntelligenceResult {
    pub normalized_content: String,
    pub signal_type: String,
    pub category: Option<String>,
    pub intent: Option<String>,
    pub sentiment: String,
    pub severity: String,
    pub failure_mode: Option<String>,
    pub technical: Value,
    pub keywords: Vec<String>,
    pub entities: Vec<String>,
    pub quality_score: f64,
    pub semantic_confidence: f64,
    pub user_impact: Value,
    pub business_impact: Value,
    pub enrichment_version: String,
    pub enrichment_source: String,
}

impl IntelligenceResult {
    /// Decide whether the Python-compatible provider policy would call an LLM.
    pub fn needs_llm(&self, mode: &str) -> bool {
        let mode = mode.to_lowercase();
        if matches!(mode.as_str(), "off" | "false" | "0") {
            return false;
        }
        if !is_empty_object(&self.technical)
            || matches!(
                self.signal_type.as_str(),
                "technical_error" | "system_event"
            )
        {
            return false;
        }
        if matches!(mode.as_str(), "always" | "on" | "true" | "1") {
            return true;
        }
        self.semantic_confidence < 0.72 || self.signal_type == "unknown"
    }

    /// Merge well-formed provider fields while retaining deterministic
    /// structure when the provider returns values with the wrong shape.
    pub fn merge_llm(&mut self, extra: &Value) {
        let Some(extra) = extra.as_object() else {
            return;
        };
        for (key, slot) in [
            ("signal_type", &mut self.signal_type),
            ("severity", &mut self.severity),
        ] {
            if let Some(value) = extra.get(key).and_then(Value::as_str) {
                if !value.is_empty() {
                    *slot = value.to_owned();
                }
            }
        }
        for (key, slot) in [
            ("category", &mut self.category),
            ("intent", &mut self.intent),
            ("failure_mode", &mut self.failure_mode),
        ] {
            if let Some(value) = extra.get(key).and_then(Value::as_str) {
                if !value.is_empty() {
                    *slot = Some(value.to_owned());
                }
            }
        }
        if let Some(value) = extra.get("user_impact").filter(|value| value.is_object()) {
            self.user_impact = value.clone();
        }
        if let Some(values) = extra.get("entities").and_then(Value::as_array) {
            self.entities = values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(values) = extra.get("keywords").and_then(Value::as_array) {
            self.keywords = values
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect();
        }
        if let Some(confidence) = extra.get("confidence").and_then(Value::as_f64) {
            self.semantic_confidence = self.semantic_confidence.max(confidence.min(1.0));
        }
    }
}

/// Run the same conditional interpretation step as Python's active Brain
/// stage. Provider failures leave the deterministic result unchanged.
pub async fn enrich_with_llm(
    result: &mut IntelligenceResult,
    raw: &str,
    mode: &str,
    client: &LlmClient,
) -> bool {
    if !result.needs_llm(mode) {
        return false;
    }

    let system = concat!(
        "You are QuickBit's signal understanding model. Return JSON only. ",
        "Never invent facts. Improve classification only when supported by the signal. ",
        "Allowed signal_type: user_feedback, technical_error, behavioral_event, system_event, ",
        "performance_event, request, praise, complaint, unknown. ",
        "Allowed intent: bug, performance, usability, request, praise, unknown. ",
        "severity: low, medium, high, critical."
    );
    let mut current_understanding = serde_json::to_value(&*result).unwrap_or_else(|_| json!({}));
    if let Some(current) = current_understanding.as_object_mut() {
        current.remove("enrichment_source");
    }
    let prompt = json!({
        "signal": raw,
        "current_understanding": current_understanding,
        "schema": {
            "signal_type": "string",
            "category": "string|null",
            "intent": "string|null",
            "failure_mode": "string|null",
            "severity": "string",
            "user_impact": {
                "type": "string",
                "action": "string|null",
                "scope": "string",
                "level": "string"
            },
            "confidence": "number 0..1",
            "entities": ["string"],
            "keywords": ["string"]
        }
    });
    let messages = json!([
        {"role": "system", "content": system},
        {"role": "user", "content": prompt.to_string()}
    ]);
    let Some(extra) = client.generate_json(&messages).await else {
        return false;
    };

    result.merge_llm(&extra);
    result.enrichment_source = "local_rules+llm".to_owned();
    true
}

/// Port of the deterministic half of `IntelligentEnrichmentStage` (v3.1).
pub fn process_intelligence(
    raw: &str,
    inherited_category: Option<&str>,
    inherited_intent: Option<&str>,
    inherited_sentiment: Option<&str>,
    raw_is_object: bool,
) -> IntelligenceResult {
    let text = normalize(raw);
    let category = inherited_category
        .filter(|value| CATEGORIES.iter().any(|(name, _)| *name == *value))
        .map(str::to_owned)
        .or_else(|| classify(&text, CATEGORIES));
    let mut intent = inherited_intent
        .filter(|value| INTENTS.iter().any(|(name, _)| *name == *value))
        .map(str::to_owned)
        .or_else(|| classify(&text, INTENTS));

    let technical = detect_technical(&text, raw);
    let signal_type = signal_type(raw, raw_is_object, !is_empty_object(&technical), &text);
    if !is_empty_object(&technical) && intent.is_none() {
        intent = Some("bug".to_owned());
    }

    let sentiment = inherited_sentiment
        .filter(|sentiment| !sentiment.is_empty() && *sentiment != "neutral")
        .map(str::to_owned)
        .unwrap_or_else(|| detect_sentiment(&text));
    let failure_mode = technical
        .get("failure_mode")
        .and_then(Value::as_str)
        .map(str::to_owned)
        .or_else(|| failure_mode(intent.as_deref()));
    let severity = severity(&text, &signal_type, intent.as_deref(), &technical);
    let keywords = keywords(&text);
    let entities = entities(&text, category.as_deref());
    let quality_score = quality(&text, &signal_type, &technical, &keywords);
    let semantic_confidence = confidence(
        category.as_deref(),
        intent.as_deref(),
        &signal_type,
        &technical,
        quality_score,
    );
    let user_impact = user_impact(
        &text,
        &signal_type,
        intent.as_deref(),
        category.as_deref(),
        &technical,
    );
    let business_impact = business_impact(category.as_deref(), &severity);

    IntelligenceResult {
        normalized_content: text,
        signal_type,
        category,
        intent,
        sentiment,
        severity,
        failure_mode,
        technical,
        keywords,
        entities,
        quality_score: round3(quality_score),
        semantic_confidence: round3(semantic_confidence),
        user_impact,
        business_impact,
        enrichment_version: VERSION.to_owned(),
        enrichment_source: "local_rules".to_owned(),
    }
}

fn normalize(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

fn classify(text: &str, groups: &[(&str, &[&str])]) -> Option<String> {
    let mut best_name = None;
    let mut best_score = 0;
    for (name, terms) in groups {
        let score = terms
            .iter()
            .filter(|term| word_match(text, term))
            .map(|term| term.chars().count())
            .sum::<usize>();
        if score > best_score {
            best_name = Some((*name).to_owned());
            best_score = score;
        }
    }
    best_name
}

fn word_match(text: &str, term: &str) -> bool {
    for (start, _) in text.match_indices(term) {
        let end = start + term.len();
        let left = text[..start].chars().next_back();
        let right = text[end..].chars().next();
        if !left.is_some_and(is_word_character) && !right.is_some_and(is_word_character) {
            return true;
        }
    }
    false
}

fn is_word_character(character: char) -> bool {
    character.is_alphanumeric() || character == '_'
}

fn detect_sentiment(text: &str) -> String {
    let negative = NEGATIVE.iter().filter(|term| text.contains(**term)).count();
    let positive = POSITIVE.iter().filter(|term| text.contains(**term)).count();
    if negative > positive {
        "negative".to_owned()
    } else if positive > negative {
        "positive".to_owned()
    } else {
        "neutral".to_owned()
    }
}

fn signal_type(raw: &str, raw_is_object: bool, has_technical: bool, text: &str) -> String {
    if has_technical {
        return "technical_error".to_owned();
    }
    if raw_is_object {
        return "behavioral_event".to_owned();
    }
    if ["http ", "status code", "request failed", "endpoint"]
        .iter()
        .any(|term| raw.to_lowercase().contains(term))
    {
        return "system_event".to_owned();
    }
    if ["slow", "latency", "takes ", "timeout", "timed out"]
        .iter()
        .any(|term| raw.to_lowercase().contains(term))
    {
        return "performance_event".to_owned();
    }
    if [
        "please add",
        "would like",
        "feature request",
        "need a feature",
    ]
    .iter()
    .any(|term| raw.to_lowercase().contains(term))
    {
        return "request".to_owned();
    }
    if POSITIVE.iter().any(|term| text.contains(term)) {
        return "praise".to_owned();
    }
    if NEGATIVE.iter().any(|term| text.contains(term)) {
        return "complaint".to_owned();
    }
    "user_feedback".to_owned()
}

fn tech_patterns() -> &'static [(String, Regex)] {
    static PATTERNS: OnceLock<Vec<(String, Regex)>> = OnceLock::new();
    PATTERNS.get_or_init(|| {
        TECH_PATTERNS
            .iter()
            .map(|(mode, pattern)| {
                (
                    (*mode).to_owned(),
                    Regex::new(pattern).expect("static technical regex must compile"),
                )
            })
            .collect()
    })
}

fn detect_technical(text: &str, raw: &str) -> Value {
    let hits = tech_patterns()
        .iter()
        .filter(|(_, pattern)| pattern.is_match(text))
        .map(|(mode, _)| mode.clone())
        .collect::<Vec<_>>();
    let Some(primary) = hits.first() else {
        return json!({});
    };

    let error_type_match = Regex::new(r"\b(typeerror|referenceerror|syntaxerror|rangeerror)\b")
        .expect("static type pattern must compile");
    let error_type = error_type_match.captures(text).and_then(|captures| {
        captures.get(1).map(|value| match value.as_str() {
            "typeerror" => "TypeError",
            "referenceerror" => "ReferenceError",
            "syntaxerror" => "SyntaxError",
            "rangeerror" => "RangeError",
            other => other,
        })
    });

    let mut info = json!({
        "failure_mode": primary,
        "signals": hits,
        "error_type": error_type,
        "language": if error_type.is_some() { Some("javascript") } else { None },
        "fingerprint": fingerprint(text, primary),
    });

    if info["signals"].as_array().is_some_and(|signals| {
        signals
            .iter()
            .any(|signal| signal == "javascript_runtime_error")
    }) {
        let component_pattern = Regex::new(r"([a-z0-9_-]+)\.js(?::\d+)?")
            .expect("static component pattern must compile");
        let component = component_pattern
            .captures(text)
            .and_then(|captures| captures.get(1))
            .map(|value| {
                value
                    .as_str()
                    .split('.')
                    .next()
                    .unwrap_or_default()
                    .to_lowercase()
            });

        let operation_pattern = RegexBuilder::new(r"\b([a-zA-Z0-9_]+)\s+is not defined\b")
            .case_insensitive(true)
            .build()
            .expect("static operation pattern must compile");
        let source = if raw.is_empty() { text } else { raw };
        let operation = operation_pattern
            .captures(source)
            .and_then(|captures| captures.get(1))
            .map(|value| camel_to_snake(value.as_str()));
        info["component"] = option_string(component);
        info["operation"] = option_string(operation);
        info["user_impact_confidence"] = json!(0.72);
    }

    info
}

fn fingerprint(text: &str, mode: &str) -> String {
    static NUMBER: OnceLock<Regex> = OnceLock::new();
    static HEX: OnceLock<Regex> = OnceLock::new();
    let number = NUMBER.get_or_init(|| Regex::new(r"\b\d+\b").expect("static number regex"));
    let hex = HEX.get_or_init(|| {
        RegexBuilder::new(r"0x[0-9a-f]+")
            .case_insensitive(true)
            .build()
            .expect("static hex regex")
    });
    let with_numbers = number.replace_all(text, "#");
    let cleaned = hex.replace_all(with_numbers.as_ref(), "#");
    format!("{mode}:{}", take_chars(&cleaned, 180))
}

fn camel_to_snake(value: &str) -> String {
    let mut output = String::new();
    for (index, character) in value.chars().enumerate() {
        if index > 0 && character.is_ascii_uppercase() {
            output.push('_');
        }
        output.extend(character.to_lowercase());
    }
    output
}

fn failure_mode(intent: Option<&str>) -> Option<String> {
    match intent {
        Some("usability") => Some("usability_issue".to_owned()),
        Some("performance") => Some("performance_degradation".to_owned()),
        Some("bug") => Some("functional_failure".to_owned()),
        _ => Some("unspecified".to_owned()),
    }
}

fn severity(text: &str, signal_type: &str, intent: Option<&str>, technical: &Value) -> String {
    if has_technical_signal(technical, &["http_5xx", "database_error"]) {
        return "critical".to_owned();
    }
    if has_technical_signal(technical, &["javascript_runtime_error"]) {
        return "high".to_owned();
    }
    if !is_empty_object(technical) {
        return "medium".to_owned();
    }
    if [
        "cannot", "can't", "unable", "blocked", "crash", "broken", "broke", "failing", "falhando",
        "falhou",
    ]
    .iter()
    .any(|term| text.contains(term))
        && intent == Some("bug")
    {
        return "high".to_owned();
    }
    if signal_type == "performance_event" || intent == Some("performance") {
        return "medium".to_owned();
    }
    if intent == Some("usability") {
        return "low".to_owned();
    }
    if intent == Some("bug") {
        "medium".to_owned()
    } else {
        "low".to_owned()
    }
}

fn user_impact(
    text: &str,
    signal_type: &str,
    intent: Option<&str>,
    category: Option<&str>,
    technical: &Value,
) -> Value {
    if !is_empty_object(technical) {
        let calibration = technical
            .get("user_impact_confidence")
            .and_then(Value::as_f64);
        if has_technical_signal(technical, &["http_5xx", "database_error"]) {
            return json!({
                "type": "transaction_failure", "action": category, "scope": "workflow",
                "level": "high", "confidence": calibration.unwrap_or(0.91)
            });
        }
        if has_technical_signal(technical, &["javascript_runtime_error"]) {
            return json!({
                "type": "blocked_action",
                "action": technical.get("component").and_then(Value::as_str).or(category),
                "operation": technical.get("operation").cloned().unwrap_or(Value::Null),
                "scope": "workflow", "level": "high", "confidence": calibration.unwrap_or(0.72)
            });
        }
        if has_technical_signal(technical, &["http_4xx"]) {
            return json!({
                "type": "access_restricted", "action": category, "scope": "workflow",
                "level": "medium", "confidence": calibration.unwrap_or(0.60)
            });
        }
        if has_technical_signal(technical, &["network_error", "timeout"]) {
            return json!({
                "type": "degraded_experience", "action": category, "scope": "workflow",
                "level": "medium", "confidence": calibration.unwrap_or(0.60)
            });
        }
    }
    if ["cannot", "can't", "unable", "blocked", "crash"]
        .iter()
        .any(|term| text.contains(term))
    {
        return json!({
            "type": "blocked_action", "action": category, "scope": "workflow", "level": "high"
        });
    }
    if signal_type == "performance_event" {
        return json!({
            "type": "degraded_experience", "action": category, "scope": "workflow", "level": "medium"
        });
    }
    if intent == Some("usability") {
        return json!({
            "type": "usability", "action": category, "scope": "interface", "level": "low"
        });
    }
    json!({ "type": "unknown", "action": category, "scope": "product", "level": "low" })
}

fn business_impact(category: Option<&str>, severity: &str) -> Value {
    let category = category.unwrap_or_default().to_lowercase();
    if !matches!(severity, "medium" | "high" | "critical")
        || !TRANSACTIONAL.contains(&category.as_str())
    {
        return json!({
            "type": "unknown", "scope": "business", "level": "low", "confidence": 0.0
        });
    }
    if matches!(severity, "high" | "critical") {
        return json!({
            "type": "revenue_blocking", "scope": "business", "level": "high",
            "confidence": 0.68, "hypothesis": true,
            "basis": format!("{category} is a transactional flow reporting a {severity} failure")
        });
    }
    json!({
        "type": "revenue_blocking", "scope": "business", "level": "medium",
        "confidence": 0.50, "hypothesis": true,
        "basis": format!("{category} is a transactional flow reporting a medium-severity problem")
    })
}

fn keywords(text: &str) -> Vec<String> {
    static TOKEN: OnceLock<Regex> = OnceLock::new();
    let token = TOKEN.get_or_init(|| Regex::new(r"[\w-]+").expect("static token regex"));
    let stop = [
        "the", "a", "an", "is", "are", "to", "of", "and", "or", "in", "on", "for", "users", "user",
        "this", "that", "very",
    ];
    let mut seen = Vec::new();
    for value in token.find_iter(text).map(|value| value.as_str()) {
        if value.chars().count() <= 2
            || stop.contains(&value)
            || seen.iter().any(|known: &String| known.as_str() == value)
        {
            continue;
        }
        seen.push(value.to_owned());
        if seen.len() == 16 {
            break;
        }
    }
    seen
}

fn entities(text: &str, category: Option<&str>) -> Vec<String> {
    let mut values = Vec::new();
    for value in [
        "login",
        "password reset",
        "checkout",
        "billing",
        "export",
        "button",
        "api",
        "javascript",
        "payment",
        "dashboard",
    ] {
        if text.contains(value) {
            values.push(value.to_owned());
        }
    }
    if let Some(category) = category {
        if !values.iter().any(|value| value == category) {
            values.push(category.to_owned());
        }
    }
    values
}

fn quality(text: &str, signal_type: &str, technical: &Value, keywords: &[String]) -> f64 {
    let word_count = text.split_whitespace().count();
    let mut score: f64 = 0.35;
    if word_count >= 4 {
        score += 0.15;
    }
    if word_count >= 8 {
        score += 0.10;
    }
    if !keywords.is_empty() {
        score += 0.10;
    }
    if !is_empty_object(technical) {
        score += 0.20;
    }
    if !matches!(signal_type, "unknown" | "complaint") {
        score += 0.05;
    }
    score.min(1.0)
}

fn confidence(
    category: Option<&str>,
    intent: Option<&str>,
    signal_type: &str,
    technical: &Value,
    quality: f64,
) -> f64 {
    let mut score = quality * 0.55;
    if category.is_some() {
        score += 0.20;
    }
    if intent.is_some() {
        score += 0.15;
    }
    if signal_type != "unknown" {
        score += 0.10;
    }
    if !is_empty_object(technical) {
        score = score.max(0.90);
    }
    score.min(1.0)
}

fn has_technical_signal(technical: &Value, expected: &[&str]) -> bool {
    technical
        .get("signals")
        .and_then(Value::as_array)
        .is_some_and(|signals| {
            signals.iter().any(|signal| {
                signal
                    .as_str()
                    .is_some_and(|signal| expected.contains(&signal))
            })
        })
}

fn is_empty_object(value: &Value) -> bool {
    value.as_object().map_or(true, Map::is_empty)
}

fn option_string(value: Option<String>) -> Value {
    value.map_or(Value::Null, Value::String)
}

fn take_chars(value: &str, count: usize) -> String {
    value.chars().take(count).collect()
}

fn round3(value: f64) -> f64 {
    (value * 1_000.0).round() / 1_000.0
}
