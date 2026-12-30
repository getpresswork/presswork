//! The prices of the API, as of 2026-12-30.

use crate::table::MAX_ANSWER_TOKENS;

/// The largest number of tokens that the model takes for one picture.
const PICTURE_TOKENS: i64 = 4_784;
/// The instructions and the form of the answer.
const INSTRUCTION_TOKENS: i64 = 2_000;
const BILLIONTHS_PER_CENT: i64 = 10_000_000;

/// The price of one token, in billionths of a US dollar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Price {
    input: i64,
    output: i64,
}

impl Price {
    const HAIKU: Self = Self {
        input: 100,
        output: 500,
    };
    const SONNET: Self = Self {
        input: 2_000,
        output: 10_000,
    };
    const OPUS: Self = Self {
        input: 4_000,
        output: 20_000,
    };
    pub(crate) const EARLIER_OPUS: Self = Self {
        input: 5_000,
        output: 25_000,
    };
    const HIGHEST: Self = Self {
        input: 10_000,
        output: 50_000,
    };

    /// A model without a known price has the highest one, so that the limit holds.
    pub(crate) fn of_model(model: &str) -> Self {
        let is = |name: &str| model.starts_with(name);
        if is("claude-haiku-5-5") {
            Self::HAIKU
        } else if is("claude-sonnet-5") {
            Self::SONNET
        } else if is("claude-opus-5-5") || is("claude-opus-5-6") {
            Self::OPUS
        } else if is("claude-opus-4-8") || is("claude-opus-5") {
            Self::EARLIER_OPUS
        } else {
            Self::HIGHEST
        }
    }

    pub(crate) fn cost(self, input: i64, output: i64) -> i64 {
        self.input
            .saturating_mul(input)
            .saturating_add(self.output.saturating_mul(output))
    }
}

/// The most that one table can cost, in billionths of a US dollar. A text has no more tokens
/// than bytes.
pub(crate) fn highest_cost(price: Price, text: &str) -> i64 {
    let text = i64::try_from(text.len()).unwrap_or(i64::MAX);
    let input = (PICTURE_TOKENS + INSTRUCTION_TOKENS).saturating_add(text);
    price.cost(input, i64::from(MAX_ANSWER_TOKENS))
}

/// The limit of a month in billionths of a US dollar.
#[must_use]
pub fn monthly_limit(cents: u32) -> i64 {
    i64::from(cents) * BILLIONTHS_PER_CENT
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_table_costs_what_its_tokens_cost() {
        assert_eq!(
            Price::of_model("claude-haiku-5-5").cost(3_000, 1_000),
            800_000
        );
        assert_eq!(
            Price::of_model("claude-opus-5-6").cost(3_000, 1_000),
            32_000_000
        );
        assert_eq!(monthly_limit(3), 30_000_000);
    }

    #[test]
    fn a_model_without_a_known_price_costs_the_most() {
        assert_eq!(Price::of_model("claude-new-9"), Price::HIGHEST);
        assert_eq!(Price::of_model("claude-opus-4-8"), Price::EARLIER_OPUS);
        assert_eq!(Price::HIGHEST.cost(i64::MAX, 2), i64::MAX);
    }

    #[test]
    fn the_highest_cost_grows_with_the_text_and_the_price() {
        let short = highest_cost(Price::HAIKU, "Paper");

        assert!(short < highest_cost(Price::HAIKU, "Paper weights"));
        assert!(short < monthly_limit(1), "{short}");
        assert!(highest_cost(Price::EARLIER_OPUS, "Paper") > 20 * short);
    }
}
