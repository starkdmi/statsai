use super::*;
use statsai_core::{Confidence, CostInfo, UsageCounts};

/// Prices `usage` on 2026-11-18, the catalog date of pricing version 7.
///
/// The tests that use it check rates and pricing mechanics, not the clock.
/// Pricing at the current time would make them fail as soon as pricing.json
/// gains a period that has started (see docs/pricing.md).
fn estimate_cost_on_catalog_day(
    provider: &str,
    model: Option<&statsai_core::ModelInfo>,
    usage: &UsageCounts,
) -> CostInfo {
    let catalog_day = chrono::DateTime::parse_from_rfc3339("2026-11-18T12:00:00Z")
        .expect("catalog day")
        .with_timezone(&chrono::Utc);
    estimate_cost_at(provider, model, usage, &catalog_day)
}
#[test]
fn estimates_cost_for_known_model() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(500_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost("codex", Some(&model), &usage);
    assert!(cost.estimated_api_equivalent_usd.is_some());
    assert!(cost
        .pricing_source
        .as_deref()
        .unwrap()
        .starts_with("codex_api_pricing"));
}

#[test]
fn estimates_cost_for_provider_prefixed_model() {
    let model = statsai_core::ModelInfo {
        name: Some("xai/grok-build-0.1".to_string()),
        normalized_name: Some("xai/grok-build-0.1".to_string()),
        provider_model_id: Some("xai/grok-build-0.1".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(500_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("opencode", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(200));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-build-0.1")
    );
}

#[test]
fn estimates_grok_4_5_cost_with_cached_input() {
    let model = statsai_core::ModelInfo {
        name: Some("grok-4.5-latest".to_string()),
        normalized_name: Some("grok-4.5".to_string()),
        provider_model_id: Some("grok-4.5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("grok_build", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(830));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.5")
    );
}

#[test]
fn estimates_grok_4_3_cost_with_discounted_cached_input() {
    let model = statsai_core::ModelInfo {
        name: Some("grok-4.3-latest".to_string()),
        normalized_name: Some("grok-4.3".to_string()),
        provider_model_id: Some("grok-4.3".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("grok_build", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(395));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.3")
    );
}

#[test]
fn estimates_cost_for_proxy_wrapped_claude_model() {
    let model = statsai_core::ModelInfo {
        name: Some("google/antigravity-claude-opus-4-5-thinking".to_string()),
        normalized_name: Some("google/antigravity-claude-opus-4-5-thinking".to_string()),
        provider_model_id: Some("google/antigravity-claude-opus-4-5-thinking".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("opencode", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(3050));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("opencode_api_pricing:claude-opus-4-5")
    );
}

#[test]
fn estimates_cost_for_claude_family_alias() {
    let model = statsai_core::ModelInfo {
        name: Some("claude-opus-4-6-thinking".to_string()),
        normalized_name: Some("claude-opus-4-6".to_string()),
        provider_model_id: Some("claude-opus-4-6-thinking".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("claude_code", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(3050));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-4-6")
    );
}

#[test]
fn claude_fast_mode_prices_all_token_categories_at_premium_rates() {
    let standard_model = statsai_core::ModelInfo {
        name: Some("claude-opus-5".to_string()),
        normalized_name: Some("claude-opus-5".to_string()),
        provider_model_id: Some("claude-opus-5".to_string()),
        speed: Some("standard".to_string()),
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let fast_model = statsai_core::ModelInfo {
        speed: Some("fast".to_string()),
        ..standard_model.clone()
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(2_000_000),
        cache_creation_5m_tokens: Some(1_000_000),
        cache_creation_1h_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let standard = estimate_cost_on_catalog_day("claude_code", Some(&standard_model), &usage);
    let fast = estimate_cost_on_catalog_day("claude_code", Some(&fast_model), &usage);

    assert_eq!(standard.estimated_api_equivalent_usd, Some(4_675));
    assert_eq!(
        standard.estimated_api_equivalent_micro_usd,
        Some(46_750_000)
    );
    assert_eq!(fast.estimated_api_equivalent_usd, Some(9_350));
    assert_eq!(fast.estimated_api_equivalent_micro_usd, Some(93_500_000));
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-5:fast")
    );
}

#[test]
fn historical_claude_fast_mode_uses_the_six_times_opus_rate() {
    let standard_model = statsai_core::ModelInfo {
        name: Some("claude-opus-4-7".to_string()),
        normalized_name: Some("claude-opus-4-7".to_string()),
        provider_model_id: Some("claude-opus-4-7".to_string()),
        speed: Some("standard".to_string()),
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let fast_model = statsai_core::ModelInfo {
        speed: Some("fast".to_string()),
        ..standard_model.clone()
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let standard = estimate_cost_on_catalog_day("claude_code", Some(&standard_model), &usage);
    let fast = estimate_cost_on_catalog_day("claude_code", Some(&fast_model), &usage);

    assert_eq!(standard.estimated_api_equivalent_usd, Some(3_000));
    assert_eq!(fast.estimated_api_equivalent_usd, Some(18_000));
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-4-7:fast")
    );
}

#[test]
fn cursor_grok_fast_mode_doubles_every_rate() {
    let standard_model = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.6-high".to_string()),
        normalized_name: Some("grok-4.6".to_string()),
        provider_model_id: Some("cursor-grok-4.6-high".to_string()),
        speed: Some("standard".to_string()),
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let fast_model = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.6-high-fast".to_string()),
        provider_model_id: Some("cursor-grok-4.6-high-fast".to_string()),
        speed: Some("fast".to_string()),
        ..standard_model.clone()
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let standard = estimate_cost_on_catalog_day("cursor", Some(&standard_model), &usage);
    let fast = estimate_cost_on_catalog_day("cursor", Some(&fast_model), &usage);

    // 2.00 input + 2.00 cache write + 0.50 cache read + 6.00 output.
    assert_eq!(
        standard.estimated_api_equivalent_micro_usd,
        Some(10_500_000)
    );
    assert_eq!(fast.estimated_api_equivalent_micro_usd, Some(21_000_000));
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6:fast")
    );
}

#[test]
fn cursor_grok_4_5_fast_doubles_input_and_triples_output() {
    let standard_model = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.5-high".to_string()),
        normalized_name: Some("grok-4.5".to_string()),
        provider_model_id: Some("cursor-grok-4.5-high".to_string()),
        speed: Some("standard".to_string()),
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let fast_model = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.5-high-fast".to_string()),
        provider_model_id: Some("cursor-grok-4.5-high-fast".to_string()),
        speed: Some("fast".to_string()),
        ..standard_model.clone()
    };
    let usage = |input, cached, output| UsageCounts {
        input_tokens: Some(input),
        cache_read_tokens: Some(cached),
        output_tokens: Some(output),
        ..UsageCounts::default()
    };

    // Each category is priced on its own so the differing multipliers show.
    let input_only = usage(1_000_000, 0, 0);
    let cached_only = usage(0, 1_000_000, 0);
    let output_only = usage(0, 0, 1_000_000);
    let rate = |model, usage: &UsageCounts| {
        estimate_cost_on_catalog_day("cursor", Some(model), usage)
            .estimated_api_equivalent_micro_usd
            .expect("cost")
    };

    assert_eq!(rate(&standard_model, &input_only), 2_000_000);
    assert_eq!(rate(&fast_model, &input_only), 4_000_000);
    // xAI documents 4.5 cached input at $0.30/M, so 2x is $0.60/M, not $1.00/M.
    assert_eq!(rate(&standard_model, &cached_only), 300_000);
    assert_eq!(rate(&fast_model, &cached_only), 600_000);
    assert_eq!(rate(&standard_model, &output_only), 6_000_000);
    assert_eq!(rate(&fast_model, &output_only), 18_000_000);
}

#[test]
fn gpt_5_6_sol_uses_the_promotional_rate_from_its_start_date() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5.6-sol".to_string()),
        normalized_name: Some("gpt-5.6-sol".to_string()),
        provider_model_id: Some("gpt-5.6-sol".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let on = |timestamp: &str| {
        let date = chrono::DateTime::parse_from_rfc3339(timestamp)
            .expect("valid timestamp")
            .with_timezone(&chrono::Utc);
        estimate_cost_at("codex", Some(&model), &usage, &date)
            .estimated_api_equivalent_micro_usd
            .expect("cost")
    };

    // 5.00 + 6.25 + 0.50 + 30.00 before the cut.
    assert_eq!(on("2026-08-20T23:59:59Z"), 41_750_000);
    // 4.00 + 5.00 + 0.40 + 20.00 from 2026-08-21.
    assert_eq!(on("2026-08-21T00:00:00Z"), 29_400_000);
    assert_eq!(on("2026-09-05T12:00:00Z"), 29_400_000);
}

#[test]
fn mythos_5_1_prices_cache_reads_below_mythos_5() {
    let usage = UsageCounts {
        cache_read_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let model = |name: &str| statsai_core::ModelInfo {
        name: Some(name.to_string()),
        normalized_name: Some(normalize_model_name(name)),
        provider_model_id: Some(name.to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };

    let mythos_5 =
        estimate_cost_on_catalog_day("claude_code", Some(&model("claude-mythos-5")), &usage);
    let mythos_5_1 =
        estimate_cost_on_catalog_day("claude_code", Some(&model("claude-mythos-5-1")), &usage);
    let wrapped = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("anthropic/claude-mythos-5.1")),
        &usage,
    );

    assert_eq!(mythos_5.estimated_api_equivalent_micro_usd, Some(1_000_000));
    assert_eq!(mythos_5_1.estimated_api_equivalent_micro_usd, Some(250_000));
    assert_eq!(wrapped.estimated_api_equivalent_micro_usd, Some(250_000));
}

#[test]
fn fable_5_2_and_mythos_5_2_use_the_november_9_launch_price() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let one_hour = UsageCounts {
        cache_creation_tokens: Some(1_000_000),
        cache_creation_1h_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let long_context = UsageCounts {
        input_tokens: Some(300_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let model = |name: &str, speed: Option<&str>| statsai_core::ModelInfo {
        name: Some(name.to_string()),
        normalized_name: Some(normalize_model_name(name)),
        provider_model_id: Some(name.to_string()),
        speed: speed.map(str::to_string),
        reasoning_level: None,
        reasoning_level_raw: None,
    };

    let fable_5_2 = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("claude-fable-5-2", None)),
        &usage,
    );
    let mythos_5_2 = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("anthropic/claude-mythos-5.2", None)),
        &usage,
    );
    let fable_5 =
        estimate_cost_on_catalog_day("claude_code", Some(&model("claude-fable-5", None)), &usage);
    let dated_fable_5 = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("claude-fable-5-20260610", None)),
        &usage,
    );
    let fast = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("claude-fable-5-2-fast", None)),
        &usage,
    );
    let fast_speed = estimate_cost_on_catalog_day(
        "cursor",
        Some(&model("claude-mythos-5-2", Some("fast"))),
        &usage,
    );
    let hour = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("claude-fable-5-2", None)),
        &one_hour,
    );
    let long = estimate_cost_on_catalog_day(
        "claude_code",
        Some(&model("claude-fable-5-2", None)),
        &long_context,
    );

    // 8 input + 10 5-minute cache write + 0.20 cache read + 40 output.
    assert_eq!(
        fable_5_2.estimated_api_equivalent_micro_usd,
        Some(58_200_000)
    );
    assert_eq!(
        mythos_5_2.estimated_api_equivalent_micro_usd,
        Some(58_200_000)
    );
    assert_ne!(
        fable_5_2.estimated_api_equivalent_micro_usd,
        fable_5.estimated_api_equivalent_micro_usd
    );
    // A dated Fable 5 snapshot contains "claude-fable-5-2" but is still Fable 5:
    // 10 + 12.50 + 1 + 50.
    assert_eq!(
        dated_fable_5.estimated_api_equivalent_micro_usd,
        Some(73_500_000)
    );
    // Fast is 2x input and output, with cache multipliers on the fast input rate:
    // 16 + 20 + 0.40 + 80.
    assert_eq!(fast.estimated_api_equivalent_micro_usd, Some(116_400_000));
    assert_eq!(
        fast_speed.estimated_api_equivalent_micro_usd,
        Some(116_400_000)
    );
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-fable-5-2:fast")
    );
    // 1-hour cache writes stay 2x the input rate in effect.
    assert_eq!(hour.estimated_api_equivalent_micro_usd, Some(16_000_000));
    // 300k input at $8/M plus 1M output at $40/M. No long-context surcharge.
    assert_eq!(long.estimated_api_equivalent_micro_usd, Some(42_400_000));
}

#[test]
fn gpt_5_4_nano_uses_its_own_rates() {
    let nano = test_model("openai/gpt-5.4-nano");
    let gpt_5_4 = test_model("gpt-5.4");
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("codex", Some(&nano), &usage);
    // 0.20 input + 0.20 cache write + 0.02 cached input + 1.25 output.
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(1_670_000));
    assert_ne!(
        cost.estimated_api_equivalent_micro_usd,
        estimate_cost_on_catalog_day("codex", Some(&gpt_5_4), &usage)
            .estimated_api_equivalent_micro_usd
    );
}

#[test]
fn published_openai_fast_mode_is_twice_the_standard_rate_that_day() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let fast_of = |name: &str, timestamp: &str| {
        let at = parse_utc(timestamp);
        let model = statsai_core::ModelInfo {
            speed: Some("fast".to_string()),
            ..test_model(name)
        };
        let standard = estimate_cost_at("codex", Some(&test_model(name)), &usage, &at)
            .estimated_api_equivalent_micro_usd
            .expect("standard");
        let fast = estimate_cost_at("codex", Some(&model), &usage, &at)
            .estimated_api_equivalent_micro_usd
            .expect("fast");
        (standard, fast)
    };

    let (before_standard, before_fast) = fast_of("gpt-5.6-sol", "2026-08-20T23:59:59Z");
    let (promo_standard, promo_fast) = fast_of("gpt-5.6-sol", "2026-08-21T00:00:00Z");
    assert_eq!(before_fast, before_standard.saturating_mul(2));
    assert_eq!(promo_fast, promo_standard.saturating_mul(2));
    assert_ne!(before_fast, promo_fast);

    // Terra and Luna follow their 2026-07-30 price cut, as Sol follows its promo.
    // Terra: 2 x (2.50 + 3.125 + 0.25 + 15), then 2 x (2 + 2.50 + 0.20 + 12).
    // Luna: 2 x (1 + 1.25 + 0.10 + 6), then 2 x (0.20 + 0.25 + 0.02 + 1.20).
    for (name, before_expected, after_expected) in [
        ("gpt-5.6-terra", 41_750_000, 33_400_000),
        ("gpt-5.6-luna", 16_700_000, 3_340_000),
    ] {
        let (before_standard, before_fast) = fast_of(name, "2026-07-29T23:59:59Z");
        let (after_standard, after_fast) = fast_of(name, "2026-07-30T00:00:00Z");
        assert_eq!(before_fast, before_standard.saturating_mul(2), "{name}");
        assert_eq!(after_fast, after_standard.saturating_mul(2), "{name}");
        assert_eq!(before_fast, before_expected, "{name}");
        assert_eq!(after_fast, after_expected, "{name}");
    }

    for name in [
        "gpt-6.2-astra",
        "gpt-6.2-sol",
        "gpt-6-astra",
        "gpt-6.1-terra",
        "gpt-5.6-terra",
        "gpt-5.6-luna",
        "gpt-5",
        "gpt-5.1",
        "gpt-5.2",
        "gpt-5.3-codex",
        "gpt-5.4-mini",
    ] {
        let (standard, fast) = fast_of(name, "2026-11-18T00:00:00Z");
        assert_eq!(fast, standard.saturating_mul(2), "{name}");
    }
}

#[test]
fn published_openai_fast_rates_that_are_not_a_flat_2x() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let fast = |name: &str| statsai_core::ModelInfo {
        speed: Some("fast".to_string()),
        ..test_model(name)
    };
    let cost = |model: &statsai_core::ModelInfo, usage: &UsageCounts| {
        estimate_cost_on_catalog_day("codex", Some(model), usage).estimated_api_equivalent_micro_usd
    };

    // GPT-5 mini is 1.8x: 0.45 input + 0.45 cache write + 0.045 cached input
    // + 3.60 output.
    assert_eq!(cost(&fast("gpt-5-mini"), &usage), Some(4_545_000));
    assert_eq!(cost(&test_model("gpt-5-mini"), &usage), Some(2_525_000));
    // GPT-5.4 is 2x: 5 + 5 + 0.50 + 30.
    assert_eq!(cost(&fast("gpt-5.4"), &usage), Some(40_500_000));
    // GPT-5.5 is 2.5x: 12.50 + 12.50 + 1.25 + 75.
    assert_eq!(cost(&fast("gpt-5.5"), &usage), Some(101_250_000));
    assert_eq!(
        estimate_cost_on_catalog_day("codex", Some(&fast("gpt-5.5")), &usage)
            .pricing_source
            .as_deref(),
        Some("codex_api_pricing:gpt-5.5:fast")
    );
}

#[test]
fn fast_mode_without_long_context_bills_a_long_request_at_standard() {
    let long_context = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(200_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let boundary = UsageCounts {
        input_tokens: Some(272_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let aggregate = UsageCounts {
        requests: Some(2),
        ..long_context.clone()
    };
    let fast = |name: &str| statsai_core::ModelInfo {
        speed: Some("fast".to_string()),
        ..test_model(name)
    };
    let estimate = |model: &statsai_core::ModelInfo, usage: &UsageCounts| {
        estimate_cost_on_catalog_day("codex", Some(model), usage)
    };

    // GPT-5.5, GPT-5.4 and GPT-5.4 mini fast mode excludes long context, so a
    // fast request over 272k runs and bills at standard, long-context tier
    // included. GPT-5.5: 100k * $10 + 200k * $1 + 1M * $45.
    let gpt_5_5 = estimate(&fast("gpt-5.5"), &long_context);
    assert_eq!(gpt_5_5.estimated_api_equivalent_micro_usd, Some(46_200_000));
    assert_eq!(
        gpt_5_5.estimated_api_equivalent_micro_usd,
        estimate(&test_model("gpt-5.5"), &long_context).estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        gpt_5_5.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.5")
    );
    // GPT-5.4: 100k * $5 + 200k * $0.50 + 1M * $22.50.
    assert_eq!(
        estimate(&fast("gpt-5.4"), &long_context).estimated_api_equivalent_micro_usd,
        Some(23_100_000)
    );
    // GPT-5.4 mini has no long-context tier: 100k * $0.75 + 200k * $0.075
    // + 1M * $4.50.
    assert_eq!(
        estimate(&fast("gpt-5.4-mini"), &long_context).estimated_api_equivalent_micro_usd,
        Some(4_590_000)
    );

    // At exactly 272k the request is still short context and stays fast:
    // 272k * $12.50 + 1M * $75.
    let at_boundary = estimate(&fast("gpt-5.5"), &boundary);
    assert_eq!(
        at_boundary.estimated_api_equivalent_micro_usd,
        Some(78_400_000)
    );
    assert_eq!(
        at_boundary.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.5:fast")
    );
    // An aggregate cannot be split by request size and keeps the fast rate:
    // 100k * $12.50 + 200k * $1.25 + 1M * $75.
    assert_eq!(
        estimate(&fast("gpt-5.5"), &aggregate).estimated_api_equivalent_micro_usd,
        Some(76_500_000)
    );
    // GPT-5.6 does run long prompts in fast mode: 2x the long-context rate.
    // Luna from 2026-07-30: 2 x (100k * $0.40 + 200k * $0.04 + 1M * $1.80).
    let luna = estimate_cost_at(
        "codex",
        Some(&fast("gpt-5.6-luna")),
        &long_context,
        &parse_utc("2026-11-18T00:00:00Z"),
    );
    assert_eq!(luna.estimated_api_equivalent_micro_usd, Some(3_696_000));
}

#[test]
fn gpt_6_2_astra_and_sol_use_the_november_17_launch_price() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let boundary = UsageCounts {
        input_tokens: Some(272_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_context = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(200_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let fast = |name: &str| statsai_core::ModelInfo {
        speed: Some("fast".to_string()),
        ..test_model(name)
    };
    let estimate = |model: &statsai_core::ModelInfo, usage: &UsageCounts| {
        estimate_cost_on_catalog_day("codex", Some(model), usage)
    };

    let astra = estimate(&test_model("gpt-6.2-astra"), &usage);
    let dated_astra = estimate(&test_model("openai/gpt-6.2-astra-2026-11-17"), &usage);
    let sol = estimate(&test_model("gpt-6.2-sol"), &usage);
    let gpt_6_astra = estimate(&test_model("gpt-6-astra"), &usage);

    // 8 input + 10 30-minute cache write + 0.40 cached input + 40 output.
    assert_eq!(astra.estimated_api_equivalent_micro_usd, Some(58_400_000));
    assert_eq!(
        dated_astra.estimated_api_equivalent_micro_usd,
        Some(58_400_000)
    );
    assert_eq!(
        astra.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-6.2-astra")
    );
    assert_ne!(
        astra.estimated_api_equivalent_micro_usd,
        gpt_6_astra.estimated_api_equivalent_micro_usd
    );
    // 2 + 2.50 + 0.10 + 10. The same rates as GPT-6.1 Sol, under its own name.
    assert_eq!(sol.estimated_api_equivalent_micro_usd, Some(14_600_000));
    assert_eq!(
        sol.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-6.2-sol")
    );

    // 272k is still short context: 272k * $8 + 1M * $40.
    assert_eq!(
        estimate(&test_model("gpt-6.2-astra"), &boundary).estimated_api_equivalent_micro_usd,
        Some(42_176_000)
    );
    // Above 272k: 2x input and cached input, 1.5x output, for the whole request.
    // Astra: 100k * $16 + 200k * $0.80 + 1M * $60.
    assert_eq!(
        estimate(&test_model("gpt-6.2-astra"), &long_context).estimated_api_equivalent_micro_usd,
        Some(61_760_000)
    );
    // Sol: 100k * $4 + 200k * $0.20 + 1M * $15.
    assert_eq!(
        estimate(&test_model("gpt-6.2-sol"), &long_context).estimated_api_equivalent_micro_usd,
        Some(15_440_000)
    );

    // Fast is 2x the rate for the same context length.
    let fast_astra = estimate(&fast("gpt-6.2-astra"), &usage);
    assert_eq!(
        fast_astra.estimated_api_equivalent_micro_usd,
        Some(116_800_000)
    );
    assert_eq!(
        fast_astra.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-6.2-astra:fast")
    );
    assert_eq!(
        estimate(&fast("gpt-6.2-sol"), &usage).estimated_api_equivalent_micro_usd,
        Some(29_200_000)
    );
    assert_eq!(
        estimate(&fast("gpt-6.2-astra"), &long_context).estimated_api_equivalent_micro_usd,
        Some(123_520_000)
    );
}

#[test]
fn gpt_5_5_long_context_matches_the_272k_tier() {
    let model = test_model("gpt-5.5");
    let boundary_usage = UsageCounts {
        input_tokens: Some(272_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_usage = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(200_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let aggregate_usage = UsageCounts {
        requests: Some(2),
        ..long_usage.clone()
    };

    let boundary = estimate_cost_on_catalog_day("codex", Some(&model), &boundary_usage);
    let long = estimate_cost_on_catalog_day("codex", Some(&model), &long_usage);
    let aggregate = estimate_cost_on_catalog_day("codex", Some(&model), &aggregate_usage);

    // 272k input at $5/M plus 1M output at $30/M.
    assert_eq!(
        boundary.estimated_api_equivalent_micro_usd,
        Some(31_360_000)
    );
    // Long context: 2x input and cached input, 1.5x output.
    // 100k * $10 + 200k * $1 + 1M * $45.
    assert_eq!(long.estimated_api_equivalent_micro_usd, Some(46_200_000));
    assert_eq!(
        aggregate.estimated_api_equivalent_micro_usd,
        Some(30_600_000)
    );
}

#[test]
fn fable_5_1_prices_cache_reads_below_fable_5() {
    let usage = UsageCounts {
        cache_read_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let model = |name: &str| statsai_core::ModelInfo {
        name: Some(name.to_string()),
        normalized_name: Some(normalize_model_name(name)),
        provider_model_id: Some(name.to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };

    let fable_5 = estimate_cost_on_catalog_day("cursor", Some(&model("claude-fable-5")), &usage);
    let fable_5_1 =
        estimate_cost_on_catalog_day("cursor", Some(&model("claude-fable-5-1")), &usage);
    let cursor_variant = estimate_cost_on_catalog_day(
        "cursor",
        Some(&model("claude-fable-5-1-thinking-max")),
        &usage,
    );

    assert_eq!(fable_5.estimated_api_equivalent_micro_usd, Some(1_000_000));
    assert_eq!(fable_5_1.estimated_api_equivalent_micro_usd, Some(250_000));
    assert_eq!(
        cursor_variant.estimated_api_equivalent_micro_usd,
        Some(250_000)
    );
}

#[test]
fn estimates_cost_for_gpt_6_astra() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-6-astra".to_string()),
        normalized_name: Some("gpt-6-astra".to_string()),
        provider_model_id: Some("gpt-6-astra".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("codex", Some(&model), &usage);

    // 10.00 input + 1.00 cached input + 50.00 output.
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(61_000_000));
}

#[test]
fn gpt_6_astra_reprices_a_whole_request_above_the_context_threshold() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-6-astra".to_string()),
        normalized_name: Some("gpt-6-astra".to_string()),
        provider_model_id: Some("gpt-6-astra".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    // Prompt tokens are input + cache write + cache read.
    let usage = |input| UsageCounts {
        input_tokens: Some(input),
        cache_creation_tokens: Some(50_000),
        cache_read_tokens: Some(50_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    // 200k prompt, default rate: 1.00 + 0.625 + 0.05 + 50.00.
    let standard = estimate_cost_on_catalog_day("codex", Some(&model), &usage(100_000));
    assert_eq!(
        standard.estimated_api_equivalent_micro_usd,
        Some(51_675_000)
    );

    // 400k prompt reprices every token: 6.00 + 1.25 + 0.10 + 75.00.
    let long_context = estimate_cost_on_catalog_day("codex", Some(&model), &usage(300_000));
    assert_eq!(
        long_context.estimated_api_equivalent_micro_usd,
        Some(82_350_000)
    );

    // A Cursor row is a session meter, not one request, so its prompt size is
    // unknowable and it stays at the default rate: 3.00 + 0.625 + 0.05 + 50.00.
    let meter = UsageCounts {
        requests: None,
        ..usage(300_000)
    };
    assert_eq!(
        estimate_cost_on_catalog_day("cursor", Some(&model), &meter)
            .estimated_api_equivalent_micro_usd,
        Some(53_675_000)
    );
}

#[test]
fn cursor_reversed_claude_name_prices_like_the_canonical_name() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let model = statsai_core::ModelInfo {
        name: Some("claude-4.5-sonnet".to_string()),
        normalized_name: Some(normalize_model_name("claude-4.5-sonnet")),
        provider_model_id: Some("claude-4.5-sonnet".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };

    let cost = estimate_cost_on_catalog_day("cursor", Some(&model), &usage);

    // 3.00 input + 15.00 output.
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(18_000_000));
}

#[test]
fn cursor_internal_bot_models_stay_unpriced() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        total_tokens: Some(2_000_000),
        ..UsageCounts::default()
    };
    for name in [
        "grok-bot-automation",
        "grok-bot-default",
        "github_bugbot",
        "auto",
    ] {
        let model = statsai_core::ModelInfo {
            name: Some(name.to_string()),
            normalized_name: Some(normalize_model_name(name)),
            provider_model_id: Some(name.to_string()),
            speed: None,
            reasoning_level: None,
            reasoning_level_raw: None,
        };

        let cost = estimate_cost("cursor", Some(&model), &usage);

        assert_eq!(cost.estimated_api_equivalent_usd, None, "{name}");
        assert_eq!(cost.estimated_api_equivalent_micro_usd, None, "{name}");
        assert_eq!(cost.pricing_source.as_deref(), Some("unknown"), "{name}");
    }
}

#[test]
fn estimates_cost_for_legacy_claude_opus_4() {
    let model = statsai_core::ModelInfo {
        name: Some("claude-opus-4".to_string()),
        normalized_name: Some("claude-opus-4".to_string()),
        provider_model_id: Some("claude-opus-4".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("claude_code", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(9150));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-4")
    );
}

#[test]
fn estimates_cost_for_provider_prefixed_openai_models() {
    let model = statsai_core::ModelInfo {
        name: Some("openai/gpt-5.2-codex".to_string()),
        normalized_name: Some("openai/gpt-5.2-codex".to_string()),
        provider_model_id: Some("openai/gpt-5.2-codex".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(500_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("opencode", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(875));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("opencode_api_pricing:gpt-5.2")
    );

    let model = statsai_core::ModelInfo {
        name: Some("openai/gpt-5.4".to_string()),
        normalized_name: Some("openai/gpt-5.4".to_string()),
        provider_model_id: Some("openai/gpt-5.4".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let cost = estimate_cost_on_catalog_day("opencode", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(1000));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("opencode_api_pricing:gpt-5.4")
    );
}

#[test]
fn gpt_5_4_long_context_pricing_requires_one_explicit_request() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5.4".to_string()),
        normalized_name: Some("gpt-5.4".to_string()),
        provider_model_id: Some("gpt-5.4".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let boundary_usage = UsageCounts {
        input_tokens: Some(272_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_cached_usage = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(200_000),
        output_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let aggregate_usage = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(200_000),
        output_tokens: Some(1_000_000),
        requests: Some(2),
        ..UsageCounts::default()
    };

    let boundary_cost = estimate_cost_on_catalog_day("codex", Some(&model), &boundary_usage);
    let long_cached_cost = estimate_cost_on_catalog_day("codex", Some(&model), &long_cached_usage);
    let aggregate_cost = estimate_cost_on_catalog_day("codex", Some(&model), &aggregate_usage);

    assert_eq!(boundary_cost.estimated_api_equivalent_usd, Some(1568));
    assert_eq!(long_cached_cost.estimated_api_equivalent_usd, Some(2310));
    assert_eq!(aggregate_cost.estimated_api_equivalent_usd, Some(1530));
}

#[test]
fn unknown_model_returns_unknown_cost() {
    let model = statsai_core::ModelInfo {
        name: Some("unknown-model".to_string()),
        normalized_name: Some("unknown-model".to_string()),
        provider_model_id: Some("unknown-model".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        total_tokens: Some(100),
        ..UsageCounts::default()
    };
    let cost = estimate_cost("codex", Some(&model), &usage);
    assert_eq!(cost.confidence, Confidence::Low);
    assert!(cost.estimated_api_equivalent_usd.is_none());
}

#[test]
fn missing_model_returns_unknown_cost() {
    let usage = UsageCounts {
        total_tokens: Some(100),
        ..UsageCounts::default()
    };
    let cost = estimate_cost("codex", None, &usage);
    assert_eq!(cost.confidence, Confidence::Low);
}

#[test]
fn cached_input_reduces_billable() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(200_000),
        cache_read_tokens: Some(800_000),
        output_tokens: Some(0),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_on_catalog_day("codex", Some(&model), &usage);
    // Uncached input = 200K at $1.25/M, cached input = 800K at $0.125/M -> 35 cents.
    assert_eq!(cost.estimated_api_equivalent_usd, Some(35));
}

#[test]
fn reasoning_tokens_are_billed_as_output() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        output_tokens: Some(100_000),
        reasoning_tokens: Some(50_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_on_catalog_day("codex", Some(&model), &usage);
    assert_eq!(cost.estimated_api_equivalent_usd, Some(150));
}

#[test]
fn output_and_reasoning_pricing_does_not_overflow() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        output_tokens: Some(u64::MAX),
        reasoning_tokens: Some(u64::MAX),
        ..UsageCounts::default()
    };

    let cost = estimate_cost("codex", Some(&model), &usage);

    assert!(cost
        .estimated_api_equivalent_usd
        .is_some_and(|cost| cost > 0));
}

#[test]
fn cache_creation_tokens_are_billed_separately() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_on_catalog_day("codex", Some(&model), &usage);
    assert_eq!(cost.estimated_api_equivalent_usd, Some(1263));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5")
    );
}

#[test]
fn claude_one_hour_cache_writes_use_the_extended_ttl_rate() {
    let model = statsai_core::ModelInfo {
        name: Some("claude-sonnet-4-6".to_string()),
        normalized_name: Some("claude-sonnet-4-6".to_string()),
        provider_model_id: Some("claude-sonnet-4-6".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        cache_creation_tokens: Some(1_000_000),
        cache_creation_5m_tokens: Some(400_000),
        cache_creation_1h_tokens: Some(600_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("claude_code", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(510));
}

#[test]
fn unclassified_claude_cache_writes_keep_the_legacy_five_minute_rate() {
    let model = statsai_core::ModelInfo {
        name: Some("claude-sonnet-4-6".to_string()),
        normalized_name: Some("claude-sonnet-4-6".to_string()),
        provider_model_id: Some("claude-sonnet-4-6".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        cache_creation_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("claude_code", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(375));
}

#[test]
fn estimates_gpt_5_6_variant_costs_with_their_distinct_rates() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let after_price_cut = parse_utc("2026-07-30T00:00:00Z");

    for (model_name, expected_cents) in [
        ("gpt-5.6-sol", 4_175),
        ("gpt-5.6-terra", 1_670),
        ("gpt-5.6-luna", 167),
    ] {
        let model = statsai_core::ModelInfo {
            name: Some(model_name.to_string()),
            normalized_name: Some(model_name.to_string()),
            provider_model_id: Some(model_name.to_string()),
            speed: None,
            reasoning_level: None,
            reasoning_level_raw: None,
        };

        let cost = estimate_cost_at("codex", Some(&model), &usage, &after_price_cut);
        let expected_source = format!("codex_api_pricing:{model_name}");
        assert_eq!(cost.estimated_api_equivalent_usd, Some(expected_cents));
        assert_eq!(
            cost.pricing_source.as_deref(),
            Some(expected_source.as_str())
        );
    }
}

#[test]
fn preserves_sub_cent_cost_in_micro_usd() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5".to_string()),
        normalized_name: Some("gpt-5".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000),
        output_tokens: Some(100),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("codex", Some(&model), &usage);

    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(2_250));
    assert_eq!(cost.estimated_api_equivalent_usd, Some(0));
}

#[test]
fn applies_verified_xai_cached_and_long_context_rates() {
    let model = statsai_core::ModelInfo {
        name: Some("grok-4.5".to_string()),
        normalized_name: Some("grok-4.5".to_string()),
        provider_model_id: Some("grok-4.5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let cached_usage = UsageCounts {
        cache_read_tokens: Some(100_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_context_usage = UsageCounts {
        input_tokens: Some(200_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let cached_cost = estimate_cost_on_catalog_day("grok_build", Some(&model), &cached_usage);
    let long_context_cost =
        estimate_cost_on_catalog_day("grok_build", Some(&model), &long_context_usage);

    assert_eq!(cached_cost.estimated_api_equivalent_micro_usd, Some(30_000));
    assert_eq!(
        long_context_cost.estimated_api_equivalent_micro_usd,
        Some(920_000)
    );
}

#[test]
fn applies_gpt_5_6_long_context_rates() {
    let model = statsai_core::ModelInfo {
        name: Some("gpt-5.6-terra".to_string()),
        normalized_name: Some("gpt-5.6-terra".to_string()),
        provider_model_id: Some("gpt-5.6-terra".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(300_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let after_price_cut = parse_utc("2026-07-30T00:00:00Z");
    let cost = estimate_cost_at("codex", Some(&model), &usage, &after_price_cut);

    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(1_380_000));
    assert_eq!(cost.estimated_api_equivalent_usd, Some(138));
}

#[test]
fn sonnet_5_keeps_launch_pricing_after_the_cancelled_september_increase() {
    let model = statsai_core::ModelInfo {
        name: Some("claude-sonnet-5".to_string()),
        normalized_name: Some("claude-sonnet-5".to_string()),
        provider_model_id: Some("claude-sonnet-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let before = estimate_cost_at(
        "claude_code",
        Some(&model),
        &usage,
        &parse_utc("2026-08-31T23:59:59Z"),
    );
    let after = estimate_cost_at(
        "claude_code",
        Some(&model),
        &usage,
        &parse_utc("2026-09-01T00:00:00Z"),
    );

    assert_eq!(before.estimated_api_equivalent_usd, Some(1_200));
    assert_eq!(after.estimated_api_equivalent_usd, Some(1_200));
}

#[test]
fn sonnet_5_5_halves_cache_reads_from_october_7_and_is_not_priced_as_sonnet_5() {
    let model = test_model("claude-sonnet-5.5");
    let usage = UsageCounts {
        cache_creation_tokens: Some(100_000),
        cache_creation_1h_tokens: Some(100_000),
        cache_read_tokens: Some(1_000_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let before = estimate_cost_at(
        "claude_code",
        Some(&model),
        &usage,
        &parse_utc("2026-10-06T23:59:59Z"),
    );
    let after = estimate_cost_at(
        "claude_code",
        Some(&model),
        &usage,
        &parse_utc("2026-10-07T00:00:00Z"),
    );

    assert_eq!(before.estimated_api_equivalent_micro_usd, Some(600_000));
    assert_eq!(after.estimated_api_equivalent_micro_usd, Some(500_000));
    assert_eq!(
        after.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-sonnet-5-5")
    );
}

#[test]
fn haiku_5_5_reprices_a_single_request_above_100k_at_five_times_every_rate() {
    let model = test_model("claude-haiku-5-5");
    let at = parse_utc("2026-10-07T12:00:00Z");
    let short_usage = UsageCounts {
        input_tokens: Some(50_000),
        cache_creation_tokens: Some(30_000),
        cache_creation_5m_tokens: Some(20_000),
        cache_creation_1h_tokens: Some(10_000),
        cache_read_tokens: Some(20_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_usage = UsageCounts {
        cache_read_tokens: Some(30_000),
        ..short_usage.clone()
    };
    let aggregate_usage = UsageCounts {
        requests: Some(2),
        ..long_usage.clone()
    };

    let short = estimate_cost_at("claude_code", Some(&model), &short_usage, &at);
    let long = estimate_cost_at("claude_code", Some(&model), &long_usage, &at);
    let aggregate = estimate_cost_at("claude_code", Some(&model), &aggregate_usage, &at);

    assert_eq!(short.estimated_api_equivalent_micro_usd, Some(14_700));
    assert_eq!(long.estimated_api_equivalent_micro_usd, Some(74_000));
    // Tokens split across several requests cannot be assigned a tier.
    assert_eq!(aggregate.estimated_api_equivalent_micro_usd, Some(14_800));
    assert_eq!(
        long.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-haiku-5-5")
    );
}
fn test_model(name: &str) -> statsai_core::ModelInfo {
    statsai_core::ModelInfo {
        name: Some(name.to_string()),
        normalized_name: Some(name.to_string()),
        provider_model_id: Some(name.to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    }
}

#[test]
fn opus_5_5_prices_both_cache_write_lifetimes_without_long_context_surcharge() {
    let model = test_model("claude-opus-5.5");
    let usage = UsageCounts {
        input_tokens: Some(300_000),
        cache_creation_tokens: Some(200_000),
        cache_creation_5m_tokens: Some(100_000),
        cache_creation_1h_tokens: Some(100_000),
        cache_read_tokens: Some(400_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let at = parse_utc("2026-09-22T12:00:00Z");
    let standard = estimate_cost_at("claude_code", Some(&model), &usage, &at);
    let fast = estimate_cost_at(
        "claude_code",
        Some(&statsai_core::ModelInfo {
            speed: Some("fast".to_string()),
            ..model
        }),
        &usage,
        &at,
    );

    assert_eq!(standard.estimated_api_equivalent_micro_usd, Some(2_780_000));
    assert_eq!(fast.estimated_api_equivalent_micro_usd, Some(5_560_000));
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-5-5:fast")
    );
}

#[test]
fn opus_5_6_and_sonnet_5_6_are_priced_at_their_own_rates_not_as_opus_5_and_sonnet_5() {
    let usage = UsageCounts {
        input_tokens: Some(300_000),
        cache_creation_tokens: Some(200_000),
        cache_creation_5m_tokens: Some(100_000),
        cache_creation_1h_tokens: Some(100_000),
        cache_read_tokens: Some(400_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let at = parse_utc("2026-12-28T12:00:00Z");

    // $4 input, $5 5-minute write, $8 1-hour write, $0.20 cache read, $20 output.
    let opus = test_model("claude-opus-5-6");
    let standard = estimate_cost_at("claude_code", Some(&opus), &usage, &at);
    let fast = estimate_cost_at(
        "claude_code",
        Some(&statsai_core::ModelInfo {
            speed: Some("fast".to_string()),
            ..opus
        }),
        &usage,
        &at,
    );
    assert_eq!(standard.estimated_api_equivalent_micro_usd, Some(2_780_000));
    assert_eq!(
        standard.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-5-6")
    );
    assert_eq!(fast.estimated_api_equivalent_micro_usd, Some(5_560_000));
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-opus-5-6:fast")
    );

    // $2 input, $2.50 5-minute write, $4 1-hour write, $0.10 cache read, $10 output.
    let sonnet = test_model("claude-sonnet-5-6");
    let sonnet = estimate_cost_at("claude_code", Some(&sonnet), &usage, &at);
    assert_eq!(sonnet.estimated_api_equivalent_micro_usd, Some(1_390_000));
    assert_eq!(
        sonnet.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-sonnet-5-6")
    );
}

#[test]
fn gpt_6_sol_6_1_sol_and_luna_reprice_entire_request_above_272k() {
    let at = parse_utc("2026-09-22T12:00:00Z");
    for (name, short_cost, long_cost, fast_long_cost) in [
        ("gpt-6.1-sol", 557_200, 1_064_600, 2_129_200),
        // 100k*$1 + 100k*$1.25 + 72k*$0.05 + 10k*$5 = $0.2786.
        // Over 272k: 2x input and cache, 1.5x output. Fast long is 2x that.
        ("gpt-6.1-terra", 278_600, 532_300, 1_064_600),
        ("gpt-6-sol", 564_400, 1_079_200, 2_158_400),
        ("gpt-6-luna", 28_220, 53_960, 107_920),
    ] {
        let model = test_model(name);
        let short_usage = UsageCounts {
            input_tokens: Some(100_000),
            cache_creation_tokens: Some(100_000),
            cache_read_tokens: Some(72_000),
            output_tokens: Some(10_000),
            requests: Some(1),
            ..UsageCounts::default()
        };
        let long_usage = UsageCounts {
            cache_read_tokens: Some(73_000),
            ..short_usage.clone()
        };
        let standard_short = estimate_cost_at("codex", Some(&model), &short_usage, &at);
        let standard_long = estimate_cost_at("codex", Some(&model), &long_usage, &at);
        let fast_long = estimate_cost_at(
            "codex",
            Some(&statsai_core::ModelInfo {
                speed: Some("fast".to_string()),
                ..model
            }),
            &long_usage,
            &at,
        );

        assert_eq!(
            standard_short.estimated_api_equivalent_micro_usd,
            Some(short_cost)
        );
        assert_eq!(
            standard_long.estimated_api_equivalent_micro_usd,
            Some(long_cost)
        );
        assert_eq!(
            fast_long.estimated_api_equivalent_micro_usd,
            Some(fast_long_cost)
        );
        assert_eq!(
            fast_long.pricing_source.as_deref(),
            Some(format!("codex_api_pricing:{name}:fast").as_str())
        );
    }
}

fn parse_utc(value: &str) -> chrono::DateTime<chrono::Utc> {
    chrono::DateTime::parse_from_rfc3339(value)
        .expect("valid timestamp")
        .with_timezone(&chrono::Utc)
}
#[test]
fn codex_auto_review_reuses_gpt_5_4_rates_before_july_30() {
    let review = test_model("codex-auto-review");
    let gpt_5_4 = test_model("gpt-5.4");
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let before_boundary = parse_utc("2026-07-29T23:59:59Z");

    let review_cost = estimate_cost_at("codex", Some(&review), &usage, &before_boundary);
    let gpt_5_4_cost = estimate_cost_at("codex", Some(&gpt_5_4), &usage, &before_boundary);
    let opencode_cost = estimate_cost_at("opencode", Some(&review), &usage, &before_boundary);

    assert_eq!(
        review_cost.estimated_api_equivalent_usd,
        gpt_5_4_cost.estimated_api_equivalent_usd
    );
    assert_eq!(
        review_cost.estimated_api_equivalent_micro_usd,
        gpt_5_4_cost.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        review_cost.pricing_source.as_deref(),
        Some("codex_api_pricing:codex-auto-review")
    );
    assert_eq!(
        opencode_cost.pricing_source.as_deref(),
        Some("opencode_api_pricing:codex-auto-review")
    );
    assert_eq!(
        gpt_5_4_cost.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.4")
    );
    assert_eq!(review_cost.confidence, Confidence::Medium);
    assert_eq!(
        review_cost.pricing_version.as_deref(),
        Some(embedded_pricing().catalog())
    );
}

#[test]
fn codex_auto_review_reuses_luna_rates_from_july_30() {
    let review = test_model("codex-auto-review");
    let luna = test_model("gpt-5.6-luna");
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let on_boundary = parse_utc("2026-07-30T00:00:00Z");

    let review_cost = estimate_cost_at("codex", Some(&review), &usage, &on_boundary);
    let luna_cost = estimate_cost_at("codex", Some(&luna), &usage, &on_boundary);

    assert_eq!(
        review_cost.estimated_api_equivalent_usd,
        luna_cost.estimated_api_equivalent_usd
    );
    assert_eq!(
        review_cost.estimated_api_equivalent_micro_usd,
        luna_cost.estimated_api_equivalent_micro_usd
    );
    assert_eq!(review_cost.estimated_api_equivalent_usd, Some(167));
    assert_eq!(luna_cost.estimated_api_equivalent_usd, Some(167));
    assert_eq!(
        review_cost.estimated_api_equivalent_micro_usd,
        Some(1_670_000)
    );
    assert_eq!(
        review_cost.pricing_source.as_deref(),
        Some("codex_api_pricing:codex-auto-review")
    );
    assert_eq!(
        luna_cost.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.6-luna")
    );
    assert_eq!(review_cost.confidence, Confidence::Medium);
}

#[test]
fn codex_auto_review_reuses_mapped_model_long_context_multipliers() {
    let review = test_model("codex-auto-review");
    let gpt_5_4 = test_model("gpt-5.4");
    let luna = test_model("gpt-5.6-luna");
    let long_context = UsageCounts {
        input_tokens: Some(300_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let aggregated = UsageCounts {
        requests: Some(2),
        ..long_context.clone()
    };
    let before_boundary = parse_utc("2026-07-29T12:00:00Z");
    let on_boundary = parse_utc("2026-07-30T00:00:00Z");

    let before_review = estimate_cost_at("codex", Some(&review), &long_context, &before_boundary);
    let before_mapped = estimate_cost_at("codex", Some(&gpt_5_4), &long_context, &before_boundary);
    let before_aggregate = estimate_cost_at("codex", Some(&review), &aggregated, &before_boundary);
    let after_review = estimate_cost_at("codex", Some(&review), &long_context, &on_boundary);
    let after_mapped = estimate_cost_at("codex", Some(&luna), &long_context, &on_boundary);

    assert_eq!(
        before_review.estimated_api_equivalent_micro_usd,
        before_mapped.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        after_review.estimated_api_equivalent_micro_usd,
        after_mapped.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        after_review.estimated_api_equivalent_micro_usd,
        Some(138_000)
    );
    assert_ne!(
        before_review.estimated_api_equivalent_micro_usd,
        before_aggregate.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        before_review.pricing_source.as_deref(),
        Some("codex_api_pricing:codex-auto-review")
    );
    assert_eq!(
        after_review.pricing_source.as_deref(),
        Some("codex_api_pricing:codex-auto-review")
    );
}
#[test]
fn gpt_5_6_luna_and_terra_pricing_uses_usage_date() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let before_boundary = parse_utc("2026-07-29T23:59:59Z");
    let on_boundary = parse_utc("2026-07-30T00:00:00Z");

    let luna = estimate_cost_at(
        "codex",
        Some(&test_model("gpt-5.6-luna")),
        &usage,
        &before_boundary,
    );
    let luna_cut = estimate_cost_at(
        "codex",
        Some(&test_model("gpt-5.6-luna")),
        &usage,
        &on_boundary,
    );
    let terra = estimate_cost_at(
        "codex",
        Some(&test_model("gpt-5.6-terra")),
        &usage,
        &before_boundary,
    );
    let terra_cut = estimate_cost_at(
        "codex",
        Some(&test_model("gpt-5.6-terra")),
        &usage,
        &on_boundary,
    );

    assert_eq!(luna.estimated_api_equivalent_usd, Some(835));
    assert_eq!(luna_cut.estimated_api_equivalent_usd, Some(167));
    assert_eq!(terra.estimated_api_equivalent_usd, Some(2_088));
    assert_eq!(terra_cut.estimated_api_equivalent_usd, Some(1_670));
}

#[test]
fn overlay_preserves_provider_reported_provenance() {
    let existing = CostInfo {
        currency: "USD".to_string(),
        estimated_api_equivalent_usd: Some(10),
        provider_reported_usd: Some(42),
        estimated_api_equivalent_micro_usd: Some(100_000),
        provider_reported_micro_usd: Some(420_000),
        pricing_source: Some("claude_stats_cache:costUSD".to_string()),
        pricing_version: Some("legacy".to_string()),
        confidence: Confidence::High,
    };
    let estimated = estimate_cost(
        "codex",
        Some(&test_model("gpt-5")),
        &UsageCounts {
            input_tokens: Some(1_000_000),
            output_tokens: Some(500_000),
            ..UsageCounts::default()
        },
    );

    let overlaid = overlay_estimated_cost(&existing, estimated.clone());

    assert_eq!(overlaid.provider_reported_usd, Some(42));
    assert_eq!(overlaid.provider_reported_micro_usd, Some(420_000));
    assert_eq!(
        overlaid.estimated_api_equivalent_usd,
        estimated.estimated_api_equivalent_usd
    );
    assert_eq!(
        overlaid.estimated_api_equivalent_micro_usd,
        estimated.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        overlaid.pricing_source.as_deref(),
        Some("claude_stats_cache:costUSD")
    );
    assert_eq!(
        overlaid.pricing_version.as_deref(),
        Some(embedded_pricing().catalog())
    );
    assert_eq!(overlaid.confidence, Confidence::High);
}

#[test]
fn overlay_replaces_estimated_only_cost() {
    let existing = unknown_cost();
    let estimated = estimate_cost(
        "codex",
        Some(&test_model("gpt-5")),
        &UsageCounts {
            input_tokens: Some(1_000_000),
            ..UsageCounts::default()
        },
    );

    let overlaid = overlay_estimated_cost(&existing, estimated.clone());

    assert_eq!(overlaid, estimated);
    assert!(overlaid.provider_reported_usd.is_none());
}
#[test]
fn grok_4_6_uses_official_short_context_rates_without_rewriting_identity() {
    let grok_4_6 = test_model("grok-4.6");
    let grok_4_6_build = test_model("grok-4.6-build");
    let grok_4_5 = test_model("grok-4.5");
    let usage = UsageCounts {
        input_tokens: Some(60_000),
        cache_read_tokens: Some(40_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let million_token_usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let grok_4_6_cost = estimate_cost_on_catalog_day("grok_build", Some(&grok_4_6), &usage);
    let grok_4_6_build_cost =
        estimate_cost_on_catalog_day("grok_build", Some(&grok_4_6_build), &usage);
    let grok_4_5_cost = estimate_cost_on_catalog_day("grok_build", Some(&grok_4_5), &usage);
    let grok_4_6_million =
        estimate_cost_on_catalog_day("grok_build", Some(&grok_4_6), &million_token_usage);
    let grok_4_5_million =
        estimate_cost_on_catalog_day("grok_build", Some(&grok_4_5), &million_token_usage);

    assert_eq!(grok_4_6_cost.estimated_api_equivalent_usd, Some(20));
    assert_eq!(
        grok_4_6_cost.estimated_api_equivalent_micro_usd,
        Some(200_000)
    );
    assert_eq!(
        grok_4_6_build_cost.estimated_api_equivalent_micro_usd,
        grok_4_6_cost.estimated_api_equivalent_micro_usd
    );
    assert_ne!(
        grok_4_6_cost.estimated_api_equivalent_micro_usd,
        grok_4_5_cost.estimated_api_equivalent_micro_usd
    );
    assert_eq!(grok_4_6_million.estimated_api_equivalent_usd, Some(850));
    assert_eq!(
        grok_4_6_million.estimated_api_equivalent_micro_usd,
        Some(8_500_000)
    );
    assert_eq!(grok_4_5_million.estimated_api_equivalent_usd, Some(830));
    assert_eq!(
        grok_4_6_cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6")
    );
    assert_eq!(
        grok_4_6_build_cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6")
    );
    assert_eq!(
        grok_4_5_cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.5")
    );
    assert_eq!(
        grok_4_6_cost.pricing_version.as_deref(),
        Some(embedded_pricing().catalog())
    );
}

#[test]
fn grok_4_6_wrapped_ids_keep_observed_identity() {
    let usage = UsageCounts {
        input_tokens: Some(100_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let wrapped = test_model("openrouter/x-ai/grok-4.6");

    let cost = estimate_cost_on_catalog_day("opencode", Some(&wrapped), &usage);

    assert_eq!(cost.estimated_api_equivalent_usd, Some(26));
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(260_000));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6")
    );
}

#[test]
fn grok_4_6_xai_long_context_boundary_includes_cached_tokens() {
    let model = test_model("grok-4.6");
    let just_below = UsageCounts {
        input_tokens: Some(119_999),
        cache_read_tokens: Some(80_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let on_threshold = UsageCounts {
        input_tokens: Some(120_000),
        cache_read_tokens: Some(80_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let short = estimate_cost_on_catalog_day("grok_build", Some(&model), &just_below);
    let long = estimate_cost_on_catalog_day("grok_build", Some(&model), &on_threshold);

    assert_eq!(short.estimated_api_equivalent_micro_usd, Some(339_998));
    assert_eq!(long.estimated_api_equivalent_micro_usd, Some(680_000));
    assert_eq!(
        short.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6")
    );
    assert_eq!(
        long.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.6")
    );
}

#[test]
fn grok_4_6_reasoning_tokens_use_the_output_rate() {
    let model = test_model("grok-4.6");
    let with_output = UsageCounts {
        input_tokens: Some(10_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let with_reasoning = UsageCounts {
        input_tokens: Some(10_000),
        reasoning_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let output_cost = estimate_cost_on_catalog_day("grok_build", Some(&model), &with_output);
    let reasoning_cost = estimate_cost_on_catalog_day("grok_build", Some(&model), &with_reasoning);

    assert_eq!(output_cost.estimated_api_equivalent_micro_usd, Some(80_000));
    assert_eq!(
        reasoning_cost.estimated_api_equivalent_micro_usd,
        output_cost.estimated_api_equivalent_micro_usd
    );
}

#[test]
fn grok_4_6_mixed_requests_sum_short_and_long_context_costs() {
    let model = test_model("grok-4.6");
    let short_request = UsageCounts {
        input_tokens: Some(60_000),
        cache_read_tokens: Some(40_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let long_request = UsageCounts {
        input_tokens: Some(120_000),
        cache_read_tokens: Some(80_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let aggregated = UsageCounts {
        input_tokens: Some(180_000),
        cache_read_tokens: Some(120_000),
        output_tokens: Some(20_000),
        requests: Some(2),
        ..UsageCounts::default()
    };

    let short = estimate_cost_on_catalog_day("grok_build", Some(&model), &short_request);
    let long = estimate_cost_on_catalog_day("grok_build", Some(&model), &long_request);
    let aggregate = estimate_cost_on_catalog_day("grok_build", Some(&model), &aggregated);
    let mut combined = statsai_core::CostAccumulator::default();
    combined.add_estimated(&short);
    combined.add_estimated(&long);

    assert_eq!(short.estimated_api_equivalent_micro_usd, Some(200_000));
    assert_eq!(long.estimated_api_equivalent_micro_usd, Some(680_000));
    assert_eq!(combined.micro_usd(), Some(880_000));
    assert_eq!(combined.cents_rounded(), Some(88));
    assert_eq!(aggregate.estimated_api_equivalent_micro_usd, Some(540_000));
    assert_ne!(
        combined.micro_usd(),
        aggregate.estimated_api_equivalent_micro_usd
    );
}

#[test]
fn grok_4_7_build_uses_standard_and_fast_rates() {
    let standard = test_model("grok-4.7");
    let fast = test_model("grok-4.7-build-fast");
    let usage = UsageCounts {
        input_tokens: Some(100_000),
        cache_read_tokens: Some(90_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let standard_cost = estimate_cost_on_catalog_day("grok_build", Some(&standard), &usage);
    let fast_cost = estimate_cost_on_catalog_day("grok_build", Some(&fast), &usage);

    assert_eq!(
        standard_cost.estimated_api_equivalent_micro_usd,
        Some(305_000)
    );
    assert_eq!(fast_cost.estimated_api_equivalent_micro_usd, Some(610_000));
    assert_eq!(
        standard_cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.7")
    );
    assert_eq!(
        fast_cost.pricing_source.as_deref(),
        Some("xai_api_pricing:grok-4.7:fast")
    );
}

#[test]
fn grok_4_7_build_long_context_starts_at_200k_prompt_tokens() {
    let standard = test_model("grok-4.7");
    let fast = test_model("grok-4.7-build-fast");
    let usage = UsageCounts {
        input_tokens: Some(120_000),
        cache_read_tokens: Some(80_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let above = UsageCounts {
        input_tokens: Some(120_001),
        ..usage.clone()
    };

    let standard_cost = estimate_cost_on_catalog_day("grok_build", Some(&standard), &usage);
    let fast_at = estimate_cost_on_catalog_day("grok_build", Some(&fast), &usage);
    let fast_above = estimate_cost_on_catalog_day("grok_build", Some(&fast), &above);

    assert_eq!(
        standard_cost.estimated_api_equivalent_micro_usd,
        Some(680_000)
    );
    // Exactly 200k stays on the short-context fast card ($4 / $1 / $12).
    assert_eq!(fast_at.estimated_api_equivalent_micro_usd, Some(680_000));
    // 120_001 input at $6, 80k cached input at $1.50, 10k output at $18.
    assert_eq!(
        fast_above.estimated_api_equivalent_micro_usd,
        Some(1_020_006)
    );
}

#[test]
fn cursor_grok_4_7_uses_256k_boundary_and_three_times_fast_long_context_rates() {
    let standard = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.7-xhigh".to_string()),
        normalized_name: Some("grok-4.7".to_string()),
        provider_model_id: Some("cursor-grok-4.7-xhigh".to_string()),
        speed: Some("standard".to_string()),
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let fast = statsai_core::ModelInfo {
        name: Some("cursor-grok-4.7-xhigh-fast".to_string()),
        provider_model_id: Some("cursor-grok-4.7-xhigh-fast".to_string()),
        speed: Some("fast".to_string()),
        ..standard.clone()
    };
    let at_threshold = UsageCounts {
        input_tokens: Some(256_000),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };
    let above_threshold = UsageCounts {
        input_tokens: Some(256_001),
        output_tokens: Some(10_000),
        requests: Some(1),
        ..UsageCounts::default()
    };

    let standard_at = estimate_cost_on_catalog_day("cursor", Some(&standard), &at_threshold);
    let standard_above = estimate_cost_on_catalog_day("cursor", Some(&standard), &above_threshold);
    let fast_at = estimate_cost_on_catalog_day("cursor", Some(&fast), &at_threshold);
    let fast_above = estimate_cost_on_catalog_day("cursor", Some(&fast), &above_threshold);

    assert_eq!(
        standard_at.estimated_api_equivalent_micro_usd,
        Some(572_000)
    );
    assert_eq!(
        standard_above.estimated_api_equivalent_micro_usd,
        Some(1_144_004)
    );
    assert_eq!(fast_at.estimated_api_equivalent_micro_usd, Some(1_144_000));
    assert_eq!(
        fast_above.estimated_api_equivalent_micro_usd,
        Some(1_716_006)
    );
    assert_eq!(
        standard_above.pricing_source.as_deref(),
        Some("cursor_model_pricing:grok-4.7")
    );
    assert_eq!(
        fast_above.pricing_source.as_deref(),
        Some("cursor_model_pricing:grok-4.7:fast")
    );
}

#[test]
fn a_stale_cached_normalization_does_not_shadow_the_observed_name() {
    // Stored before Fable 5.1 existed in the catalog, so the cached
    // normalization points at Fable 5 and its $1.00/M cache-read rate.
    let stale = statsai_core::ModelInfo {
        name: Some("claude-fable-5-1-thinking-max".to_string()),
        normalized_name: Some("claude-fable-5".to_string()),
        provider_model_id: Some("claude-fable-5-1-thinking-max".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        cache_read_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };

    let cost = estimate_cost_on_catalog_day("cursor", Some(&stale), &usage);

    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(250_000));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("cursor_api_pricing:claude-fable-5-1")
    );
}
