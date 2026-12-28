use std::collections::{HashMap, HashSet};

use presswork_typst::Problem;

use crate::i18n::Localizer;
use crate::problems::profile_sentence;

/// Problems with the same sentence.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Group {
    pub(crate) sentence: String,
    /// The first problem of each page.
    pub(crate) places: Vec<usize>,
}

pub(crate) fn groups(found: &[(String, Problem)], localizer: &Localizer) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut known = HashMap::new();
    let mut seen = HashSet::new();
    for (index, (profile, problem)) in found.iter().enumerate() {
        let sentence = profile_sentence(profile, problem, localizer);
        // A problem without a page has no link, so it needs its own row.
        let Some(page) = problem.page else {
            groups.push(Group {
                sentence,
                places: vec![index],
            });
            continue;
        };
        let place = *known.entry(sentence.clone()).or_insert(groups.len());
        if !seen.insert((place, page)) {
            continue;
        }
        match groups.get_mut(place) {
            Some(group) => group.places.push(index),
            None => groups.push(Group {
                sentence,
                places: vec![index],
            }),
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use presswork_typst::ProblemKind;

    use super::*;

    fn image(page: Option<usize>, ppi: u32) -> (String, Problem) {
        let problem = Problem {
            page,
            page_name: page.map(|page| (page + 1).to_string()),
            kind: ProblemKind::LowResolution { ppi, minimum: 300 },
            source: None,
            area: None,
        };
        ("print".to_owned(), problem)
    }

    fn places(found: &[(String, Problem)]) -> Vec<Vec<usize>> {
        groups(found, &Localizer::english())
            .into_iter()
            .map(|group| group.places)
            .collect()
    }

    #[test]
    fn a_page_is_only_once_in_a_group() {
        let found = [
            image(Some(0), 120),
            image(Some(0), 120),
            image(Some(4), 120),
            image(Some(0), 96),
        ];

        assert_eq!(places(&found), [vec![0, 2], vec![3]]);
    }

    #[test]
    fn a_problem_without_a_page_has_its_own_row() {
        let found = [image(None, 120), image(Some(0), 120), image(None, 120)];

        assert_eq!(places(&found), [vec![0], vec![1], vec![2]]);
    }
}
