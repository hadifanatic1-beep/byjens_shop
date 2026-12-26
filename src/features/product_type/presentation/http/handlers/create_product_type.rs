use axum::{Json, extract::State, http::StatusCode};

use crate::{
    features::product_type::{
        application::CreateProductTypeCommand,
        presentation::http::{requests::CreateProductTypeRequest, responses::ProductTypeResponse},
        state::ProductTypeState,
    },
    shared::http::{error::ApiError, extractors::ValidatedJson, response::ApiResponse},
};

pub async fn create_product_type(
    State(state): State<ProductTypeState>,
    ValidatedJson(request): ValidatedJson<CreateProductTypeRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ProductTypeResponse>>), ApiError> {
    let command = CreateProductTypeCommand {
        code: request.code,
        title_fa: request.title_fa,
        title_en: request.title_en,
        description: request.description.into_option(),
    };

    let id = state.create_product_type.execute(command).await?;
    let product_type = state
        .get_product_type_by_id
        .execute(id)
        .await?
        .ok_or_else(|| {
            ApiError::not_found("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
        })?;

    let response = ApiResponse::new(ProductTypeResponse::from(product_type))
        .with_message("Product type created successfully")
        .with_code("PRODUCT_TYPE_CREATED");

    Ok((StatusCode::CREATED, Json(response)))
}
