//! Edge cases the catalog, cost, and normalizer tests did not yet pin:
//! every dated price change, exact long-context thresholds, Claude cache-write
//! splits, fast-mode detection, unknown models, and reversed Cursor names.

use super::*;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde_json::{json, Value};
use statsai_core::{Confidence, ModelInfo, UsageCounts};

fn day(year: i32, month: u32, date: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, date).expect("valid date")
}

fn midnight(date: NaiveDate) -> DateTime<Utc> {
    date.and_hms_opt(0, 0, 0).expect("midnight").and_utc()
}

fn last_second(date: NaiveDate) -> DateTime<Utc> {
    midnight(date + Duration::days(1)) - Duration::seconds(1)
}

fn model(name: &str) -> ModelInfo {
    ModelInfo {
        name: Some(name.to_string()),
        normalized_name: Some(normalize_qualified_model_name(name)),
        provider_model_id: Some(name.to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    }
}

fn with_speed(name: &str, speed: &str) -> ModelInfo {
    ModelInfo {
        speed: Some(speed.to_string()),
        ..model(name)
    }
}

fn million_of_each() -> UsageCounts {
    UsageCounts {
        input_tokens: Some(1_000_000),
        cache_creation_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    }
}

fn one_request(input: u64, output: u64) -> UsageCounts {
    UsageCounts {
        input_tokens: Some(input),
        output_tokens: Some(output),
        requests: Some(1),
        ..UsageCounts::default()
    }
}

fn micro_usd(
    provider: &str,
    model: &ModelInfo,
    usage: &UsageCounts,
    at: DateTime<Utc>,
) -> Option<i64> {
    estimate_cost_at(provider, Some(model), usage, &at).estimated_api_equivalent_micro_usd
}

fn rates_tuple(pricing: ModelPricing) -> (f64, f64, f64, f64) {
    (
        pricing.input_per_million,
        pricing.cache_creation_per_million,
        pricing.cached_input_per_million,
        pricing.output_per_million,
    )
}

fn period_from(period: &Value) -> Option<NaiveDate> {
    period["from"]
        .as_str()
        .map(|from| NaiveDate::parse_from_str(from, "%Y-%m-%d").expect("period date"))
}

fn period_rates(period: &Value) -> (f64, f64, f64, f64) {
    let rate = |field: &str| period[field].as_f64().expect("rate");
    (
        rate("input"),
        rate("cache_write"),
        rate("cache_read"),
        rate("output"),
    )
}

/// What [`million_of_each`] costs at a period's rates.
fn period_micro_usd(period: &Value) -> Option<i64> {
    let (input, cache_write, cache_read, output) = period_rates(period);
    Some(((input + cache_write + cache_read + output) * 1_000_000.0).round() as i64)
}

/// Every dated `from` in the embedded file: the UTC day before keeps the
/// previous rates, and the start day itself uses the new ones. Both sides are
/// read from the file, so a price update can add, move or repoint a period.
#[test]
fn every_dated_price_change_applies_on_its_utc_day() {
    let file: Value =
        serde_json::from_str(embedded_pricing_text()).expect("embedded pricing.json is JSON");
    let table = embedded_pricing();
    let usage = million_of_each();
    let mut dated = 0usize;

    for (name, entry) in file["models"].as_object().expect("models") {
        for periods in entry["prices"].as_array().expect("prices").windows(2) {
            let (previous, period) = (&periods[0], &periods[1]);
            let from = period_from(period).expect("only the first period is undated");
            dated += 1;
            let before = from - Duration::days(1);
            for (date, expected) in [(before, previous), (from, period)] {
                let rates = table
                    .pricing_for_model_on(name, date)
                    .unwrap_or_else(|| panic!("{name} priced on {date}"));
                assert_eq!(
                    rates_tuple(rates),
                    period_rates(expected),
                    "{name} on {date}"
                );
            }

            let observed = model(name);
            assert_eq!(
                micro_usd("test", &observed, &usage, last_second(before)),
                period_micro_usd(previous),
                "{name} cost on {before}"
            );
            assert_eq!(
                micro_usd("test", &observed, &usage, midnight(from)),
                period_micro_usd(period),
                "{name} cost on {from}"
            );
            assert!(
                pricing_changes_between(name, before, from),
                "{name} {before}..{from}"
            );
            assert!(
                !pricing_changes_between(name, from, from),
                "{name} a single day is not a span"
            );
        }

        if let Some(fast_prices) = entry["fast"]["prices"].as_array() {
            for periods in fast_prices.windows(2) {
                let (previous, period) = (&periods[0], &periods[1]);
                let from = period_from(period).expect("only the first period is undated");
                dated += 1;
                let before = from - Duration::days(1);
                let fast = with_speed(name, "fast");
                assert_eq!(
                    micro_usd("test", &fast, &usage, last_second(before)),
                    period_micro_usd(previous),
                    "{name} fast cost on {before}"
                );
                assert_eq!(
                    micro_usd("test", &fast, &usage, midnight(from)),
                    period_micro_usd(period),
                    "{name} fast cost on {from}"
                );
            }
        }
    }

    for (name, periods) in file["equivalents"].as_object().expect("equivalents") {
        for period in periods.as_array().expect("equivalent periods") {
            let Some(from) = period_from(period) else {
                continue;
            };
            dated += 1;
            let before = from - Duration::days(1);
            let target = period["model"].as_str().expect("equivalent target");
            let previous_target = periods
                .as_array()
                .expect("equivalent periods")
                .iter()
                .rev()
                .find(|candidate| period_from(candidate).is_none_or(|start| start <= before))
                .and_then(|candidate| candidate["model"].as_str())
                .expect("previous equivalent target");
            assert_eq!(
                table.pricing_for_model_on(name, before),
                table.pricing_for_model_on(previous_target, before),
                "{name} on {before} prices as {previous_target}"
            );
            assert_eq!(
                table.pricing_for_model_on(name, from),
                table.pricing_for_model_on(target, from),
                "{name} on {from} prices as {target}"
            );
            // Rates can match across a repoint; the model that supplies them cannot.
            for (date, expected) in [(before, previous_target), (from, target)] {
                let (priced_as, _) = table
                    .priced_entry(name, date)
                    .unwrap_or_else(|| panic!("{name} priced on {date}"));
                assert_eq!(priced_as, expected, "{name} on {date}");
            }
            assert!(pricing_changes_between(name, before, from), "{name}");
        }
    }

    assert!(
        dated >= 8,
        "the embedded file has dated changes; found {dated}"
    );
}

/// Gemini introductory prices that existing catalog-day tests never leave. Only
/// periods that have started belong here: a future one can still be corrected.
#[test]
fn gemini_dated_changes_price_the_day_before_and_the_day_of() {
    let usage = million_of_each();
    // input + cache write + cache read + output, 1M of each.
    for (name, before_day, on_day, before_micro, on_micro) in [
        // Carbon and Argon: introductory 2 + 2 + 0.10 + 10, then 4 + 4 + 0.20 + 20.
        (
            "gemini-4-carbon",
            day(2026, 11, 30),
            day(2026, 12, 1),
            14_100_000,
            28_200_000,
        ),
        (
            "gemini-4-argon",
            day(2026, 11, 30),
            day(2026, 12, 1),
            14_100_000,
            28_200_000,
        ),
        // 3.8 Flash: introductory 0.75 + 0.75 + 0.075 + 3.75, then double.
        (
            "gemini-3.8-flash",
            day(2026, 12, 31),
            day(2027, 1, 1),
            5_325_000,
            10_650_000,
        ),
    ] {
        let observed = model(name);
        assert_eq!(
            micro_usd("antigravity", &observed, &usage, last_second(before_day)),
            Some(before_micro),
            "{name} on {before_day}"
        );
        assert_eq!(
            micro_usd("antigravity", &observed, &usage, midnight(on_day)),
            Some(on_micro),
            "{name} on {on_day}"
        );
        assert!(pricing_changes_between(name, before_day, on_day), "{name}");
        assert!(
            !pricing_changes_between(name, before_day - Duration::days(1), before_day),
            "{name}"
        );
    }
}

/// A change to the cache-write rate alone is still a price change, and the day
/// after it is not another one.
#[test]
fn a_cache_write_only_change_prices_the_day_before_and_the_day_of() {
    let table = PricingTable::parse(
        &json!({
            "format": 1,
            "version": 1,
            "catalog": "test:2026-01-01",
            "models": {
                "model-a": {
                    "prices": [
                        { "from": null, "input": 3, "cache_write": 3, "cache_read": 0.15, "output": 15 },
                        { "from": "2026-03-12", "input": 3, "cache_write": 3.75, "cache_read": 0.15, "output": 15 }
                    ]
                }
            },
            "equivalents": {},
            "names": {},
            "patterns": [],
            "reversed": {}
        })
        .to_string(),
    )
    .expect("valid pricing file");
    let usage = million_of_each();
    let observed = model("model-a");
    let before = day(2026, 3, 11);
    let from = day(2026, 3, 12);
    let cost_at = |at: DateTime<Utc>| {
        table
            .estimate_cost_at("test", Some(&observed), &usage, &at)
            .estimated_api_equivalent_micro_usd
    };

    // input + cache write + cache read + output, 1M of each.
    assert_eq!(cost_at(last_second(before)), Some(21_150_000));
    assert_eq!(cost_at(midnight(from)), Some(21_900_000));
    assert!(table.pricing_changes_between("model-a", before, from));
    assert!(!table.pricing_changes_between("model-a", from, from + Duration::days(1)));
}

#[test]
fn haiku_5_5_long_context_starts_one_token_above_100k() {
    let observed = model("claude-haiku-5-5");
    let at = midnight(day(2026, 11, 18));
    // 100_000 stays short: 100k * $0.10/M = $0.01.
    assert_eq!(
        micro_usd("claude_code", &observed, &one_request(100_000, 0), at),
        Some(10_000)
    );
    // 100_001 is over `above`: 100_001 * $0.50/M, rounded.
    assert_eq!(
        micro_usd("claude_code", &observed, &one_request(100_001, 0), at),
        Some(50_001)
    );
}

#[test]
fn grok_4_5_and_build_long_context_start_at_200k_prompt_tokens() {
    let at = midnight(day(2026, 11, 18));
    for (name, short_micro, long_micro) in [
        // grok-4.5: 199_999 * $2 + 10k * $6, then 200_000 * $4 + 10k * $12.
        ("grok-4.5", 459_998, 920_000),
        // grok-build-0.1: 199_999 * $1 + 10k * $2, then 200_000 * $2 + 10k * $4.
        ("grok-build-0.1", 219_999, 440_000),
    ] {
        let observed = model(name);
        assert_eq!(
            micro_usd("grok_build", &observed, &one_request(199_999, 10_000), at),
            Some(short_micro),
            "{name} just below"
        );
        assert_eq!(
            micro_usd("grok_build", &observed, &one_request(200_000, 10_000), at),
            Some(long_micro),
            "{name} at threshold"
        );
    }
}

#[test]
fn gpt_5_5_fast_max_prompt_drops_to_standard_one_token_over_272k() {
    let at = midnight(day(2026, 11, 18));
    let fast = with_speed("gpt-5.5", "fast");
    let standard = model("gpt-5.5");
    // At 272k the request stays fast: 272k * $12.50 + 10k * $75.
    let at_limit = one_request(272_000, 10_000);
    assert_eq!(micro_usd("codex", &fast, &at_limit, at), Some(4_150_000));
    assert_eq!(
        estimate_cost_at("codex", Some(&fast), &at_limit, &at)
            .pricing_source
            .as_deref(),
        Some("codex_api_pricing:gpt-5.5:fast")
    );
    // One token over: fast mode does not cover it, and the standard long-
    // context tier applies. 272_001 * $10 + 10k * $45.
    let over = one_request(272_001, 10_000);
    let over_fast = estimate_cost_at("codex", Some(&fast), &over, &at);
    let over_standard = estimate_cost_at("codex", Some(&standard), &over, &at);
    assert_eq!(
        over_fast.estimated_api_equivalent_micro_usd,
        over_standard.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        over_fast.estimated_api_equivalent_micro_usd,
        Some(3_170_010)
    );
    assert_eq!(
        over_fast.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.5")
    );
}

#[test]
fn claude_cache_writes_split_one_hour_five_minute_and_unclassified() {
    // Sonnet 4.6: 5-minute writes $3.75/M, 1-hour writes 2x input = $6/M.
    // 200k 1h + 300k 5m + 500k unclassified = 200k * $6 + 800k * $3.75.
    let usage = UsageCounts {
        cache_creation_tokens: Some(1_000_000),
        cache_creation_1h_tokens: Some(200_000),
        cache_creation_5m_tokens: Some(300_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_at(
        "claude_code",
        Some(&model("claude-sonnet-4-6")),
        &usage,
        &midnight(day(2026, 11, 18)),
    );
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(4_200_000));
}

#[test]
fn claude_cache_write_lifetimes_are_capped_at_the_total() {
    let at = midnight(day(2026, 11, 18));
    let observed = model("claude-sonnet-4-6");
    // 1h is capped at the total; 5m then takes only what remains.
    let split = UsageCounts {
        cache_creation_tokens: Some(100_000),
        cache_creation_1h_tokens: Some(80_000),
        cache_creation_5m_tokens: Some(80_000),
        ..UsageCounts::default()
    };
    // 80k * $6 + 20k * $3.75.
    assert_eq!(
        micro_usd("claude_code", &observed, &split, at),
        Some(555_000)
    );
    // A 1h count above the total cannot bill more than the total.
    let over = UsageCounts {
        cache_creation_tokens: Some(100_000),
        cache_creation_1h_tokens: Some(150_000),
        ..UsageCounts::default()
    };
    // 100k * $6.
    assert_eq!(
        micro_usd("claude_code", &observed, &over, at),
        Some(600_000)
    );
}

#[test]
fn non_claude_cache_writes_ignore_the_lifetime_split() {
    // GPT-5 bills every cache write at $1.25/M, even when 1h/5m fields are set.
    let usage = UsageCounts {
        cache_creation_tokens: Some(1_000_000),
        cache_creation_1h_tokens: Some(1_000_000),
        cache_creation_5m_tokens: Some(0),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_at(
        "codex",
        Some(&model("gpt-5")),
        &usage,
        &midnight(day(2026, 11, 18)),
    );
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(1_250_000));
}

#[test]
fn fast_speed_is_trimmed_and_case_insensitive() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let at = midnight(day(2026, 11, 18));
    let standard = micro_usd("claude_code", &model("claude-opus-5"), &usage, at);
    assert_eq!(standard, Some(5_000_000));
    for speed in ["fast", "FAST", " Fast ", "fAsT"] {
        assert_eq!(
            micro_usd(
                "claude_code",
                &with_speed("claude-opus-5", speed),
                &usage,
                at
            ),
            Some(10_000_000),
            "{speed:?}"
        );
        assert_eq!(
            estimate_cost_at(
                "claude_code",
                Some(&with_speed("claude-opus-5", speed)),
                &usage,
                &at
            )
            .pricing_source
            .as_deref(),
            Some("claude_code_api_pricing:claude-opus-5:fast"),
            "{speed:?}"
        );
    }
}

#[test]
fn a_fast_suffix_without_a_speed_field_uses_fast_rates() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let at = midnight(day(2026, 11, 18));
    // `gpt-5.6-fast` normalizes to Sol; the observed suffix still selects fast.
    let cost = estimate_cost_at("codex", Some(&model("gpt-5.6-fast")), &usage, &at);
    let standard = micro_usd("codex", &model("gpt-5.6-sol"), &usage, at).expect("standard");
    assert_eq!(
        cost.estimated_api_equivalent_micro_usd,
        Some(standard.saturating_mul(2))
    );
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5.6-sol:fast")
    );
}

#[test]
fn fast_mode_on_a_model_without_fast_rates_stays_standard() {
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        cache_read_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let at = midnight(day(2026, 11, 18));
    let standard = estimate_cost_at(
        "claude_code",
        Some(&model("claude-sonnet-5-5")),
        &usage,
        &at,
    );
    let fast = estimate_cost_at(
        "claude_code",
        Some(&with_speed("claude-sonnet-5-5", "fast")),
        &usage,
        &at,
    );
    assert_eq!(
        fast.estimated_api_equivalent_micro_usd,
        standard.estimated_api_equivalent_micro_usd
    );
    assert_eq!(
        fast.pricing_source.as_deref(),
        Some("claude_code_api_pricing:claude-sonnet-5-5")
    );
    assert!(!fast
        .pricing_source
        .as_deref()
        .is_some_and(|source| source.ends_with(":fast")));
}

#[test]
fn an_unknown_observed_name_falls_through_to_the_provider_model_id() {
    let observed = ModelInfo {
        name: Some("not-a-real-model".to_string()),
        normalized_name: Some("not-a-real-model".to_string()),
        provider_model_id: Some("gpt-5".to_string()),
        speed: None,
        reasoning_level: None,
        reasoning_level_raw: None,
    };
    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_at(
        "codex",
        Some(&observed),
        &usage,
        &midnight(day(2026, 11, 18)),
    );
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(1_250_000));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("codex_api_pricing:gpt-5")
    );
}

/// A model with no price of its own must not borrow a sibling's. The prices
/// come out of a copy of the file, so this holds after one of them is priced.
#[test]
fn unknown_and_unpriced_models_return_unknown_cost() {
    let unpriced = [
        "unknown-model",
        "gemini-3.1-pro",
        "gemini-3.8-flash-lite",
        "gemini-3.8-flash-tts",
        "gemini-3.8-flash-lite-tts",
        "gpt-6-cyber",
        "gemini-3-flash-a",
    ];
    let mut file: Value =
        serde_json::from_str(embedded_pricing_text()).expect("embedded pricing.json is JSON");
    file["models"]
        .as_object_mut()
        .expect("models")
        .retain(|name, _| !unpriced.contains(&name.as_str()));
    file["equivalents"]
        .as_object_mut()
        .expect("equivalents")
        .retain(|name, periods| {
            !unpriced.contains(&name.as_str())
                && !periods.as_array().expect("periods").iter().any(|period| {
                    unpriced.contains(&period["model"].as_str().expect("equivalent target"))
                })
        });
    let table = PricingTable::parse(&file.to_string()).expect("valid pricing file");

    let usage = million_of_each();
    let at = midnight(day(2026, 11, 18));
    for name in unpriced {
        let cost = table.estimate_cost_at("test", Some(&model(name)), &usage, &at);
        assert_eq!(cost.estimated_api_equivalent_usd, None, "{name}");
        assert_eq!(cost.estimated_api_equivalent_micro_usd, None, "{name}");
        assert_eq!(cost.pricing_source.as_deref(), Some("unknown"), "{name}");
        assert_eq!(cost.confidence, Confidence::Low, "{name}");
        assert_eq!(
            table.pricing_for_model_on(name, day(2026, 11, 18)),
            None,
            "{name}"
        );
    }
}

#[test]
fn reversed_cursor_claude_names_drop_the_suffix_after_the_family() {
    assert_eq!(
        normalize_model_name("claude-4.5-sonnet-thinking"),
        "claude-sonnet-4-5"
    );
    assert_eq!(
        normalize_model_name("claude-5-opus-thinking"),
        "claude-opus-5"
    );
    assert_eq!(
        normalize_qualified_model_name("cursor/claude-4.5-sonnet-thinking"),
        "claude-sonnet-4-5"
    );

    let usage = UsageCounts {
        input_tokens: Some(1_000_000),
        output_tokens: Some(1_000_000),
        ..UsageCounts::default()
    };
    let cost = estimate_cost_at(
        "cursor",
        Some(&model("claude-4.5-sonnet-thinking")),
        &usage,
        &midnight(day(2026, 11, 18)),
    );
    // Same as the canonical name: 3.00 input + 15.00 output.
    assert_eq!(cost.estimated_api_equivalent_micro_usd, Some(18_000_000));
    assert_eq!(
        cost.pricing_source.as_deref(),
        Some("cursor_api_pricing:claude-sonnet-4-5")
    );
}
