use std::sync::Arc;

use chrono::Utc;

use crate::features::attribute::{
    application::ports::{AttributeRepository, AttributeRepositoryError},
    domain::{
        AttributeError, AttributeId, AttributeOptionId, AttributeOptionTitleEn,
        AttributeOptionTitleFa,
    },
};

pub struct UpdateAttributeOptionDetailsCommand {
    pub attribute_id: AttributeId,
    pub option_id: AttributeOptionId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateAttributeOptionDetailsError {
    #[error("Attribute was not found")]
    AttributeNotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct UpdateAttributeOptionDetails {
    repository: Arc<dyn AttributeRepository>,
}

impl UpdateAttributeOptionDetails {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: UpdateAttributeOptionDetailsCommand,
    ) -> Result<(), UpdateAttributeOptionDetailsError> {
        let mut attribute = self
            .repository
            .find_by_id(command.attribute_id)
            .await?
            .ok_or(UpdateAttributeOptionDetailsError::AttributeNotFound)?;

        let title_fa = command
            .title_fa
            .map(AttributeOptionTitleFa::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let title_en = command
            .title_en
            .map(AttributeOptionTitleEn::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let expected_updated_at = attribute.updated_at();
        let now = Utc::now();

        attribute.update_option(command.option_id, title_fa, title_en, now)?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}
