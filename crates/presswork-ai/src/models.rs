use presswork_api::TableReader;

use crate::price::Price;

const QUICK: &str = "claude-haiku-5-5";
const CAREFUL: &str = "claude-opus-5-6";
/// The models that can give a request that they refuse to a different model.
const WITH_FALLBACK: [&str; 4] = [
    "claude-opus-5",
    "claude-sonnet-5-5",
    "claude-sonnet-5-6",
    "claude-fable-5",
];

/// The names of the models that read a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Models {
    pub quick: String,
    pub careful: String,
}

impl Default for Models {
    fn default() -> Self {
        Self {
            quick: QUICK.to_owned(),
            careful: CAREFUL.to_owned(),
        }
    }
}

impl Models {
    pub(crate) fn of(&self, reader: TableReader) -> &str {
        match reader {
            TableReader::Quick => &self.quick,
            TableReader::Careful => &self.careful,
        }
    }
}

pub(crate) fn has_fallback(model: &str) -> bool {
    WITH_FALLBACK.iter().any(|name| model.starts_with(name))
}

/// The highest price of a model and of the model that can answer in its place.
pub(crate) fn highest_price(model: &str) -> Price {
    let price = Price::of_model(model);
    if has_fallback(model) {
        price.max(Price::EARLIER_OPUS)
    } else {
        price
    }
}

/// The family of a model, as people name it.
pub(crate) fn name(model: &str) -> String {
    let family = model
        .split('-')
        .find(|part| *part != "claude" && part.chars().all(char::is_alphabetic))
        .unwrap_or(model);
    let mut letters = family.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_has_the_name_of_its_family() {
        assert_eq!(name(CAREFUL), "Opus");
        assert_eq!(name(QUICK), "Haiku");
        assert_eq!(name("claude-3-7-sonnet"), "Sonnet");
        assert_eq!(name(""), "");
    }

    #[test]
    fn a_model_with_a_fallback_can_cost_as_much_as_the_fallback() {
        assert_eq!(highest_price(CAREFUL), Price::EARLIER_OPUS);
        assert_eq!(highest_price("claude-sonnet-5-6"), Price::EARLIER_OPUS);
        assert_eq!(highest_price(QUICK), Price::of_model(QUICK));
        assert_eq!(
            highest_price("claude-new-9"),
            Price::of_model("claude-new-9")
        );
    }
}
