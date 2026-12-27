//! What a world is like when it begins.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Start {
    /// The first cells.
    Origins,
    /// Nothing at all.
    Blank,
    /// Ready-made life.
    Classic,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Settings {
    pub seed: u64,
    pub start: Start,
    pub water: f64,
    pub tide: f64,
    pub vents: f64,
    pub blooms: f64,
    pub light: f64,
    pub seasons: f64,
    pub nights: f64,
    pub mutation: f64,
    pub width: f64,
    pub height: f64,
    pub wrap: bool,
}
