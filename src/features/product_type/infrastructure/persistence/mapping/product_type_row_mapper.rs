use crate::features::product_type::{
    application::ports::ProductTypeRepositoryError,
    domain::{
        AxisConfigVersionId, ProductType, ProductTypeCode, ProductTypeError, ProductTypeId,
        ProductTypeTitleEn, ProductTypeTitleFa,
    },
    infrastructure::persistence::{
        mapping::{
            product_type_mapping_error::{ProductTypeMappingError, map_product_type_mapping_error},
            product_type_status::product_type_status_from_db,
        },
        models::ProductTypeRow,
    },
};

impl TryFrom<ProductTypeRow> for ProductType {
    type Error = ProductTypeMappingError;

    fn try_from(row: ProductTypeRow) -> Result<Self, Self::Error> {
        let id = ProductTypeId::from_uuid(row.id);

        let code = ProductTypeCode::new(row.code).map_err(ProductTypeError::from)?;

        let title_fa = ProductTypeTitleFa::new(row.title_fa).map_err(ProductTypeError::from)?;

        let title_en = ProductTypeTitleEn::new(row.title_en).map_err(ProductTypeError::from)?;

        let status = product_type_status_from_db(&row.status)?;

        ProductType::reconstitute(
            id,
            code,
            title_fa,
            title_en,
            row.description,
            status,
            row.current_axis_config_version_id
                .map(AxisConfigVersionId::from_uuid),
            row.created_at,
            row.updated_at,
        )
        .map_err(ProductTypeMappingError::from)
    }
}

pub fn map_product_type_row(
    row: ProductTypeRow,
) -> Result<ProductType, ProductTypeRepositoryError> {
    ProductType::try_from(row).map_err(map_product_type_mapping_error)
}
