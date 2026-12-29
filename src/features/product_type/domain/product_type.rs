use chrono::{DateTime, Utc};

use super::{
    error::ProductTypeError,
    value_objects::{
        AxisConfigVersionId, ProductTypeCode, ProductTypeId, ProductTypeStatus,
        ProductTypeTitleEn, ProductTypeTitleFa,
    },
};

const DESCRIPTION_MAX_LENGTH: usize = 1000;

#[derive(Debug, Clone, PartialEq)]
pub struct ProductType {
    id: ProductTypeId,
    code: ProductTypeCode,
    title_fa: ProductTypeTitleFa,
    title_en: ProductTypeTitleEn,
    description: Option<String>,
    status: ProductTypeStatus,
    /// The sealed axis configuration version new products bind to.
    /// `None` until the first version is sealed. Creating a draft
    /// never moves this pointer; sealing does, atomically.
    current_axis_config_version_id: Option<AxisConfigVersionId>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl ProductType {
    pub fn create(
        id: ProductTypeId,
        code: ProductTypeCode,
        title_fa: ProductTypeTitleFa,
        title_en: ProductTypeTitleEn,
        description: Option<String>,
        now: DateTime<Utc>,
    ) -> Result<Self, ProductTypeError> {
        let description = Self::normalize_description(description)?;

        Ok(Self {
            id,
            code,
            title_fa,
            title_en,
            description,
            status: ProductTypeStatus::Draft,
            current_axis_config_version_id: None,
            created_at: now,
            updated_at: now,
        })
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: ProductTypeId,
        code: ProductTypeCode,
        title_fa: ProductTypeTitleFa,
        title_en: ProductTypeTitleEn,
        description: Option<String>,
        status: ProductTypeStatus,
        current_axis_config_version_id: Option<AxisConfigVersionId>,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, ProductTypeError> {
        if created_at > updated_at {
            return Err(ProductTypeError::InvalidStoredTimestamps);
        }

        Self::validate_description(description.as_deref())?;

        Ok(Self {
            id,
            code,
            title_fa,
            title_en,
            description,
            status,
            current_axis_config_version_id,
            created_at,
            updated_at,
        })
    }

    // --------------------------------------------------
    // Details
    // --------------------------------------------------

    pub fn update_details(
        &mut self,
        title_fa: Option<ProductTypeTitleFa>,
        title_en: Option<ProductTypeTitleEn>,
        description: Option<Option<String>>,
        now: DateTime<Utc>,
    ) -> Result<(), ProductTypeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        // `None` means "leave the description unchanged"; `Some(None)` means
        // "clear the description"; `Some(Some(value))` means "set it".
        // `normalize_description` turns a blank value into `None`, so
        // `Some(None)` and `Some(Some(""))` both clear the field while a plain
        // `None` stays "unchanged".
        let description_change = match description {
            Some(value) => Some(Self::normalize_description(value)?),
            None => None,
        };

        if let Some(title_fa) = title_fa {
            self.title_fa = title_fa;
        }

        if let Some(title_en) = title_en {
            self.title_en = title_en;
        }

        if let Some(description_change) = description_change {
            self.description = description_change;
        }

        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Lifecycle
    // --------------------------------------------------

    pub fn activate(&mut self, now: DateTime<Utc>) -> Result<(), ProductTypeError> {
        self.ensure_draft()?;
        self.validate_update_time(now)?;

        self.status = ProductTypeStatus::Active;
        self.updated_at = now;

        Ok(())
    }

    pub fn archive(&mut self, now: DateTime<Utc>) -> Result<(), ProductTypeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        self.status = ProductTypeStatus::Archived;
        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Axis configuration
    // --------------------------------------------------

    /// Points this product type at a newly sealed axis
    /// configuration version. The caller must have sealed the
    /// version (owned by this product type) in the same
    /// transaction; ownership and sealed-ness are revalidated
    /// there under row locks. Draft creation never calls this, so
    /// the current version only moves on seal-and-publish.
    pub fn publish_axis_config_version(
        &mut self,
        version_id: AxisConfigVersionId,
        now: DateTime<Utc>,
    ) -> Result<(), ProductTypeError> {
        self.ensure_not_archived()?;
        self.validate_update_time(now)?;

        self.current_axis_config_version_id = Some(version_id);
        self.updated_at = now;

        Ok(())
    }

    // --------------------------------------------------
    // Private helpers
    // --------------------------------------------------

    fn normalize_description(
        description: Option<String>,
    ) -> Result<Option<String>, ProductTypeError> {
        let description = description
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if description
            .as_ref()
            .is_some_and(|value| value.chars().count() > DESCRIPTION_MAX_LENGTH)
        {
            return Err(ProductTypeError::DescriptionTooLong);
        }

        Ok(description)
    }

    fn ensure_not_archived(&self) -> Result<(), ProductTypeError> {
        if self.status == ProductTypeStatus::Archived {
            return Err(ProductTypeError::Archived);
        }

        Ok(())
    }

    fn ensure_draft(&self) -> Result<(), ProductTypeError> {
        match self.status {
            ProductTypeStatus::Draft => Ok(()),
            ProductTypeStatus::Active => Err(ProductTypeError::NotDraft),
            ProductTypeStatus::Archived => Err(ProductTypeError::Archived),
        }
    }

    fn validate_description(description: Option<&str>) -> Result<(), ProductTypeError> {
        if description.is_some_and(|value| {
            value.is_empty()
                || value.trim() != value
                || value.chars().count() > DESCRIPTION_MAX_LENGTH
        }) {
            return Err(ProductTypeError::InvalidStoredDescription);
        }

        Ok(())
    }

    fn validate_update_time(&self, now: DateTime<Utc>) -> Result<(), ProductTypeError> {
        if now < self.updated_at {
            return Err(ProductTypeError::InvalidOperationTimestamp);
        }

        Ok(())
    }

    // --------------------------------------------------
    // Getters
    // --------------------------------------------------

    pub fn id(&self) -> ProductTypeId {
        self.id
    }

    pub fn code(&self) -> &ProductTypeCode {
        &self.code
    }

    pub fn title_fa(&self) -> &ProductTypeTitleFa {
        &self.title_fa
    }

    pub fn title_en(&self) -> &ProductTypeTitleEn {
        &self.title_en
    }

    pub fn description(&self) -> Option<&str> {
        self.description.as_deref()
    }

    pub fn status(&self) -> ProductTypeStatus {
        self.status
    }

    pub fn current_axis_config_version_id(&self) -> Option<AxisConfigVersionId> {
        self.current_axis_config_version_id
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
