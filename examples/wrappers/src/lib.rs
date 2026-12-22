//! An application's wrapper types, as its request types hold them, written
//! through its own attributes (`wrappers-macros`, made with
//! `validator-utoipa-core`). The request types and what they publish are in
//! `tests/requests.rs`.

use serde::{Deserialize, Deserializer, Serialize};
use utoipa::openapi::schema::{ObjectBuilder, Type};
use utoipa::openapi::{RefOr, Schema};
use utoipa::{PartialSchema, ToSchema};
use validator::{Validate, ValidateRange, ValidationErrors};

pub use wrappers_macros::{validated_params, validated_schema};

/// An edit's field: absent leaves the stored value, `null` clears it, a value
/// replaces it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum Patch<T> {
    /// Absent: leave the stored value as it is.
    #[default]
    Ignore,
    /// `null`: clear it.
    Null,
    /// A value: replace it.
    Value(T),
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Patch<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Only read when the key is present; an absent key is `Default`.
        Ok(match Option::<T>::deserialize(deserializer)? {
            Some(value) => Patch::Value(value),
            None => Patch::Null,
        })
    }
}

/// What `#[validate(length(…))]` reads: a value's length; nothing sent, none.
impl<T: validator::ValidateLength<u64>> validator::ValidateLength<u64> for Patch<T> {
    fn length(&self) -> Option<u64> {
        match self {
            Patch::Value(value) => value.length(),
            Patch::Ignore | Patch::Null => None,
        }
    }
}

/// The value, or nothing; what a refusal of the field quotes back.
impl<T: Serialize> Serialize for Patch<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Patch::Value(value) => serializer.serialize_some(value),
            Patch::Ignore | Patch::Null => serializer.serialize_none(),
        }
    }
}

/// An edit's field that may be left out and never cleared: absent leaves the
/// stored value, a value replaces it, `null` is refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Omittable<T>(pub Option<T>);

impl<T> Default for Omittable<T> {
    fn default() -> Self {
        Omittable(None)
    }
}

impl<'de, T: Deserialize<'de>> Deserialize<'de> for Omittable<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        // Asking for a `T` rather than an `Option<T>` is what refuses `null`.
        T::deserialize(deserializer).map(|value| Omittable(Some(value)))
    }
}

/// The value sent, or nothing; what a refusal of the field quotes back.
impl<T: Serialize> Serialize for Omittable<T> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        self.0.serialize(serializer)
    }
}

/// A value sent is held to its own rules; nothing sent, to none.
impl<T: Validate> Validate for Omittable<T> {
    fn validate(&self) -> Result<(), ValidationErrors> {
        self.0.as_ref().map_or(Ok(()), Validate::validate)
    }
}

/// The fewest rows a page holds.
pub const PAGE_SIZE_MIN: i64 = 1;

/// The most rows a page holds.
pub const PAGE_SIZE_MAX: i64 = 200;

/// Rows per page, `DEFAULT` when the caller does not say. It serializes as
/// the number, which is what a refusal quotes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PageSize<const DEFAULT: i64 = 20>(pub i64);

impl<const DEFAULT: i64> Default for PageSize<DEFAULT> {
    fn default() -> Self {
        PageSize(DEFAULT)
    }
}

/// What `#[validate(range(min = PAGE_SIZE_MIN, max = PAGE_SIZE_MAX))]` reads.
impl<const DEFAULT: i64> ValidateRange<i64> for PageSize<DEFAULT> {
    fn greater_than(&self, max: i64) -> Option<bool> {
        Some(self.0 > max)
    }

    fn less_than(&self, min: i64) -> Option<bool> {
        Some(self.0 < min)
    }
}

/// An integer with the listing's own default: published inline, since no one
/// component could carry every default.
impl<const DEFAULT: i64> PartialSchema for PageSize<DEFAULT> {
    fn schema() -> RefOr<Schema> {
        ObjectBuilder::new()
            .schema_type(Type::Integer)
            .description(Some("How many rows a page holds."))
            .minimum(Some(PAGE_SIZE_MIN))
            .maximum(Some(PAGE_SIZE_MAX))
            .default(Some(DEFAULT.into()))
            .into()
    }
}

impl<const DEFAULT: i64> ToSchema for PageSize<DEFAULT> {}
