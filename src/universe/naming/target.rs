use std::collections::BTreeSet;

use cel_core::{MapActivation, Value};

use super::schema::NameObjectKind;
use crate::universe::model::{BodyKind, BodyRecord};
/// Immutable, typed input exposed to CEL name-list conditions.
///
/// Numeric fields that are unavailable on a target have a corresponding `target_has_*`
/// variable and evaluate as `0.0`; conditions should check the presence variable before using
/// that numeric field.
#[derive(Clone, Debug, PartialEq)]
pub struct NameTarget {
    pub object_kind: NameObjectKind,
    pub body_kind: Option<BodyKind>,
    pub mass_kg: Option<f64>,
    pub radius_m: Option<f64>,
    pub luminosity_w: Option<f64>,
    pub orbit_semi_major_axis_m: Option<f64>,
    pub orbit_eccentricity: Option<f64>,
}

impl NameTarget {
    pub fn system() -> Self {
        Self {
            object_kind: NameObjectKind::System,
            body_kind: None,
            mass_kg: None,
            radius_m: None,
            luminosity_w: None,
            orbit_semi_major_axis_m: None,
            orbit_eccentricity: None,
        }
    }

    pub fn body_kind(kind: BodyKind) -> Self {
        Self {
            object_kind: NameObjectKind::Body,
            body_kind: Some(kind),
            mass_kg: None,
            radius_m: None,
            luminosity_w: None,
            orbit_semi_major_axis_m: None,
            orbit_eccentricity: None,
        }
    }

    pub fn from_body(body: &BodyRecord) -> Self {
        Self {
            object_kind: NameObjectKind::Body,
            body_kind: Some(body.kind),
            mass_kg: Some(body.mass_kg),
            radius_m: Some(body.radius_m),
            luminosity_w: body.luminosity_w,
            orbit_semi_major_axis_m: body.orbit.map(|orbit| orbit.semi_major_axis_m),
            orbit_eccentricity: body.orbit.map(|orbit| orbit.eccentricity),
        }
    }

    pub(super) fn activation(
        &self,
        used_entry_ids: &BTreeSet<String>,
    ) -> Result<MapActivation, String> {
        self.validate()?;
        let mut activation = MapActivation::new();
        activation.insert("target_object_kind", self.object_kind.as_str());
        activation.insert(
            "target_body_kind",
            self.body_kind.map_or("", BodyKind::as_str),
        );
        insert_optional(
            &mut activation,
            "target_has_mass_kg",
            "target_mass_kg",
            self.mass_kg,
        );
        insert_optional(
            &mut activation,
            "target_has_radius_m",
            "target_radius_m",
            self.radius_m,
        );
        insert_optional(
            &mut activation,
            "target_has_luminosity_w",
            "target_luminosity_w",
            self.luminosity_w,
        );
        insert_optional(
            &mut activation,
            "target_has_orbit",
            "target_orbit_semi_major_axis_m",
            self.orbit_semi_major_axis_m,
        );
        insert_optional(
            &mut activation,
            "target_has_orbit",
            "target_orbit_eccentricity",
            self.orbit_eccentricity,
        );
        let used_entry_ids = used_entry_ids
            .iter()
            .map(|entry_id| Value::from(entry_id.as_str()))
            .collect::<Vec<_>>();
        activation.insert("used_entry_ids", used_entry_ids);
        Ok(activation)
    }

    fn validate(&self) -> Result<(), String> {
        if (self.object_kind == NameObjectKind::Body) != self.body_kind.is_some() {
            return Err("body_kind must be present for bodies and absent for systems".to_owned());
        }
        if self.orbit_semi_major_axis_m.is_some() != self.orbit_eccentricity.is_some() {
            return Err(
                "orbit semi-major axis and eccentricity must be present together".to_owned(),
            );
        }
        for (field, value) in [
            ("mass_kg", self.mass_kg),
            ("radius_m", self.radius_m),
            ("luminosity_w", self.luminosity_w),
            ("orbit_semi_major_axis_m", self.orbit_semi_major_axis_m),
            ("orbit_eccentricity", self.orbit_eccentricity),
        ] {
            if value.is_some_and(|number| !number.is_finite()) {
                return Err(format!("target field {field} must be finite"));
            }
        }
        for (field, value) in [
            ("mass_kg", self.mass_kg),
            ("radius_m", self.radius_m),
            ("luminosity_w", self.luminosity_w),
            ("orbit_semi_major_axis_m", self.orbit_semi_major_axis_m),
        ] {
            if value.is_some_and(|number| number <= 0.0) {
                return Err(format!("target field {field} must be positive"));
            }
        }
        if self
            .orbit_eccentricity
            .is_some_and(|eccentricity| !(0.0..1.0).contains(&eccentricity))
        {
            return Err("target field orbit_eccentricity must be in [0, 1)".to_owned());
        }
        Ok(())
    }
}

fn insert_optional(
    activation: &mut MapActivation,
    presence_name: &'static str,
    value_name: &'static str,
    value: Option<f64>,
) {
    activation.insert(presence_name, value.is_some());
    activation.insert(value_name, value.unwrap_or(0.0));
}
