use crate::features::attribute::{
    application::ports::AttributeRepositoryError,
    domain::{AttributeError, AttributeId},
};

use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::AttributeRepository,
    domain::{
        AttributeOptionCode, AttributeOptionId, AttributeOptionTitleEn, AttributeOptionTitleFa,
    },
};

pub struct AttributeOptionInput {
    pub code: String,
    pub title_fa: String,
    pub title_en: String,
}

pub struct AddAttributeOptionCommand {
    pub attribute_id: AttributeId,
    pub option: AttributeOptionInput,
}

#[derive(Debug, thiserror::Error)]
pub enum AddAttributeOptionError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct AddAttributeOption {
    repository: Arc<dyn AttributeRepository>,
}

impl AddAttributeOption {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: AddAttributeOptionCommand,
    ) -> Result<AttributeOptionId, AddAttributeOptionError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(AddAttributeOptionError::AttributeNotFound)?;

        let code = AttributeOptionCode::new(command.option.code).map_err(AttributeError::from)?;

        let title_fa =
            AttributeOptionTitleFa::new(command.option.title_fa).map_err(AttributeError::from)?;

        let title_en =
            AttributeOptionTitleEn::new(command.option.title_en).map_err(AttributeError::from)?;

        let option_id = AttributeOptionId::new();

        let expected_updated_at = attribute.updated_at();
        attribute.add_option(option_id, code, title_fa, title_en, Utc::now())?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(option_id)
    }
}
