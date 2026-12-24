//! `I2C-18` I2C bus segment without its own pull-ups

use super::{MAX_INTERNAL_PULL_UP, held_inside, lines, names};
use crate::meta::*;
use crate::{Ctx, Finding};

pub struct I2c18;

static META: CheckMeta = CheckMeta {
    id: "I2C-18",
    category: "I2C",
    severity: Severity::Error,
    tier: Tier::Easy,
    scope: Scope::Board,
    needs: &[Need::Graph, Need::PartClasses],
    overlaps: &["I2C-1"],
    params: &[MAX_INTERNAL_PULL_UP],
};

impl Check for I2c18 {
    fn meta(&self) -> &'static CheckMeta {
        &META
    }

    /// A direct segment of a logical bus split by translators, buffers, isolators or discrete translators that has
    /// no pull-up pair of its own, fitted or inside a part ([`held_inside`]). Muxes are not recognised yet.
    fn run(&self, cx: &Ctx) -> Vec<Finding> {
        let i2c = cx.i2c();
        let max = cx.param(&META, MAX_INTERNAL_PULL_UP.name);
        let mut out = Vec::new();
        for logical in &i2c.same_bus_segments {
            let Some(first) = logical.first() else {
                continue;
            };
            let segments = i2c.segments_of_logical_bus(*first);
            if segments.len() < 2 {
                continue;
            }
            for s in &segments {
                if !i2c.pull_ups(s).is_empty() || held_inside(cx, s, max) {
                    continue;
                }
                let others: Vec<&str> = segments
                    .iter()
                    .filter(|o| *o != s)
                    .flat_map(|o| o.iter().map(|i| i2c.buses[*i].name.as_str()))
                    .collect();
                out.push(
                    cx.finding(&META)
                        .nets(s.iter().flat_map(|i| lines(&i2c.buses[*i])))
                        .message(format!(
                            "I2C bus {} has no pull-ups of its own: the translator, buffer or isolator to {} does not pass the other side's",
                            names(cx, s),
                            others.join(", ")
                        ))
                        .fix("a pull-up pair per segment, to that segment's rail")
                        .build(),
                );
            }
        }
        out
    }
}

inventory::submit!(Registered(&I2c18));

#[cfg(test)]
mod tests {
    #[test]
    fn segments_without_pull_ups() {
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_discrete_translator");
        assert_eq!(found, ["I2C-18:net /SCL_1V8|net /SDA_1V8"], "{found:?}");
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_isolated_segment");
        assert_eq!(found, ["I2C-18:net /SCL_ISO|net /SDA_ISO"], "{found:?}");
    }

    /// U1 is a TPD12S016, which pulls up the DDC lines of both sides (SLLSE96F p. 15 and 16); U4 is a translator
    /// that nothing is known of, with pull-ups on one side
    #[test]
    fn pulled_up_by_the_translator() {
        let found = crate::testing::fingerprints(&super::I2c18, "i2c-18_internal_pull_ups");
        assert_eq!(found, ["I2C-18:net /SCL_T|net /SDA_T"], "{found:?}");
    }

    /// Part data gives U2 pull-ups of 50 kΩ and U6 pull-ups of 5 kΩ. The MCU U4 has 5 kΩ too, but firmware sets a
    /// controller's pull-ups, so they do not count
    #[test]
    fn weak_and_controller_pull_ups_do_not_count() {
        let schematic = "i2c-18_weak_internal_pull_ups";
        let mut opts = crate::testing::with_project(schematic);
        let part = |name: &str, ohms: &str| {
            format!(
                r#"
[[part]]
name = "{name}"
match = ["{name}"]

[[part.pin]]
names = ["SCL", "SDA"]
pull = {{ side = "up", ohms = {{ typ = {ohms}, doc = "DS1 p. 5" }}, doc = "DS1 p. 5" }}
doc = "DS1 p. 5"
"#
            )
        };
        let text = format!(
            "[docs]\nDS1 = \"Example Semiconductor, DS1 Rev. 1, May 2024\"\n{}{}{}",
            part("EXDEV50", "50e3"),
            part("EXMCU5", "5e3"),
            part("EXDEV5", "5e3")
        );
        opts.config
            .part_files
            .insert("parts/example.toml".to_owned(), text);
        let found = crate::testing::fingerprints_with(&super::I2c18, schematic, &opts);
        assert_eq!(
            found,
            [
                "I2C-18:net /SCL_B|net /SDA_B",
                "I2C-18:net /SCL_D|net /SDA_D"
            ],
            "{found:?}"
        );
    }
}
