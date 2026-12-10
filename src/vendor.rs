use crate::model::CategoryScores;
use serde::Deserialize;

#[derive(Deserialize)]
pub struct VendorProfile {
    pub name: String,
    pub weights: CategoryScores,
    pub gates: Vec<String>,
}

pub fn workday() -> VendorProfile {
    serde_json::from_str(include_str!("../data/workday.json"))
        .expect("bundled Workday Vendor Profile")
}
