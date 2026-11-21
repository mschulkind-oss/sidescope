//! Ordered dashboard sections: parsing of the `layout` key and the pure
//! arrangement of built cards around the chart section.

use crate::{Card, ConfigIssue, PROVIDER_LABELS, base_target};

/// One entry of the dashboard order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Section {
    /// Every provider card not named individually.
    Providers,
    /// The card of one provider id, such as `anthropic`.
    Provider(String),
    Cpu,
    Ram,
    Network,
    Disk,
    Sensors,
    Weather,
    Air,
    /// All chart cards, contiguous.
    Charts,
}

const RESERVED: &[(&str, Section)] = &[
    ("providers", Section::Providers),
    ("cpu", Section::Cpu),
    ("ram", Section::Ram),
    ("network", Section::Network),
    ("disk", Section::Disk),
    ("sensors", Section::Sensors),
    ("weather", Section::Weather),
    ("air", Section::Air),
    ("charts", Section::Charts),
];

fn valid_ids() -> String {
    RESERVED
        .iter()
        .map(|(id, _)| *id)
        .chain(PROVIDER_LABELS.iter().map(|(id, _)| *id))
        .collect::<Vec<_>>()
        .join(", ")
}

/// Parses section ids; errors carry the key path `layout` or `layout[N]`.
pub fn parse_layout(ids: &[String]) -> Result<Vec<Section>, ConfigIssue> {
    if ids.is_empty() {
        return Err(ConfigIssue {
            key: Some("layout".to_string()),
            message: format!("layout must not be empty; valid ids: {}", valid_ids()),
        });
    }
    let mut sections: Vec<Section> = Vec::new();
    for (index, id) in ids.iter().enumerate() {
        let section = RESERVED
            .iter()
            .find(|(name, _)| name == id)
            .map(|(_, section)| section.clone())
            .or_else(|| {
                PROVIDER_LABELS
                    .iter()
                    .any(|(name, _)| name == id)
                    .then(|| Section::Provider(id.clone()))
            });
        let key = Some(format!("layout[{index}]"));
        let Some(section) = section else {
            return Err(ConfigIssue {
                key,
                message: format!("unknown layout id `{id}`; valid ids: {}", valid_ids()),
            });
        };
        if sections.contains(&section) {
            return Err(ConfigIssue {
                key,
                message: format!("duplicate layout id `{id}`"),
            });
        }
        sections.push(section);
    }
    Ok(sections)
}

/// Indices into the card slice shown before and after the chart section.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Arrangement {
    pub before: Vec<usize>,
    pub after: Vec<usize>,
    pub charts_visible: bool,
}

fn builtin(id: &str) -> Option<Section> {
    RESERVED
        .iter()
        .find(|(name, section)| *name == id && *section != Section::Providers)
        .map(|(_, section)| section.clone())
}

/// Arranges `cards`: `None` is the legacy order with charts after every card;
/// `Some` shows listed sections in order and hides the rest.
pub fn arrange(cards: &[Card], layout: Option<&[Section]>) -> Arrangement {
    let Some(layout) = layout else {
        return Arrangement {
            before: (0..cards.len()).collect(),
            after: Vec::new(),
            charts_visible: true,
        };
    };
    let named: Vec<&str> = layout
        .iter()
        .filter_map(|section| match section {
            Section::Provider(id) => Some(id.as_str()),
            _ => None,
        })
        .collect();
    let mut arrangement = Arrangement {
        before: Vec::new(),
        after: Vec::new(),
        charts_visible: false,
    };
    for section in layout {
        let indices: Vec<usize> = match section {
            Section::Charts => {
                arrangement.charts_visible = true;
                continue;
            }
            Section::Providers => cards
                .iter()
                .enumerate()
                .filter(|(_, card)| {
                    builtin(&card.id).is_none() && !named.contains(&base_target(&card.id))
                })
                .map(|(index, _)| index)
                .collect(),
            Section::Provider(id) => cards
                .iter()
                .enumerate()
                .filter(|(_, card)| builtin(&card.id).is_none() && base_target(&card.id) == id)
                .map(|(index, _)| index)
                .collect(),
            other => cards
                .iter()
                .enumerate()
                .filter(|(_, card)| builtin(&card.id).as_ref() == Some(other))
                .map(|(index, _)| index)
                .collect(),
        };
        let group = if arrangement.charts_visible {
            &mut arrangement.after
        } else {
            &mut arrangement.before
        };
        group.extend(indices);
    }
    arrangement
}
