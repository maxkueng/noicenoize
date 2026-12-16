//! Named sounds: the built-in ones, and the shape of those the user saves.

use noicenoize_dsp::Params;
use serde::{Deserialize, Serialize};

/// The preset that [`Params::default`] describes.
pub const DEFAULT_NAME: &str = "Super Deep Red";

#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub struct Preset {
    pub name: String,
    pub params: Params,
}

pub fn builtin() -> Vec<Preset> {
    let d = Params::default();
    let flat = Params {
        hp_on: false,
        lp_on: false,
        ..d
    };
    let p = |name: &str, params: Params| Preset {
        name: name.into(),
        params,
    };
    vec![
        p("White", Params { color: 0.0, ..flat }),
        p("Pink", Params { color: 1.0, ..flat }),
        p(
            "Brown",
            Params {
                color: 2.0,
                hp_on: true,
                hp_hz: 15.0,
                ..flat
            },
        ),
        p(
            "Deep Red",
            Params {
                color: 2.0,
                lp_on: true,
                lp_hz: 350.0,
                lp_order: 2,
                ..d
            },
        ),
        p(DEFAULT_NAME, d),
        p(
            "Deep Red (YT 6h)",
            Params {
                color: 2.0,
                color_floor_hz: 28.0,
                hp_on: false,
                lp_on: true,
                lp_hz: 600.0,
                lp_order: 2,
                ..d
            },
        ),
        p(
            "Black",
            Params {
                color: 3.0,
                color_floor_hz: 20.0,
                lp_hz: 90.0,
                lp_order: 8,
                hp_hz: 22.0,
                hp_order: 4,
                ..d
            },
        ),
        p(
            "Blue",
            Params {
                color: -1.0,
                ..flat
            },
        ),
        p(
            "Violet",
            Params {
                color: -2.0,
                ..flat
            },
        ),
        p(
            "Grey-ish",
            Params {
                color: 1.0,
                low_shelf_db: 8.0,
                low_shelf_hz: 150.0,
                mid_db: -6.0,
                mid_hz: 3200.0,
                mid_q: 0.6,
                high_shelf_db: 4.0,
                high_shelf_hz: 9000.0,
                ..flat
            },
        ),
        p(
            "Ocean",
            Params {
                color: 1.7,
                lp_on: true,
                lp_hz: 900.0,
                lp_order: 2,
                waves_depth: 0.85,
                waves_period_s: 10.0,
                ..d
            },
        ),
        p(
            "Rain",
            Params {
                color: 0.8,
                hp_on: true,
                hp_hz: 150.0,
                hp_order: 2,
                lp_on: true,
                lp_hz: 9000.0,
                lp_order: 2,
                crackle_density: 600.0,
                crackle_level: 0.25,
                ..d
            },
        ),
        p(
            "Cabin",
            Params {
                color: 1.6,
                lp_on: true,
                lp_hz: 1400.0,
                lp_order: 2,
                low_shelf_db: 4.0,
                mid_db: 3.0,
                mid_hz: 420.0,
                mid_q: 1.2,
                drift_octaves: 0.15,
                drift_rate_hz: 0.05,
                ..d
            },
        ),
        p(
            "Fan",
            Params {
                color: 1.3,
                lp_on: true,
                lp_hz: 3000.0,
                lp_order: 1,
                mid_db: 6.0,
                mid_hz: 170.0,
                mid_q: 3.0,
                drift_octaves: 0.1,
                drift_rate_hz: 0.3,
                ..d
            },
        ),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_params_are_a_builtin() {
        let presets = builtin();
        let default = presets.iter().find(|p| p.name == DEFAULT_NAME).unwrap();
        assert!(default.params == Params::default());
    }
}
