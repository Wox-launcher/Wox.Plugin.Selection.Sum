use wox_plugin::{
    export_wox_plugin, Context, CopyParams, InitParams, PluginResult, Query, QueryResponse,
    QueryResult, QueryType, ShowToastMsgOption, WoxApi, WoxImage, WoxPlugin,
};

const COPY_ICON_SVG: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24" viewBox="0 0 24 24" fill="none" stroke="var(--wox-theme-icon-color)" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"><rect x="9" y="9" width="13" height="13" rx="2" ry="2"/><path d="M5 15H4a2 2 0 0 1-2-2V4a2 2 0 0 1 2-2h9a2 2 0 0 1 2 2v1"/></svg>"#;

#[derive(Debug, Clone, PartialEq)]
struct ParsedNumbers {
    count: usize,
    sum: f64,
}

/// Parses selected text split by common delimiters into a numeric sum.
/// Requires at least two finite numbers so single numbers or prose do not trigger noise.
fn parse_selection_numbers(text: &str) -> Option<ParsedNumbers> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }

    for splitter in ['\n', '\t', ',', ' '] {
        let tokens: Vec<&str> = trimmed
            .split(splitter)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .collect();
        if tokens.len() < 2 {
            continue;
        }
        let mut sum = 0.0f64;
        let mut all_valid = true;
        for token in &tokens {
            match token.parse::<f64>() {
                Ok(n) if n.is_finite() => sum += n,
                _ => {
                    all_valid = false;
                    break;
                }
            }
        }
        if all_valid {
            return Some(ParsedNumbers {
                count: tokens.len(),
                sum,
            });
        }
    }

    None
}

/// Formats a floating-point sum cleanly without IEEE-754 representation artifacts.
fn format_sum(value: f64) -> String {
    let normalized = if value.abs() < 1e-12 { 0.0 } else { value };
    if normalized.fract().abs() < 1e-12 && normalized.abs() < 1e15 {
        return format!("{}", normalized.round() as i64);
    }
    let rounded = format!("{normalized:.10}");
    rounded
        .trim_end_matches('0')
        .trim_end_matches('.')
        .to_string()
}

fn translate_or(ctx: &Context, api: &WoxApi, key: &str, fallback: &str) -> String {
    let translated = api.get_translation(ctx, key);
    if translated.is_empty() || translated == key {
        fallback.to_string()
    } else {
        translated
    }
}

#[derive(Default)]
pub struct SelectionSumPlugin;

impl WoxPlugin for SelectionSumPlugin {
    fn init(&mut self, _ctx: &Context, _api: &WoxApi, _params: InitParams) -> PluginResult<()> {
        Ok(())
    }

    fn query(&mut self, ctx: &Context, api: &WoxApi, query: Query) -> PluginResult<QueryResponse> {
        if query.query_type != QueryType::Selection
            || !query.selection.selection_type.eq_ignore_ascii_case("text")
        {
            return Ok(QueryResponse::default());
        }

        let Some(parsed) = parse_selection_numbers(&query.selection.text) else {
            return Ok(QueryResponse::default());
        };

        let formatted = format_sum(parsed.sum);
        let subtitle = translate_or(ctx, api, "result_subtitle", "Sum of {count} selected numbers")
            .replace("{count}", &parsed.count.to_string());
        let toast_template = translate_or(ctx, api, "copied_toast", "Copied sum result: {sum}");
        let formatted_for_action = formatted.clone();

        let action = api
            .action(ctx, "i18n:action_copy", move |act_ctx, act_api, _| {
                act_api.copy(act_ctx, CopyParams::text(&formatted_for_action));
                let msg = toast_template.replace("{sum}", &formatted_for_action);
                let _ = act_api.show_toast_msg(act_ctx, ShowToastMsgOption::new(msg));
            })
            .with_icon(WoxImage::svg(COPY_ICON_SVG))
            .with_default(true);

        let result = QueryResult::new(formatted)
            .with_subtitle(subtitle)
            .with_icon(WoxImage::relative_path("images/app.png"))
            .with_actions(vec![action]);

        Ok(QueryResponse::from_results(vec![result]))
    }
}

export_wox_plugin!(SelectionSumPlugin);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_numbers_across_supported_delimiters() {
        assert_eq!(
            parse_selection_numbers("10 20 30"),
            Some(ParsedNumbers { count: 3, sum: 60.0 })
        );
        assert_eq!(
            parse_selection_numbers("1.5, 2.5, 3"),
            Some(ParsedNumbers { count: 3, sum: 7.0 })
        );
        assert_eq!(
            parse_selection_numbers("10\r\n20\r\n-5\r\n"),
            Some(ParsedNumbers { count: 3, sum: 25.0 })
        );
        assert_eq!(
            parse_selection_numbers("1\t2\t3\t4"),
            Some(ParsedNumbers { count: 4, sum: 10.0 })
        );
    }

    #[test]
    fn rejects_single_number_and_non_numeric_selections() {
        assert_eq!(parse_selection_numbers(""), None);
        assert_eq!(parse_selection_numbers("42"), None);
        assert_eq!(parse_selection_numbers("10 abc 20"), None);
        assert_eq!(parse_selection_numbers("NaN 10"), None);
        assert_eq!(parse_selection_numbers("inf 10"), None);
    }

    #[test]
    fn formats_sums_cleanly() {
        assert_eq!(format_sum(60.0), "60");
        assert_eq!(format_sum(0.1 + 0.2), "0.3");
        assert_eq!(format_sum(-12.345), "-12.345");
        assert_eq!(format_sum(-0.0), "0");
    }
}
