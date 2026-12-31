use std::sync::Arc;

use async_trait::async_trait;
use diesel::prelude::*;
use diesel_async::RunQueryDsl;
use uuid::Uuid;

use crate::{
    features::{
        inventory::{
            application::{
                ReleaseStock, ReleaseStockRequest, ReserveStock, ReserveStockRequest,
                StockReservationCommandError,
                ports::{
                    InventoryRepository, StockReservationRepository,
                    StockReservationRepositoryError,
                },
            },
            domain::{
                InventoryItemStatus, ReservationReferenceType, StockReservationId, WarehouseCode,
                WarehouseStatus,
            },
        },
        order::application::ports::{
            OrderInventoryGateway, OrderInventoryGatewayError, ReleaseOrderLine, ReserveOrderLine,
            ReservedOrderLine,
        },
    },
    integrations::sellable_item::SellableItemReference,
    schema::{product_variants, sellable_items},
    shared::database::DbPool,
};

#[derive(Clone)]
pub struct InventoryOrderGateway {
    pool: DbPool,
    inventory_repository: Arc<dyn InventoryRepository>,
    reservation_repository: Arc<dyn StockReservationRepository>,
}

impl InventoryOrderGateway {
    pub fn new(
        pool: DbPool,
        inventory_repository: Arc<dyn InventoryRepository>,
        reservation_repository: Arc<dyn StockReservationRepository>,
    ) -> Self {
        Self {
            pool,
            inventory_repository,
            reservation_repository,
        }
    }

    async fn resolve_sellable_item(
        &self,
        product_id: Uuid,
        variant_id: Option<Uuid>,
    ) -> Result<SellableItemReference, OrderInventoryGatewayError> {
        let mut conn = self
            .pool
            .get()
            .await
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?;

        let result = if let Some(variant_id) = variant_id {
            sellable_items::table
                .inner_join(product_variants::table)
                .filter(product_variants::product_id.eq(product_id))
                .filter(sellable_items::product_variant_id.eq(variant_id))
                .select(sellable_items::id)
                .first::<Uuid>(&mut conn)
                .await
        } else {
            sellable_items::table
                .filter(sellable_items::product_id.eq(product_id))
                .select(sellable_items::id)
                .first::<Uuid>(&mut conn)
                .await
        };

        result
            .map(SellableItemReference::from_uuid)
            .map_err(|error| match error {
                diesel::result::Error::NotFound => OrderInventoryGatewayError::SellableItemNotFound,
                other => OrderInventoryGatewayError::OperationFailed(other.to_string()),
            })
    }
}

#[async_trait]
impl OrderInventoryGateway for InventoryOrderGateway {
    async fn reserve(
        &self,
        request: ReserveOrderLine,
    ) -> Result<ReservedOrderLine, OrderInventoryGatewayError> {
        if request.quantity <= 0 {
            return Err(OrderInventoryGatewayError::OperationFailed(
                "Reservation quantity must be positive".to_owned(),
            ));
        }

        if request.expires_at <= chrono::Utc::now() {
            return Err(OrderInventoryGatewayError::ReservationExpired);
        }

        let warehouse_code = WarehouseCode::new(request.warehouse_code.clone())
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?;
        let sellable_reference = self
            .resolve_sellable_item(request.product_id, request.variant_id)
            .await?;

        let warehouse = self
            .inventory_repository
            .find_warehouse_by_code(warehouse_code.as_str())
            .await
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?
            .filter(|warehouse| warehouse.status() == WarehouseStatus::Active)
            .ok_or(OrderInventoryGatewayError::WarehouseUnavailable)?;

        let inventory_item = self
            .inventory_repository
            .find_inventory_item_by_sellable_item(sellable_reference)
            .await
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?
            .filter(|item| item.status() == InventoryItemStatus::Active)
            .ok_or(OrderInventoryGatewayError::InventoryItemUnavailable)?;

        let reference_type = ReservationReferenceType::new("sales_order")
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?;
        let reserve = ReserveStock::new(Arc::clone(&self.reservation_repository));
        let expires_at = request.expires_at;
        let result = reserve
            .execute(ReserveStockRequest {
                inventory_item_id: inventory_item.id(),
                warehouse_id: warehouse.id(),
                reference_type,
                reference_id: request.order_id,
                quantity: request.quantity,
                idempotency_key: request.idempotency_key,
                expires_at: Some(expires_at),
            })
            .await
            .map_err(|error| match error {
                StockReservationCommandError::Repository(
                    StockReservationRepositoryError::InsufficientAvailableStock,
                ) => OrderInventoryGatewayError::InsufficientStock,
                StockReservationCommandError::Repository(
                    StockReservationRepositoryError::IdempotencyConflict,
                ) => OrderInventoryGatewayError::IdempotencyConflict,
                StockReservationCommandError::Repository(
                    StockReservationRepositoryError::InventoryItemNotFound
                    | StockReservationRepositoryError::InventoryItemRetired,
                ) => OrderInventoryGatewayError::InventoryItemUnavailable,
                StockReservationCommandError::Repository(
                    StockReservationRepositoryError::WarehouseNotFound
                    | StockReservationRepositoryError::WarehouseInactive,
                ) => OrderInventoryGatewayError::WarehouseUnavailable,
                StockReservationCommandError::Repository(
                    StockReservationRepositoryError::InvalidReservation(_),
                ) if expires_at <= chrono::Utc::now() => {
                    OrderInventoryGatewayError::ReservationExpired
                }
                other => OrderInventoryGatewayError::OperationFailed(other.to_string()),
            })?;

        Ok(ReservedOrderLine {
            inventory_item_id: inventory_item.id().value(),
            reservation_id: result.reservation.id().value(),
        })
    }

    async fn release(&self, request: ReleaseOrderLine) -> Result<(), OrderInventoryGatewayError> {
        if request.quantity <= 0 {
            return Err(OrderInventoryGatewayError::OperationFailed(
                "Release quantity must be positive".to_owned(),
            ));
        }
        let release = ReleaseStock::new(Arc::clone(&self.reservation_repository));
        release
            .execute(ReleaseStockRequest {
                reservation_id: StockReservationId::from_uuid(request.reservation_id),
                quantity: request.quantity,
                idempotency_key: request.idempotency_key,
            })
            .await
            .map_err(|error| OrderInventoryGatewayError::OperationFailed(error.to_string()))?;
        Ok(())
    }
}
