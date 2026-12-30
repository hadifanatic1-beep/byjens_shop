use chrono::{DateTime, Utc};

use super::{
    error::InventoryDomainError,
    value_objects::{WarehouseCode, WarehouseId, WarehouseName, WarehouseStatus},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warehouse {
    id: WarehouseId,
    code: WarehouseCode,
    name: WarehouseName,
    status: WarehouseStatus,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl Warehouse {
    pub fn create(
        id: WarehouseId,
        code: impl Into<String>,
        name: impl Into<String>,
        now: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        Ok(Self {
            id,
            code: WarehouseCode::new(code)?,
            name: WarehouseName::new(name)?,
            status: WarehouseStatus::Active,
            created_at: now,
            updated_at: now,
        })
    }

    pub fn reconstitute(
        id: WarehouseId,
        code: impl Into<String>,
        name: impl Into<String>,
        status: WarehouseStatus,
        created_at: DateTime<Utc>,
        updated_at: DateTime<Utc>,
    ) -> Result<Self, InventoryDomainError> {
        if created_at > updated_at {
            return Err(InventoryDomainError::InvalidStoredTimestamps);
        }
        Ok(Self {
            id,
            code: WarehouseCode::new(code)?,
            name: WarehouseName::new(name)?,
            status,
            created_at,
            updated_at,
        })
    }

    pub fn rename(
        &mut self,
        name: impl Into<String>,
        now: DateTime<Utc>,
    ) -> Result<(), InventoryDomainError> {
        self.name = WarehouseName::new(name)?;
        self.updated_at = std::cmp::max(now, self.updated_at);
        Ok(())
    }

    pub fn activate(&mut self, now: DateTime<Utc>) {
        self.status = WarehouseStatus::Active;
        self.updated_at = std::cmp::max(now, self.updated_at);
    }

    pub fn deactivate(&mut self, now: DateTime<Utc>) {
        self.status = WarehouseStatus::Inactive;
        self.updated_at = std::cmp::max(now, self.updated_at);
    }

    pub fn id(&self) -> WarehouseId {

        self.id

    }
    pub fn code(&self) -> &WarehouseCode {
        &self.code
    }
    pub fn name(&self) -> &WarehouseName {
        &self.name
    }
    pub fn status(&self) -> WarehouseStatus {
        self.status
    }
    pub fn created_at(&self) -> DateTime<Utc> {
        self.created_at
    }
    pub fn updated_at(&self) -> DateTime<Utc> {
        self.updated_at
    }
}
