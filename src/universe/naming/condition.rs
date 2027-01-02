use std::fmt;

use cel_core::{CelType, Env, MapActivation, Program, Value};

const MAX_CONDITION_BYTES: usize = 2_048;

pub(super) struct ConditionCompiler {
    env: Env,
}

impl ConditionCompiler {
    pub(super) fn new() -> Self {
        Self {
            env: condition_env(),
        }
    }

    pub(super) fn compile(
        &self,
        source: &str,
        location: impl Into<String>,
    ) -> Result<CompiledCondition, String> {
        let location = location.into();
        if source.trim().is_empty() {
            return Err(format!("{location}: condition must not be empty"));
        }
        if source.len() > MAX_CONDITION_BYTES {
            return Err(format!(
                "{location}: condition exceeds the {MAX_CONDITION_BYTES}-byte limit"
            ));
        }

        let ast = self
            .env
            .compile(source)
            .map_err(|error| format!("{location}: condition compile failed: {error}"))?;
        if ast.result_type() != Some(&CelType::Bool) {
            return Err(format!("{location}: condition must evaluate to bool"));
        }
        let program = self
            .env
            .program(&ast)
            .map_err(|error| format!("{location}: condition program creation failed: {error}"))?;

        Ok(CompiledCondition {
            source: source.to_owned(),
            location,
            program,
        })
    }
}

fn condition_env() -> Env {
    Env::with_standard_library()
        .with_variable("target_object_kind", CelType::String)
        .with_variable("target_body_kind", CelType::String)
        .with_variable("target_has_mass_kg", CelType::Bool)
        .with_variable("target_mass_kg", CelType::Double)
        .with_variable("target_has_radius_m", CelType::Bool)
        .with_variable("target_radius_m", CelType::Double)
        .with_variable("target_has_luminosity_w", CelType::Bool)
        .with_variable("target_luminosity_w", CelType::Double)
        .with_variable("target_has_orbit", CelType::Bool)
        .with_variable("target_orbit_semi_major_axis_m", CelType::Double)
        .with_variable("target_orbit_eccentricity", CelType::Double)
        .with_variable("used_entry_ids", CelType::list(CelType::String))
}

pub(super) struct CompiledCondition {
    source: String,
    location: String,
    program: Program,
}

impl CompiledCondition {
    pub(super) fn evaluate(&self, activation: &MapActivation) -> Result<bool, NameConditionError> {
        match self.program.eval(activation) {
            Value::Bool(value) => Ok(value),
            Value::Error(error) => Err(NameConditionError {
                location: self.location.clone(),
                expression: self.source.clone(),
                message: error.to_string(),
            }),
            value => Err(NameConditionError {
                location: self.location.clone(),
                expression: self.source.clone(),
                message: format!("condition returned {value}, expected bool"),
            }),
        }
    }
}

impl fmt::Debug for CompiledCondition {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CompiledCondition")
            .field("source", &self.source)
            .field("location", &self.location)
            .finish_non_exhaustive()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameConditionError {
    pub location: String,
    pub expression: String,
    pub message: String,
}

impl fmt::Display for NameConditionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.expression.is_empty() {
            write!(formatter, "{}: {}", self.location, self.message)
        } else {
            write!(
                formatter,
                "{} condition `{}` failed: {}",
                self.location, self.expression, self.message
            )
        }
    }
}

impl std::error::Error for NameConditionError {}
