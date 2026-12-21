use crate::features::attribute::{
    application::ports::AttributeRepositoryError,
    domain::{
        Attribute, AttributeCode, AttributeError, AttributeId, AttributeOption,
        AttributeOptionCode, AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa,
        AttributeTitleEn, AttributeTitleFa, AttributeUnit,
    },
    infrastructure::persistence::{
        mapping::{
            attribute_data_type::attribute_data_type_from_db,
            attribute_mapping_error::{AttributeMappingError, map_attribute_mapping_error},
            attribute_status::attribute_status_from_db,
        },
        models::{AttributeOptionRow, AttributeRow},
    },
};

impl TryFrom<(AttributeRow, Vec<AttributeOption>)> for Attribute {
    type Error = AttributeMappingError;

    fn try_from((row, options): (AttributeRow, Vec<AttributeOption>)) -> Result<Self, Self::Error> {
        let id = AttributeId::from_uuid(row.id);

        let code = AttributeCode::new(row.code).map_err(AttributeError::from)?;

        let title_fa = AttributeTitleFa::new(row.title_fa).map_err(AttributeError::from)?;

        let title_en = AttributeTitleEn::new(row.title_en).map_err(AttributeError::from)?;

        let unit = row
            .unit
            .map(AttributeUnit::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let data_type = attribute_data_type_from_db(&row.data_type)?;
        let status = attribute_status_from_db(&row.status)?;

        Attribute::reconstitute(
            id,
            code,
            title_fa,
            title_en,
            row.description,
            data_type,
            unit,
            options,
            status,
            row.created_at,
            row.updated_at,
        )
        .map_err(AttributeMappingError::from)
    }
}

impl TryFrom<AttributeOptionRow> for AttributeOption {
    type Error = AttributeMappingError;

    fn try_from(row: AttributeOptionRow) -> Result<Self, Self::Error> {
        let id = AttributeOptionId::from_uuid(row.id);

        let code = AttributeOptionCode::new(row.code).map_err(AttributeError::from)?;

        let title_fa = AttributeOptionTitleFa::new(row.title_fa).map_err(AttributeError::from)?;

        let title_en = AttributeOptionTitleEn::new(row.title_en).map_err(AttributeError::from)?;

        Ok(AttributeOption::reconstitute(
            id,
            code,
            title_fa,
            title_en,
            row.sort_order,
            row.is_active,
        ))
    }
}

pub fn map_attribute_row(
    attribute_row: AttributeRow,
    option_rows: Vec<AttributeOptionRow>,
) -> Result<Attribute, AttributeRepositoryError> {
    let options = option_rows
        .into_iter()
        .map(AttributeOption::try_from)
        .collect::<Result<Vec<_>, _>>()
        .map_err(map_attribute_mapping_error)?;

    Attribute::try_from((attribute_row, options)).map_err(map_attribute_mapping_error)
}
