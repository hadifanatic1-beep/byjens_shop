use std::collections::HashSet;

use chrono::{DateTime, Utc};

use crate::shared::kernel::{AttributeId, ProductTypeId};

use super::{
    axis_config_error::AxisConfigError,
    value_objects::{AxisConfigStatus, AxisConfigVersionId, AxisConfigVersionNo},
};

/// One version of a product type's variant-axis configuration.
///
/// A draft is editable (axes may be added and removed); sealing is
/// a one-way, irreversible transition after which the version and
/// its axes never change again. Sealed versions are preserved
/// forever: older sealed versions remain readable and bindable
/// even after a newer version becomes current.
#[derive(Debug, Clone, PartialEq)]
pub struct AxisConfig {
    id: AxisConfigVersionId,
    product_type_id: ProductTypeId,
    version_no: AxisConfigVersionNo,
    status: AxisConfigStatus,
    axes: Vec<AttributeId>,
    created_at: DateTime<Utc>,
    sealed_at: Option<DateTime<Utc>>,
}

impl AxisConfig {
    pub fn create_draft(
        id: AxisConfigVersionId,
        product_type_id: ProductTypeId,
        version_no: AxisConfigVersionNo,
        now: DateTime<Utc>,
    ) -> Self {
        Self {
            id,
            product_type_id,
            version_no,
            status: AxisConfigStatus::Draft,
            axes: Vec::new(),
            created_at: now,
            sealed_at: None,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn reconstitute(
        id: AxisConfigVersionId,
        product_type_id: ProductTypeId,
        version_no: AxisConfigVersionNo,
        status: AxisConfigStatus,
        axes: Vec<AttributeId>,
        created_at: DateTime<Utc>,
        sealed_at: Option<DateTime<Utc>>,
    ) -> Result<Self, AxisConfigError> {
        // Axes are an ordered set: a duplicate can never be a
        // valid stored state.
        let mut seen = HashSet::new();
        if axes.iter().any(|attribute_id| !seen.insert(*attribute_id)) {
            return Err(AxisConfigError::InvalidStoredState);
        }

        match status {
            AxisConfigStatus::Draft if sealed_at.is_some() => {
                return Err(AxisConfigError::InvalidStoredState);
            }
            AxisConfigStatus::Sealed => match sealed_at {
                Some(sealed_at) if sealed_at >= created_at => {}
                _ => return Err(AxisConfigError::InvalidStoredState),
            },
            AxisConfigStatus::Draft => {}
        }

        Ok(Self {
            id,
            product_type_id,
            version_no,
            status,
            axes,
            created_at,
            sealed_at,
        })
    }

    // --------------------------------------------------
    // Draft editing
    // --------------------------------------------------

    pub fn add_axis(&mut self, attribute_id: AttributeId) -> Result<(), AxisConfigError> {
        self.ensure_draft()?;

        if self.axes.contains(&attribute_id) {
            return Err(AxisConfigError::DuplicateAxis);
        }

        self.axes.push(attribute_id);

        Ok(())
    }

    pub fn remove_axis(&mut self, attribute_id: AttributeId) -> Result<(), AxisConfigError> {
        self.ensure_draft()?;

        let Some(position) = self.axes.iter().position(|id| *id == attribute_id) else {
            return Err(AxisConfigError::AxisNotFound);
        };

        self.axes.remove(position);

        Ok(())
    }

    // --------------------------------------------------
    // Sealing
    // --------------------------------------------------

    /// Seals this draft. Sealing is irreversible: a sealed version
    /// can never be edited, unsealed, or deleted, so any further
    /// change requires a new draft version.
    pub fn seal(&mut self, now: DateTime<Utc>) -> Result<(), AxisConfigError> {
        self.ensure_draft()?;

        if now < self.created_at {
            return Err(AxisConfigError::InvalidOperationTimestamp);
        }

        self.status = AxisConfigStatus::Sealed;
        self.sealed_at = Some(now);

        Ok(())
    }

    fn ensure_draft(&self) -> Result<(), AxisConfigError> {
        if self.status.is_sealed() {
            return Err(AxisConfigError::AlreadySealed);
        }

        Ok(())
    }

    // --------------------------------------------------
    // Getters
    // --------------------------------------------------

    pub fn id(&self) -> AxisConfigVersionId {
        self.id
    }

    pub fn product_type_id(&self) -> ProductTypeId {
        self.product_type_id
    }

    pub fn version_no(&self) -> AxisConfigVersionNo {
        self.version_no
    }

    pub fn status(&self) -> AxisConfigStatus {
        self.status
    }

    pub fn axes(&self) -> &[AttributeId] {
        &self.axes
    }

    pub fn contains_axis(&self, attribute_id: AttributeId) -> bool {
        self.axes.contains(&attribute_id)
    }

    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }

    pub fn sealed_at(&self) -> Option<DateTime<Utc>> {
        self.sealed_at
    }
}
