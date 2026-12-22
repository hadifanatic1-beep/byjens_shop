use std::sync::Arc;

use chrono::Utc;

use crate::{
    features::attribute::{
        application::ports::{AttributeRepository, AttributeRepositoryError},
        domain::{AttributeError, AttributeId, AttributeTitleEn, AttributeTitleFa},
    },
    shared::patch::FieldPatch,
};

pub struct UpdateAttributeDetailsCommand {
    pub id: AttributeId,
    pub title_fa: Option<String>,
    pub title_en: Option<String>,
    pub description: FieldPatch<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum UpdateAttributeDetailsError {
    #[error("Attribute was not found")]
    NotFound,

    #[error(transparent)]
    Domain(#[from] AttributeError),

    #[error(transparent)]
    Repository(#[from] AttributeRepositoryError),
}

pub struct UpdateAttributeDetails {
    repository: Arc<dyn AttributeRepository>,
}

impl UpdateAttributeDetails {
    pub fn new(repository: Arc<dyn AttributeRepository>) -> Self {
        Self { repository }
    }

    pub async fn execute(
        &self,
        command: UpdateAttributeDetailsCommand,
    ) -> Result<(), UpdateAttributeDetailsError> {
        let mut attribute = self
            .repository
            .find_by_id(command.id)
            .await?
            .ok_or(UpdateAttributeDetailsError::NotFound)?;

        let title_fa = command
            .title_fa
            .map(AttributeTitleFa::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let title_en = command
            .title_en
            .map(AttributeTitleEn::new)
            .transpose()
            .map_err(AttributeError::from)?;

        let expected_updated_at = attribute.updated_at();
        let now = Utc::now();

        attribute.update_details(title_fa, title_en, command.description.into_change(), now)?;

        self.repository
            .update(attribute, expected_updated_at)
            .await?;

        Ok(())
    }
}
