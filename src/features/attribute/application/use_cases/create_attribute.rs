use thiserror::Error;

use crate::features::attribute::application::ports::AttributeRepositoryError;

use crate::features::attribute::application::use_cases::add_attribute_option::AttributeOptionInput;
use crate::features::attribute::domain::{
    AttributeDataType, AttributeError, AttributeOptionCode, AttributeOptionTitleEn,
    AttributeOptionTitleFa,
};
use crate::shared::kernel::AttributeOptionId;

pub struct CreateAttributeCommand {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
    pub description: Option<String>,
    pub data_type: AttributeDataType,
    pub unit: Option<String>,
    pub options: Vec<AttributeOptionInput>,
}

#[derive(Debug, Error)]
pub enum CreateAttributeError {
    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::AttributeRepository,
    domain::{
        attribute::Attribute,
        value_objects::{
            AttributeCode, AttributeId, AttributeTitleEn, AttributeTitleFa, AttributeUnit,
        },
    },
};

pub struct CreateAttribute {
    repository: Arc<dyn AttributeRepository>,
}

impl CreateAttribute {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: CreateAttributeCommand,
    ) -> Result<AttributeId, CreateAttributeError> {
        let code = AttributeCode::new(command.code).map_err(AttributeError::from)?;
        let title_fa = AttributeTitleFa::new(command.title_fa).map_err(AttributeError::from)?;
        let title_en = AttributeTitleEn::new(command.title_en).map_err(AttributeError::from)?;

        let unit = command
            .unit
            .map(AttributeUnit::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let id = AttributeId::new();
        let now = Utc::now();

        let mut attribute = Attribute::create(
            id,
            code,
            title_fa,
            title_en,
            command.description,
            command.data_type,
            unit,
            now,
        )?;

        for (_, option) in command.options.into_iter().enumerate() {
            let code = AttributeOptionCode::new(option.code).map_err(AttributeError::from)?;
            let title_fa =
                AttributeOptionTitleFa::new(option.title_fa).map_err(AttributeError::from)?;
            let title_en =
                AttributeOptionTitleEn::new(option.title_en).map_err(AttributeError::from)?;

            attribute.add_option(AttributeOptionId::new(), code, title_fa, title_en, now)?;
        }

        self.repository.insert(attribute).await?;

        Ok(id)
    }
}
