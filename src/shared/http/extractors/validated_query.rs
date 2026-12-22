use axum::{
    extract::{FromRequestParts, Query},
    http::request::Parts,
};
use garde::Validate;
use serde::de::DeserializeOwned;

use crate::shared::http::error::ApiError;

pub struct ValidatedQuery<T>(pub T);

impl<T, S> FromRequestParts<S> for ValidatedQuery<T>
where
    T: DeserializeOwned + Validate + Send,
    T::Context: Default,
    S: Send + Sync,
{
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, Self::Rejection> {
        let Query(value) = Query::<T>::from_request_parts(parts, state)
            .await
            .map_err(|r| ApiError::bad_request("INVALID_QUERY", r.body_text()))?;

        value
            .validate()
            .map_err(|e| ApiError::unprocessable_entity("VALIDATION_ERROR", e.to_string()))?;

        Ok(Self(value))
    }
}
