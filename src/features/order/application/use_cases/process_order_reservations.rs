use std::{sync::Arc, time::Duration};

use chrono::Utc;
use thiserror::Error;
use uuid::Uuid;

use crate::features::order::application::ports::{
    ClaimedOrderReservation, OrderInventoryGateway, OrderInventoryGatewayError,
    OrderItemReservationStatus, OrderReservationAttemptStatus, OrderReservationCompletion,
    OrderReservationRepository, OrderReservationRepositoryError, ReleaseOrderLine,
    ReserveOrderLine,
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OrderReservationWorkflowOutcome {
    NoWork,
    Reserved { order_id: Uuid },
    Compensated { order_id: Uuid },
    RetryReady { order_id: Uuid, reason: String },
}

#[derive(Debug, Error)]
pub enum OrderReservationWorkflowError {
    #[error(transparent)]
    Repository(#[from] OrderReservationRepositoryError),
    #[error("Reservation worker lease duration must be greater than zero")]
    InvalidLeaseDuration,
    #[error("Invalid reservation workflow state: {0}")]
    InvalidState(String),
}

#[derive(Clone)]
pub struct ProcessOrderReservations {
    repository: Arc<dyn OrderReservationRepository>,
    inventory: Arc<dyn OrderInventoryGateway>,
    lease: Duration,
}

impl ProcessOrderReservations {
    pub fn new(
        repository: Arc<dyn OrderReservationRepository>,
        inventory: Arc<dyn OrderInventoryGateway>,
        lease: Duration,
    ) -> Result<Self, OrderReservationWorkflowError> {
        if lease.as_secs() == 0 || i64::try_from(lease.as_secs()).is_err() {
            return Err(OrderReservationWorkflowError::InvalidLeaseDuration);
        }

        Ok(Self {
            repository,
            inventory,
            lease,
        })
    }

    /// Initializes durable reservation intent after the order has been saved.
    pub async fn initialize(
        &self,
        order_id: Uuid,
        warehouse_code: &str,
    ) -> Result<(), OrderReservationWorkflowError> {
        self.repository.initialize(order_id, warehouse_code).await?;
        Ok(())
    }

    /// Claims and processes one unit of reservation work. A background worker
    /// can call this repeatedly; unclaimed transient failures remain recoverable.
    pub async fn process_next(
        &self,
    ) -> Result<OrderReservationWorkflowOutcome, OrderReservationWorkflowError> {
        let Some(claim) = self.repository.claim_next(self.lease).await? else {
            return Ok(OrderReservationWorkflowOutcome::NoWork);
        };

        match claim.status {
            OrderReservationAttemptStatus::Reserving => self.process_reserving(claim).await,
            OrderReservationAttemptStatus::Compensating => self.compensate(claim).await,
        }
    }

    async fn process_reserving(
        &self,
        mut claim: ClaimedOrderReservation,
    ) -> Result<OrderReservationWorkflowOutcome, OrderReservationWorkflowError> {
        // A previous worker may have persisted a definitive failure and
        // crashed before switching the attempt to compensation mode.
        if claim
            .lines
            .iter()
            .any(|line| line.status == OrderItemReservationStatus::Failed)
        {
            self.fail_pending_lines(
                &mut claim,
                "Reservation attempt already contains a definitive line failure",
            )
            .await?;
            self.repository
                .begin_compensation(claim.order_id, claim.claim_token)
                .await?;
            claim.status = OrderReservationAttemptStatus::Compensating;
            return self.compensate(claim).await;
        }

        if claim.reservation_expires_at <= Utc::now() {
            self.fail_pending_lines(&mut claim, "Order reservation deadline has passed")
                .await?;
            self.repository
                .begin_compensation(claim.order_id, claim.claim_token)
                .await?;
            claim.status = OrderReservationAttemptStatus::Compensating;
            return self.compensate(claim).await;
        }

        for index in 0..claim.lines.len() {
            if claim.lines[index].status != OrderItemReservationStatus::Pending {
                if claim.lines[index].status != OrderItemReservationStatus::Reserved {
                    return Err(OrderReservationWorkflowError::InvalidState(format!(
                        "Unexpected line status {:?} while reserving order {}",
                        claim.lines[index].status, claim.order_id
                    )));
                }
                continue;
            }

            self.renew(&mut claim).await?;
            let (order_item_id, product_id, variant_id, quantity, idempotency_key) = {
                let line = &claim.lines[index];
                (
                    line.order_item_id,
                    line.product_id,
                    line.variant_id,
                    line.quantity,
                    line.idempotency_key,
                )
            };
            let request = ReserveOrderLine {
                order_id: claim.order_id,
                warehouse_code: claim.warehouse_code.clone(),
                product_id,
                variant_id,
                quantity,
                idempotency_key,
                expires_at: claim.reservation_expires_at,
            };

            match self.inventory.reserve(request).await {
                Ok(reserved) => {
                    self.repository
                        .record_reserved(
                            claim.order_id,
                            claim.claim_token,
                            order_item_id,
                            reserved.inventory_item_id,
                            reserved.reservation_id,
                        )
                        .await?;

                    claim.lines[index].inventory_item_id = Some(reserved.inventory_item_id);
                    claim.lines[index].reservation_id = Some(reserved.reservation_id);
                    claim.lines[index].status = OrderItemReservationStatus::Reserved;
                }
                Err(error) if is_definitive_reservation_error(&error) => {
                    let reason = error.to_string();
                    self.repository
                        .record_line_failed(
                            claim.order_id,
                            claim.claim_token,
                            order_item_id,
                            &reason,
                        )
                        .await?;
                    claim.lines[index].status = OrderItemReservationStatus::Failed;

                    self.fail_pending_lines(&mut claim, &reason).await?;
                    self.repository
                        .begin_compensation(claim.order_id, claim.claim_token)
                        .await?;
                    claim.status = OrderReservationAttemptStatus::Compensating;
                    return self.compensate(claim).await;
                }
                Err(error) => {
                    let reason = error.to_string();
                    self.repository
                        .release_claim(claim.order_id, claim.claim_token, &reason)
                        .await?;
                    return Ok(OrderReservationWorkflowOutcome::RetryReady {
                        order_id: claim.order_id,
                        reason,
                    });
                }
            }
        }

        self.repository
            .complete(
                claim.order_id,
                claim.claim_token,
                OrderReservationCompletion::Reserved,
            )
            .await?;

        Ok(OrderReservationWorkflowOutcome::Reserved {
            order_id: claim.order_id,
        })
    }

    async fn compensate(
        &self,
        mut claim: ClaimedOrderReservation,
    ) -> Result<OrderReservationWorkflowOutcome, OrderReservationWorkflowError> {
        for index in 0..claim.lines.len() {
            match claim.lines[index].status {
                OrderItemReservationStatus::Reserved
                | OrderItemReservationStatus::ReleasePending => {
                    let (order_item_id, quantity, release_idempotency_key, reservation_id) = {
                        let line = &claim.lines[index];
                        let reservation_id = line.reservation_id.ok_or_else(|| {
                            OrderReservationWorkflowError::InvalidState(format!(
                                "Reserved order item {} has no reservation ID",
                                line.order_item_id
                            ))
                        })?;
                        (
                            line.order_item_id,
                            line.quantity,
                            line.release_idempotency_key,
                            reservation_id,
                        )
                    };

                    self.renew(&mut claim).await?;
                    if claim.reservation_expires_at <= Utc::now() {
                        if claim.lines[index].status == OrderItemReservationStatus::Reserved {
                            self.repository
                                .mark_release_pending(
                                    claim.order_id,
                                    claim.claim_token,
                                    order_item_id,
                                )
                                .await?;
                        }
                        self.repository
                            .record_released(claim.order_id, claim.claim_token, order_item_id)
                            .await?;
                        claim.lines[index].status = OrderItemReservationStatus::Released;
                        continue;
                    }
                    if claim.lines[index].status == OrderItemReservationStatus::Reserved {
                        self.repository
                            .mark_release_pending(claim.order_id, claim.claim_token, order_item_id)
                            .await?;
                        claim.lines[index].status = OrderItemReservationStatus::ReleasePending;
                    }

                    let request = ReleaseOrderLine {
                        reservation_id,
                        quantity,
                        idempotency_key: release_idempotency_key,
                    };

                    if let Err(error) = self.inventory.release(request).await {
                        let reason = error.to_string();
                        self.repository
                            .release_claim(claim.order_id, claim.claim_token, &reason)
                            .await?;
                        return Ok(OrderReservationWorkflowOutcome::RetryReady {
                            order_id: claim.order_id,
                            reason,
                        });
                    }

                    self.repository
                        .record_released(claim.order_id, claim.claim_token, order_item_id)
                        .await?;
                    claim.lines[index].status = OrderItemReservationStatus::Released;
                }
                OrderItemReservationStatus::Released | OrderItemReservationStatus::Failed => {}
                OrderItemReservationStatus::Pending => {
                    return Err(OrderReservationWorkflowError::InvalidState(format!(
                        "Pending order item {} reached compensation without being marked failed",
                        claim.lines[index].order_item_id
                    )));
                }
            }
        }

        self.repository
            .complete(
                claim.order_id,
                claim.claim_token,
                OrderReservationCompletion::Compensated,
            )
            .await?;

        Ok(OrderReservationWorkflowOutcome::Compensated {
            order_id: claim.order_id,
        })
    }

    async fn fail_pending_lines(
        &self,
        claim: &mut ClaimedOrderReservation,
        reason: &str,
    ) -> Result<(), OrderReservationWorkflowError> {
        let order_id = claim.order_id;
        let claim_token = claim.claim_token;
        for line in &mut claim.lines {
            if line.status == OrderItemReservationStatus::Pending {
                self.repository
                    .record_line_failed(order_id, claim_token, line.order_item_id, reason)
                    .await?;
                line.status = OrderItemReservationStatus::Failed;
            }
        }
        Ok(())
    }

    async fn renew(
        &self,
        claim: &mut ClaimedOrderReservation,
    ) -> Result<(), OrderReservationWorkflowError> {
        claim.claimed_until = self
            .repository
            .renew_claim(claim.order_id, claim.claim_token, self.lease)
            .await?;
        Ok(())
    }
}

fn is_definitive_reservation_error(error: &OrderInventoryGatewayError) -> bool {
    matches!(
        error,
        OrderInventoryGatewayError::SellableItemNotFound
            | OrderInventoryGatewayError::WarehouseUnavailable
            | OrderInventoryGatewayError::InventoryItemUnavailable
            | OrderInventoryGatewayError::InsufficientStock
            | OrderInventoryGatewayError::ReservationExpired
            | OrderInventoryGatewayError::IdempotencyConflict
    )
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use chrono::{Duration as ChronoDuration, Utc};

    use super::*;
    use crate::features::order::application::ports::{
        MockOrderInventoryGateway, MockOrderReservationRepository, OrderReservationLine,
        ReservedOrderLine,
    };

    fn pending_line(order_item_id: Uuid) -> OrderReservationLine {
        OrderReservationLine {
            order_item_id,
            product_id: Uuid::new_v4(),
            variant_id: None,
            quantity: 2,
            inventory_item_id: None,
            reservation_id: None,
            idempotency_key: Uuid::new_v4(),
            release_idempotency_key: Uuid::new_v4(),
            status: OrderItemReservationStatus::Pending,
        }
    }

    fn claim(
        order_id: Uuid,
        claim_token: Uuid,
        lines: Vec<OrderReservationLine>,
    ) -> ClaimedOrderReservation {
        ClaimedOrderReservation {
            order_id,
            warehouse_code: "MAIN".to_owned(),
            reservation_expires_at: Utc::now() + ChronoDuration::minutes(15),
            claim_token,
            claimed_until: Utc::now() + ChronoDuration::seconds(30),
            status: OrderReservationAttemptStatus::Reserving,
            lines,
        }
    }

    #[tokio::test]
    async fn successful_reservation_persists_line_and_completes_attempt() {
        let order_id = Uuid::new_v4();
        let order_item_id = Uuid::new_v4();
        let claim_token = Uuid::new_v4();
        let inventory_item_id = Uuid::new_v4();
        let reservation_id = Uuid::new_v4();
        let claimed = claim(order_id, claim_token, vec![pending_line(order_item_id)]);

        let mut repository = MockOrderReservationRepository::new();
        repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(claimed.clone())));
        repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        repository
            .expect_record_reserved()
            .once()
            .returning(|_, _, _, _, _| Ok(()));
        repository
            .expect_complete()
            .once()
            .returning(|_, _, _| Ok(()));

        let mut inventory = MockOrderInventoryGateway::new();
        inventory.expect_reserve().once().returning(move |request| {
            assert_eq!(request.warehouse_code, "MAIN");
            Ok(ReservedOrderLine {
                inventory_item_id,
                reservation_id,
            })
        });

        let workflow = ProcessOrderReservations::new(
            Arc::new(repository),
            Arc::new(inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        let outcome = workflow
            .process_next()
            .await
            .expect("reservation workflow succeeds");

        assert_eq!(
            outcome,
            OrderReservationWorkflowOutcome::Reserved { order_id }
        );
    }

    #[tokio::test]
    async fn definitive_reservation_failure_marks_remaining_lines_and_compensates() {
        let order_id = Uuid::new_v4();
        let claim_token = Uuid::new_v4();
        let claimed = claim(
            order_id,
            claim_token,
            vec![pending_line(Uuid::new_v4()), pending_line(Uuid::new_v4())],
        );

        let mut repository = MockOrderReservationRepository::new();
        repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(claimed.clone())));
        repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        repository
            .expect_record_line_failed()
            .times(2)
            .returning(|_, _, _, _| Ok(()));
        repository
            .expect_begin_compensation()
            .once()
            .returning(|_, _| Ok(()));
        repository
            .expect_complete()
            .once()
            .returning(|_, _, _| Ok(()));

        let mut inventory = MockOrderInventoryGateway::new();
        inventory
            .expect_reserve()
            .once()
            .returning(|_| Err(OrderInventoryGatewayError::InsufficientStock));

        let workflow = ProcessOrderReservations::new(
            Arc::new(repository),
            Arc::new(inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        let outcome = workflow
            .process_next()
            .await
            .expect("definitive failure is compensated");

        assert_eq!(
            outcome,
            OrderReservationWorkflowOutcome::Compensated { order_id }
        );
    }

    #[tokio::test]
    async fn expired_attempt_compensates_reserved_lines_without_releasing_expired_inventory() {
        let order_id = Uuid::new_v4();
        let claim_token = Uuid::new_v4();
        let inventory_item_id = Uuid::new_v4();
        let reservation_id = Uuid::new_v4();
        let mut reserved = pending_line(Uuid::new_v4());
        reserved.status = OrderItemReservationStatus::Reserved;
        reserved.inventory_item_id = Some(inventory_item_id);
        reserved.reservation_id = Some(reservation_id);

        let mut claimed = claim(
            order_id,
            claim_token,
            vec![reserved, pending_line(Uuid::new_v4())],
        );
        claimed.reservation_expires_at = Utc::now() - ChronoDuration::seconds(1);

        let mut repository = MockOrderReservationRepository::new();
        repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(claimed.clone())));
        repository
            .expect_record_line_failed()
            .once()
            .returning(|_, _, _, _| Ok(()));
        repository
            .expect_begin_compensation()
            .once()
            .returning(|_, _| Ok(()));
        repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        repository
            .expect_mark_release_pending()
            .once()
            .returning(|_, _, _| Ok(()));
        repository
            .expect_record_released()
            .once()
            .returning(|_, _, _| Ok(()));
        repository
            .expect_complete()
            .once()
            .returning(|_, _, _| Ok(()));

        let mut inventory = MockOrderInventoryGateway::new();
        inventory.expect_reserve().never();
        inventory.expect_release().never();

        let workflow = ProcessOrderReservations::new(
            Arc::new(repository),
            Arc::new(inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        let outcome = workflow
            .process_next()
            .await
            .expect("expired attempt is compensated");

        assert_eq!(
            outcome,
            OrderReservationWorkflowOutcome::Compensated { order_id }
        );
    }

    #[tokio::test]
    async fn reserve_result_is_retried_with_the_same_idempotency_key_after_persistence_failure() {
        let order_id = Uuid::new_v4();
        let order_item_id = Uuid::new_v4();
        let inventory_item_id = Uuid::new_v4();
        let reservation_id = Uuid::new_v4();
        let idempotency_key = Uuid::new_v4();
        let first_claim_token = Uuid::new_v4();
        let retry_claim_token = Uuid::new_v4();

        let mut first_line = pending_line(order_item_id);
        first_line.idempotency_key = idempotency_key;
        let first_claim = claim(order_id, first_claim_token, vec![first_line]);

        let mut first_repository = MockOrderReservationRepository::new();
        first_repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(first_claim.clone())));
        first_repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        first_repository
            .expect_record_reserved()
            .once()
            .returning(|_, _, _, _, _| {
                Err(OrderReservationRepositoryError::Storage(
                    "simulated connection loss after Inventory accepted the reservation".into(),
                ))
            });

        let mut first_inventory = MockOrderInventoryGateway::new();
        first_inventory.expect_reserve().once().returning(move |_| {
            Ok(ReservedOrderLine {
                inventory_item_id,
                reservation_id,
            })
        });

        let first_workflow = ProcessOrderReservations::new(
            Arc::new(first_repository),
            Arc::new(first_inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        assert!(matches!(
            first_workflow.process_next().await,
            Err(OrderReservationWorkflowError::Repository(
                OrderReservationRepositoryError::Storage(_)
            ))
        ));

        // The process died after Inventory committed but before the result
        // was persisted. Once the lease expires, the next worker sees the
        // original pending intent and must reuse its idempotency key.
        let mut retry_line = pending_line(order_item_id);
        retry_line.idempotency_key = idempotency_key;
        let retry_claim = claim(order_id, retry_claim_token, vec![retry_line]);

        let mut retry_repository = MockOrderReservationRepository::new();
        retry_repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(retry_claim.clone())));
        retry_repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        retry_repository
            .expect_record_reserved()
            .once()
            .returning(|_, _, _, _, _| Ok(()));
        retry_repository
            .expect_complete()
            .once()
            .returning(|_, _, _| Ok(()));

        let mut retry_inventory = MockOrderInventoryGateway::new();
        retry_inventory
            .expect_reserve()
            .withf(move |request| request.idempotency_key == idempotency_key)
            .once()
            .returning(move |_| {
                Ok(ReservedOrderLine {
                    inventory_item_id,
                    reservation_id,
                })
            });

        let retry_workflow = ProcessOrderReservations::new(
            Arc::new(retry_repository),
            Arc::new(retry_inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        assert_eq!(
            retry_workflow.process_next().await.expect("retry succeeds"),
            OrderReservationWorkflowOutcome::Reserved { order_id }
        );
    }

    #[tokio::test]
    async fn release_result_is_retried_with_the_same_idempotency_key_after_persistence_failure() {
        let order_id = Uuid::new_v4();
        let order_item_id = Uuid::new_v4();
        let reservation_id = Uuid::new_v4();
        let release_idempotency_key = Uuid::new_v4();
        let first_claim_token = Uuid::new_v4();
        let retry_claim_token = Uuid::new_v4();

        let mut first_line = pending_line(order_item_id);
        first_line.status = OrderItemReservationStatus::ReleasePending;
        first_line.inventory_item_id = Some(Uuid::new_v4());
        first_line.reservation_id = Some(reservation_id);
        first_line.release_idempotency_key = release_idempotency_key;
        let mut first_claim = claim(order_id, first_claim_token, vec![first_line]);
        first_claim.status = OrderReservationAttemptStatus::Compensating;

        let mut first_repository = MockOrderReservationRepository::new();
        first_repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(first_claim.clone())));
        first_repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        first_repository
            .expect_record_released()
            .once()
            .returning(|_, _, _| {
                Err(OrderReservationRepositoryError::Storage(
                    "simulated connection loss after Inventory accepted the release".into(),
                ))
            });

        let mut first_inventory = MockOrderInventoryGateway::new();
        first_inventory
            .expect_release()
            .withf(move |request| {
                request.reservation_id == reservation_id
                    && request.idempotency_key == release_idempotency_key
            })
            .once()
            .returning(|_| Ok(()));

        let first_workflow = ProcessOrderReservations::new(
            Arc::new(first_repository),
            Arc::new(first_inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        assert!(matches!(
            first_workflow.process_next().await,
            Err(OrderReservationWorkflowError::Repository(
                OrderReservationRepositoryError::Storage(_)
            ))
        ));

        // The durable release_pending state is deliberately retained. The
        // reclaimed worker repeats the release with the same key, making the
        // Inventory operation safe even though its first response was lost.
        let mut retry_line = pending_line(order_item_id);
        retry_line.status = OrderItemReservationStatus::ReleasePending;
        retry_line.inventory_item_id = Some(Uuid::new_v4());
        retry_line.reservation_id = Some(reservation_id);
        retry_line.release_idempotency_key = release_idempotency_key;
        let mut retry_claim = claim(order_id, retry_claim_token, vec![retry_line]);
        retry_claim.status = OrderReservationAttemptStatus::Compensating;

        let mut retry_repository = MockOrderReservationRepository::new();
        retry_repository
            .expect_claim_next()
            .once()
            .returning(move |_| Ok(Some(retry_claim.clone())));
        retry_repository
            .expect_renew_claim()
            .once()
            .returning(|_, _, _| Ok(Utc::now() + ChronoDuration::seconds(45)));
        retry_repository
            .expect_record_released()
            .once()
            .returning(|_, _, _| Ok(()));
        retry_repository
            .expect_complete()
            .once()
            .returning(|_, _, _| Ok(()));

        let mut retry_inventory = MockOrderInventoryGateway::new();
        retry_inventory
            .expect_release()
            .withf(move |request| {
                request.reservation_id == reservation_id
                    && request.idempotency_key == release_idempotency_key
            })
            .once()
            .returning(|_| Ok(()));

        let retry_workflow = ProcessOrderReservations::new(
            Arc::new(retry_repository),
            Arc::new(retry_inventory),
            Duration::from_secs(30),
        )
        .expect("workflow is configured with a valid lease");

        assert_eq!(
            retry_workflow.process_next().await.expect("retry succeeds"),
            OrderReservationWorkflowOutcome::Compensated { order_id }
        );
    }
}
