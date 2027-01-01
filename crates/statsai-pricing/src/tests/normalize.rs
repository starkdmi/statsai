use super::*;
#[test]
fn normalizes_claude_thinking_variant() {
    assert_eq!(
        normalize_model_name("claude-opus-4-5-thinking"),
        "claude-opus-4-5"
    );
    assert_eq!(
        normalize_model_name("claude-opus-4-6-thinking"),
        "claude-opus-4-6"
    );
    assert_eq!(
        normalize_model_name("claude-sonnet-4-6-thinking"),
        "claude-sonnet-4-6"
    );
}

#[test]
fn normalizes_mythos_5_1_ahead_of_mythos_5() {
    assert_eq!(
        normalize_model_name("claude-mythos-5-1"),
        "claude-mythos-5-1"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5.1"),
        "claude-mythos-5-1"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5-1-thinking-max"),
        "claude-mythos-5-1"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5-thinking-high"),
        "claude-mythos-5"
    );
}

#[test]
fn normalizes_fable_5_2_and_mythos_5_2_ahead_of_earlier_fable_and_mythos() {
    assert_eq!(normalize_model_name("claude-fable-5-2"), "claude-fable-5-2");
    assert_eq!(normalize_model_name("claude-fable-5.2"), "claude-fable-5-2");
    assert_eq!(
        normalize_model_name("claude-fable-5-2-thinking-max"),
        "claude-fable-5-2"
    );
    assert_eq!(
        normalize_model_name("anthropic/claude-fable-5-2"),
        "claude-fable-5-2"
    );
    assert_eq!(normalize_model_name("claude-fable-5-1"), "claude-fable-5-1");
    assert_eq!(normalize_model_name("claude-fable-5"), "claude-fable-5");
    assert_eq!(
        normalize_model_name("claude-mythos-5-2"),
        "claude-mythos-5-2"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5.2"),
        "claude-mythos-5-2"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-mythos-5-2-thinking"),
        "claude-mythos-5-2"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5-1"),
        "claude-mythos-5-1"
    );
    assert_eq!(normalize_model_name("claude-mythos-5"), "claude-mythos-5");
}

#[test]
fn normalizes_fable_5_1_ahead_of_fable_5() {
    assert_eq!(normalize_model_name("claude-fable-5-1"), "claude-fable-5-1");
    assert_eq!(normalize_model_name("claude-fable-5.1"), "claude-fable-5-1");
    assert_eq!(
        normalize_model_name("claude-fable-5-1-thinking-max"),
        "claude-fable-5-1"
    );
    assert_eq!(
        normalize_model_name("claude-fable-5-thinking-high"),
        "claude-fable-5"
    );
}

#[test]
fn normalizes_reversed_cursor_claude_names() {
    assert_eq!(
        normalize_model_name("claude-4.5-sonnet"),
        "claude-sonnet-4-5"
    );
    assert_eq!(normalize_model_name("claude-4.5-haiku"), "claude-haiku-4-5");
    assert_eq!(normalize_model_name("claude-5-opus"), "claude-opus-5");
    // Canonical ordering is untouched by the reversed-name fallback.
    assert_eq!(
        normalize_model_name("claude-sonnet-4-5"),
        "claude-sonnet-4-5"
    );
}

#[test]
fn normalizes_gpt_6_astra() {
    assert_eq!(normalize_model_name("gpt-6-astra"), "gpt-6-astra");
    assert_eq!(normalize_model_name("gpt-6-astra-codex"), "gpt-6-astra");
    assert_eq!(
        normalize_model_name("openai/gpt-6-astra-preview"),
        "gpt-6-astra"
    );
}

#[test]
fn normalizes_sonnet_and_haiku_5_5_without_collapsing_into_older_models() {
    assert_eq!(
        normalize_model_name("claude-sonnet-5-5"),
        "claude-sonnet-5-5"
    );
    assert_eq!(
        normalize_model_name("claude-sonnet-5.5"),
        "claude-sonnet-5-5"
    );
    assert_eq!(
        normalize_model_name("claude-5.5-sonnet"),
        "claude-sonnet-5-5"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-sonnet-5-5-thinking"),
        "claude-sonnet-5-5"
    );
    assert_eq!(normalize_model_name("claude-sonnet-5"), "claude-sonnet-5");
    assert_eq!(
        normalize_model_name("openrouter/claude-sonnet-5"),
        "claude-sonnet-5"
    );
    assert_eq!(normalize_model_name("claude-haiku-5-5"), "claude-haiku-5-5");
    assert_eq!(normalize_model_name("claude-haiku-5.5"), "claude-haiku-5-5");
    assert_eq!(normalize_model_name("claude-5.5-haiku"), "claude-haiku-5-5");
    assert_eq!(
        normalize_model_name("anthropic/claude-haiku-5-5"),
        "claude-haiku-5-5"
    );
}

#[test]
fn normalizes_opus_and_sonnet_5_6_without_collapsing_into_5_5_or_5() {
    for (raw, expected) in [
        ("claude-opus-5-6", "claude-opus-5-6"),
        ("claude-opus-5.6", "claude-opus-5-6"),
        ("claude-5.6-opus", "claude-opus-5-6"),
        ("anthropic/claude-opus-5-6-thinking", "claude-opus-5-6"),
        ("claude-sonnet-5-6", "claude-sonnet-5-6"),
        ("claude-sonnet-5.6", "claude-sonnet-5-6"),
        ("claude-5.6-sonnet", "claude-sonnet-5-6"),
        ("openrouter/claude-sonnet-5-6-thinking", "claude-sonnet-5-6"),
        ("claude-opus-5-5", "claude-opus-5-5"),
        ("claude-opus-5", "claude-opus-5"),
        ("claude-sonnet-5-5", "claude-sonnet-5-5"),
        ("claude-sonnet-5", "claude-sonnet-5"),
    ] {
        assert_eq!(normalize_model_name(raw), expected, "{raw}");
    }
}

#[test]
fn normalizes_gpt_6_1_sol_without_collapsing_into_gpt_6_sol() {
    assert_eq!(normalize_model_name("gpt-6.1-sol"), "gpt-6.1-sol");
    assert_eq!(normalize_model_name("GPT-6.1-Sol"), "gpt-6.1-sol");
    assert_eq!(normalize_model_name("openai/gpt-6.1-sol"), "gpt-6.1-sol");
    assert_eq!(normalize_model_name("openai/gpt-6-sol"), "gpt-6-sol");
}

#[test]
fn normalizes_gpt_6_1_terra_without_collapsing_into_another_terra_or_sol() {
    assert_eq!(normalize_model_name("gpt-6.1-terra"), "gpt-6.1-terra");
    assert_eq!(
        normalize_model_name("openai/gpt-6.1-terra-2026-10-26"),
        "gpt-6.1-terra"
    );
    assert_eq!(normalize_model_name("gpt-5.6-terra"), "gpt-5.6-terra");
    assert_eq!(normalize_model_name("gpt-6.1-sol"), "gpt-6.1-sol");
}

#[test]
fn normalizes_new_opus_and_gpt_6_models_without_collapsing_opus_5_5() {
    assert_eq!(normalize_model_name("claude-opus-5-5"), "claude-opus-5-5");
    assert_eq!(normalize_model_name("claude-opus-5.5"), "claude-opus-5-5");
    assert_eq!(normalize_model_name("claude-5.5-opus"), "claude-opus-5-5");
    assert_eq!(
        normalize_model_name("openrouter/claude-opus-5-5-thinking"),
        "claude-opus-5-5"
    );
    assert_eq!(normalize_model_name("openai/gpt-6-sol"), "gpt-6-sol");
    assert_eq!(
        normalize_model_name("relay/openai-gpt-6-luna"),
        "gpt-6-luna"
    );
}

#[test]
fn normalizes_codex_aliases() {
    assert_eq!(normalize_model_name("gpt-5.1-codex"), "gpt-5-codex");
    assert_eq!(normalize_model_name("gpt-5.1-codex-mini"), "gpt-5-mini");
}

#[test]
fn normalizes_gpt_5_6_family_and_proxy_wrapped_ids() {
    assert_eq!(normalize_model_name("gpt-5.6-sol"), "gpt-5.6-sol");
    assert_eq!(normalize_model_name("gpt-5.6-terra"), "gpt-5.6-terra");
    assert_eq!(normalize_model_name("gpt-5.6-luna"), "gpt-5.6-luna");
    assert_eq!(
        normalize_model_name("relay/openai-gpt-5.6-terra"),
        "gpt-5.6-terra"
    );
}

#[test]
fn dated_fable_5_and_mythos_5_ids_are_not_taken_for_5_2() {
    // Snapshot dates start with 2, so these contain "claude-fable-5-2" and
    // "claude-mythos-5-2" without being 5.2.
    assert_eq!(
        normalize_model_name("claude-fable-5-20260610"),
        "claude-fable-5"
    );
    assert_eq!(
        normalize_model_name("anthropic/claude-fable-5-20260610"),
        "claude-fable-5"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5-20260610"),
        "claude-mythos-5"
    );
    assert_eq!(
        normalize_model_name("claude-fable-5-2-20260915"),
        "claude-fable-5-2"
    );
    assert_eq!(
        normalize_model_name("claude-mythos-5-2-20260915"),
        "claude-mythos-5-2"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-fable-5.2-thinking"),
        "claude-fable-5-2"
    );
}

#[test]
fn normalizes_gpt_6_2_astra_and_sol_without_folding_into_earlier_versions() {
    assert_eq!(normalize_model_name("gpt-6.2-astra"), "gpt-6.2-astra");
    assert_eq!(
        normalize_model_name("openai/gpt-6.2-astra-2026-11-17"),
        "gpt-6.2-astra"
    );
    assert_eq!(normalize_model_name("gpt-6.2-sol"), "gpt-6.2-sol");
    assert_eq!(
        normalize_model_name("openai/gpt-6.2-sol-2026-11-17"),
        "gpt-6.2-sol"
    );
    assert_eq!(normalize_model_name("gpt-6-astra"), "gpt-6-astra");
    assert_eq!(normalize_model_name("gpt-6.1-sol"), "gpt-6.1-sol");
    assert_eq!(normalize_model_name("gpt-6-sol"), "gpt-6-sol");
}

#[test]
fn normalizes_gpt_5_4_nano_ahead_of_gpt_5_4() {
    assert_eq!(normalize_model_name("gpt-5.4-nano"), "gpt-5.4-nano");
    assert_eq!(
        normalize_model_name("openai/gpt-5.4-nano-2026-03-17"),
        "gpt-5.4-nano"
    );
    assert_eq!(normalize_model_name("gpt-5.4"), "gpt-5.4");
    assert_eq!(normalize_model_name("gpt-5.4-mini"), "gpt-5.4-mini");
}

#[test]
fn normalizes_provider_prefixes() {
    assert_eq!(
        normalize_model_name("anthropic/claude-sonnet-4-5"),
        "claude-sonnet-4-5"
    );
    assert_eq!(normalize_model_name("openai/gpt-5"), "gpt-5");
    assert_eq!(normalize_model_name("openai/gpt-5.2-codex"), "gpt-5.2");
    assert_eq!(normalize_model_name("openai/gpt-5.4"), "gpt-5.4");
}

#[test]
fn normalizes_proxy_wrapped_model_names() {
    assert_eq!(
        normalize_model_name("google/antigravity-claude-opus-4-5-thinking"),
        "claude-opus-4-5"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-opus-4-6-thinking"),
        "claude-opus-4-6"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-opus-4-8-thinking"),
        "claude-opus-4-8"
    );
    assert_eq!(
        normalize_model_name("openrouter/claude-sonnet-4-6-thinking"),
        "claude-sonnet-4-6"
    );
    assert_eq!(
        normalize_model_name("google/antigravity-claude-sonnet-4-5-thinking"),
        "claude-sonnet-4-5"
    );
    assert_eq!(
        normalize_model_name("relay/openai-gpt-5.2-codex"),
        "gpt-5.2"
    );
    assert_eq!(
        normalize_model_name("relay/openai-gpt-5-mini"),
        "gpt-5-mini"
    );
    assert_eq!(
        normalize_model_name("relay/openai-gpt-5-nano"),
        "gpt-5-nano"
    );
}

#[test]
fn normalizes_unknown_model_to_lowercase() {
    assert_eq!(normalize_model_name("SomeNewModel"), "somenewmodel");
}

#[test]
fn normalizes_grok_build_aliases() {
    assert_eq!(normalize_model_name("grok-build"), "grok-build-0.1");
    assert_eq!(normalize_model_name("grok-4.5-latest"), "grok-4.5");
    assert_eq!(normalize_model_name("grok-build-latest"), "grok-4.5");
    assert_eq!(normalize_model_name("openrouter/x-ai/grok-4.5"), "grok-4.5");
    assert_eq!(
        normalize_model_name("openrouter/x-ai/grok-build-latest"),
        "grok-4.5"
    );
    assert_eq!(normalize_model_name("grok-4.6"), "grok-4.6");
    assert_eq!(normalize_model_name("grok-4.6-build"), "grok-4.6");
    assert_eq!(normalize_model_name("grok-4.6-latest"), "grok-4.6");
    assert_eq!(normalize_model_name("openrouter/x-ai/grok-4.6"), "grok-4.6");
    assert_eq!(
        normalize_model_name("openrouter/x-ai/grok-4.6-build"),
        "grok-4.6"
    );
    assert_eq!(normalize_model_name("relay/xai-grok-4.6"), "grok-4.6");
    assert_eq!(normalize_model_name("grok-4.7"), "grok-4.7");
    assert_eq!(normalize_model_name("grok-4.7-build-fast"), "grok-4.7");
    assert_eq!(normalize_model_name("cursor-grok-4.7-xhigh"), "grok-4.7");
    assert_eq!(
        normalize_model_name("cursor-grok-4.7-high-fast"),
        "grok-4.7"
    );
}

#[test]
fn normalizes_cursor_composer_aliases() {
    assert_eq!(
        normalize_model_name("grok-composer-2.5-fast"),
        "composer-2.5-fast"
    );
    assert_eq!(normalize_model_name("grok-composer-2.5"), "composer-2.5");
    // Priced on 2026-11-18, the catalog date of pricing version 7, so a later
    // period in pricing.json leaves the expected rates as they are.
    let catalog_day = chrono::NaiveDate::from_ymd_opt(2026, 11, 18).expect("catalog day");
    assert_eq!(
        crate::catalog::pricing_for_model_on("composer-2.5-fast", catalog_day).map(|pricing| (
            pricing.input_per_million,
            pricing.cached_input_per_million,
            pricing.output_per_million
        )),
        Some((3.0, 0.5, 15.0))
    );
}

#[test]
fn normalizes_whitespace() {
    assert_eq!(normalize_model_name("  gpt-5  "), "gpt-5");
}
#[test]
fn preserves_codex_auto_review_observed_identity() {
    assert_eq!(
        normalize_model_name("codex-auto-review"),
        "codex-auto-review"
    );
    assert_eq!(
        normalize_model_name("openai/codex-auto-review"),
        "codex-auto-review"
    );
    assert_eq!(
        normalize_model_name("relay/codex-auto-review"),
        "codex-auto-review"
    );
}

#[test]
fn refreshing_normalization_recovers_a_stale_cached_name() {
    // What a scan produced before Fable 5.1 had its own catalog entry.
    let stale = statsai_core::ModelInfo {
        name: Some("claude-fable-5-1-thinking-max".to_string()),
        normalized_name: Some("claude-fable-5".to_string()),
        provider_model_id: Some("claude-fable-5-1-thinking-max".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };

    let refreshed = model_with_refreshed_normalization(&stale);

    assert_eq!(
        refreshed.normalized_name.as_deref(),
        Some("claude-fable-5-1")
    );
    // Only the derived field moves; the observation is untouched.
    assert_eq!(refreshed.name, stale.name);
    assert_eq!(refreshed.provider_model_id, stale.provider_model_id);
}

#[test]
fn refreshing_normalization_keeps_provider_qualified_and_nameless_models_intact() {
    let qualified = statsai_core::ModelInfo {
        name: Some("xai/grok-build-0.1".to_string()),
        normalized_name: Some("xai/grok-build-0.1".to_string()),
        provider_model_id: Some("xai/grok-build-0.1".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    assert_eq!(
        model_with_refreshed_normalization(&qualified)
            .normalized_name
            .as_deref(),
        Some("grok-build-0.1")
    );

    // An unpriced model drops its provider segment too. Gating on pricing
    // would split one model's history across two group names.
    let unpriced = statsai_core::ModelInfo {
        name: Some("google/gemini-3.1-pro".to_string()),
        normalized_name: Some("gemini-3.1-pro".to_string()),
        provider_model_id: Some("google/gemini-3.1-pro".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    assert_eq!(
        model_with_refreshed_normalization(&unpriced)
            .normalized_name
            .as_deref(),
        Some("gemini-3.1-pro")
    );

    let nameless = statsai_core::ModelInfo {
        name: None,
        normalized_name: Some("whatever-was-cached".to_string()),
        provider_model_id: None,
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    assert_eq!(model_with_refreshed_normalization(&nameless), nameless);
}

#[test]
fn refreshing_normalization_agrees_with_what_a_fresh_scan_records() {
    // A stored event's refreshed name must equal what an adapter would write
    // today, priced or not, or repricing splits a model into two groups.
    for label in [
        "google/gemini-3.1-pro",
        "openrouter/x-ai/grok-4.6",
        "anthropic/claude-sonnet-4-5",
        "some-vendor/not-a-real-model",
        "gpt-5.6-luna",
    ] {
        let scanned = normalize_qualified_model_name(label);
        let model = statsai_core::ModelInfo {
            name: Some(label.to_string()),
            normalized_name: Some(scanned.clone()),
            provider_model_id: Some(label.to_string()),
            speed: None,
            reasoning_level: None,
            reasoning_level_raw: None,
        };

        let refreshed = model_with_refreshed_normalization(&model);

        assert_eq!(refreshed.normalized_name.as_deref(), Some(scanned.as_str()));
    }
}
