use axum::{Json, extract::State};
use uuid::Uuid;

use crate::{
    features::product_type::{
        application::UpdateProductTypeDetailsCommand,
        domain::ProductTypeId,
        presentation::http::{
            requests::UpdateProductTypeDetailsRequest, responses::ProductTypeResponse,
        },
        state::ProductTypeState,
    },
    shared::{
        http::{
            error::ApiError,
            extractors::{ApiPath, ValidatedJson},
            response::ApiResponse,
        },
        patch::FieldPatch,
    },
};

pub async fn update_product_type_details(
    State(state): State<ProductTypeState>,
    ApiPath(id): ApiPath<Uuid>,
    ValidatedJson(request): ValidatedJson<UpdateProductTypeDetailsRequest>,
) -> Result<Json<ApiResponse<ProductTypeResponse>>, ApiError> {
    let product_type_id = ProductTypeId::from_uuid(id);

    let command = UpdateProductTypeDetailsCommand {
        id: product_type_id,
        title_fa: request.title_fa.into_option(),
        title_en: request.title_en.into_option(),
        description: FieldPatch::from(request.description),
    };

    state.update_product_type_details.execute(command).await?;

    let product_type = state
        .get_product_type_by_id
        .execute(product_type_id)
        .await?
        .ok_or_else(|| {
            ApiError::not_found("PRODUCT_TYPE_NOT_FOUND", "Product type was not found")
        })?;

    let response = ApiResponse::new(ProductTypeResponse::from(product_type))
        .with_message("Product type details updated successfully")
        .with_code("PRODUCT_TYPE_DETAILS_UPDATED");

    Ok(Json(response))
}
