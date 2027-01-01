use std::{sync::Arc, time::Duration};

use anyhow::{Context, Result};
use axum::{Router, serve};
use diesel::{Connection, PgConnection};
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};
use tokio::{net::TcpListener, sync::watch};
use tracing_subscriber::{EnvFilter, fmt};

use crate::{
    app::{
        AppFeatureStates, AppState, AppStateOptions,
        config::{Config, OtpProviderMode},
        router::app_router,
        sellable_item_lifecycle_relay::run_sellable_item_lifecycle_relay,
    },
    features::{
        attribute::{
            application::AttributeValueValidator,
            application::ports::{AttributeReadRepository, AttributeRepository},
            infrastructure::{PostgresAttributeReadRepository, PostgresAttributeRepository},
            state::{AttributeReaderState, AttributeState},
        },
        auth::{
            application::{
                CompleteOtpLogin, CreateSession, ListActiveSessions, OtpPolicy, RequestOtp,
                RevokeAllSessions, RevokeOtherSessions, RevokeSession, ValidateSession, VerifyOtp,
                ports::{
                    OtpChallengeRepository, OtpCodeGenerator, OtpDelivery, SessionRepository,
                    UserRepository,
                },
            },
            infrastructure::{
                FakeOtpProvider, PostgresOtpChallengeRepository, PostgresSessionRepository,
                PostgresUserRepository,
            },
            state::AuthState,
        },
        category::{
            application::ports::{
                AttributeCatalog as CategoryAttributeCatalog, CategoryFilterRepository,
                CategoryRepository, ProductTypeCatalog as CategoryProductTypeCatalog,
            },
            infrastructure::{PostgresCategoryFilterRepository, PostgresCategoryRepository},
            state::CategoryState,
        },
        delivery::{
            application::ports::{DeliveryAddressRepository, DeliveryCatalogRepository},
            infrastructure::{
                PostgresDeliveryAddressRepository, PostgresDeliveryCatalogRepository,
            },
            state::DeliveryState,
        },
        inventory::{
            application::{
                ExpireDueStockReservations, ExpireDueStockReservationsRequest,
                ports::{
                    InventoryRepository, StockMovementReadRepository,
                    StockReservationReadRepository, StockReservationRepository,
                },
            },
            infrastructure::{
                PostgresInventoryRepository, PostgresStockMovementReadRepository,
                PostgresStockReservationReadRepository, PostgresStockReservationRepository,
            },
            state::{InventoryReaderState, InventoryWriterState},
        },
        order::{
            OrderReservationWorkflowOutcome, ProcessOrderReservations,
            application::{
                ports::{OrderRepository, OrderReservationRepository},
                use_cases::ExpirePendingOrders,
            },
            infrastructure::{PostgresOrderRepository, PostgresOrderReservationRepository},
            state::OrderState,
        },
        product::{
            application::ports::{
                AttributeCatalog, ProductRepository, ProductTypeCatalog, ProductVariantRepository,
            },
            infrastructure::{PostgresProductRepository, PostgresProductVariantRepository},
            state::ProductState,
        },
        product_type::{
            application::ports::{
                AttributeCatalog as ProductTypeAttributeCatalog, AxisConfigRepository,
                ProductTypeReadRepository, ProductTypeRepository,
            },
            infrastructure::{
                PostgresAxisConfigRepository, PostgresProductTypeReadRepository,
                PostgresProductTypeRepository,
            },
            state::{ProductTypeReaderState, ProductTypeState},
        },
    },
    integrations::{
        category_attribute::CategoryAttributeCatalogAdapter,
        category_product_type::ProductTypeCatalogAdapter as CategoryProductTypeCatalogAdapter,
        order_inventory::InventoryOrderGateway,
        product_attribute::AttributeCatalogAdapter,
        product_product_type::ProductTypeCatalogAdapter,
        product_type_attribute::ProductTypeAttributeCatalogAdapter,
        sellable_item::{InventorySellableItemAdapter, SellableItemRegistry},
    },
    shared::database::{DbPool, DbPoolSettings, create_pool_with_settings},
};

const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

pub async fn run() -> Result<()> {
    dotenvy::dotenv().ok();
    init_tracing();

    let config = Config::load()?;

    if config.admin_api_key.is_none() {
        tracing::warn!(
            "Unauthenticated local development mode explicitly enabled \
             (ALLOW_UNAUTHENTICATED_WRITES=true): mutating endpoints are open. \
             Never use this in production."
        );
    }

    let database_url = config.database_url.clone();
    tokio::task::spawn_blocking(move || run_migrations(&database_url))
        .await
        .context("Database migration task failed")??;

    let pool_settings = DbPoolSettings::from_secs(
        config.db_statement_timeout_secs,
        config.db_lock_timeout_secs,
        config.db_idle_in_transaction_timeout_secs,
        config.db_pool_wait_timeout_secs,
        config.db_pool_create_timeout_secs,
        config.db_pool_recycle_timeout_secs,
    );
    let pool = create_pool_with_settings(
        &config.database_url,
        config.db_pool_max_size,
        &pool_settings,
    )
    .map_err(|err| anyhow::anyhow!("Failed to create database connection pool: {err:?}"))?;

    let (app, reservation_workflow, stock_reservation_expiry, pending_order_expiry) =
        build_app(pool, &config);

    let listener = TcpListener::bind(config.server_address)
        .await
        .with_context(|| format!("Failed to bind TCP listener on {}", config.server_address))?;

    tracing::info!(address = %config.server_address, "HTTP server started successfully");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let reservation_worker = tokio::spawn(run_order_reservation_worker(
        reservation_workflow,
        shutdown_rx.clone(),
    ));
    let expiry_worker = tokio::spawn(run_stock_reservation_expiry_worker(
        stock_reservation_expiry,
        shutdown_rx.clone(),
    ));
    let order_expiry_worker = tokio::spawn(run_pending_order_expiry_worker(
        pending_order_expiry,
        shutdown_rx,
    ));
    let shutdown_tx_for_signal = shutdown_tx.clone();

    let server_result = serve(listener, app)
        .with_graceful_shutdown(async move {
            shutdown_signal().await;
            let _ = shutdown_tx_for_signal.send(true);
        })
        .await;

    let _ = shutdown_tx.send(true);
    reservation_worker
        .await
        .context("Order reservation worker task failed")?;
    expiry_worker
        .await
        .context("Stock reservation expiry worker task failed")?;
    order_expiry_worker
        .await
        .context("Pending order expiry worker task failed")?;

    server_result.context("HTTP server terminated unexpectedly")?;

    Ok(())
}

fn run_migrations(database_url: &str) -> Result<()> {
    let mut connection = PgConnection::establish(database_url)
        .context("Failed to connect to the database to run migrations")?;
    connection
        .run_pending_migrations(MIGRATIONS)
        .map_err(|error| anyhow::anyhow!("Failed to run database migrations: {error}"))?;
    tracing::info!("Database migrations are up to date");
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

fn init_tracing() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,byjens_shop=debug,tower_http=info"));
    fmt()
        .with_env_filter(filter)
        .with_target(true)
        .compact()
        .init();
}

fn build_app(
    pool: DbPool,
    config: &Config,
) -> (
    Router,
    Arc<ProcessOrderReservations>,
    ExpireDueStockReservations,
    Arc<ExpirePendingOrders>,
) {
    let readiness_pool = pool.clone();
    let auth_user_repository: Arc<dyn UserRepository> =
        Arc::new(PostgresUserRepository::new(pool.clone()));
    let auth_otp_repository: Arc<dyn OtpChallengeRepository> =
        Arc::new(PostgresOtpChallengeRepository::new(pool.clone()));
    let auth_session_repository: Arc<dyn SessionRepository> =
        Arc::new(PostgresSessionRepository::new(pool.clone()));
    let validate_session = Arc::new(
        ValidateSession::new(
            Arc::clone(&auth_session_repository),
            chrono::Duration::minutes(30),
        )
        .expect("the built-in session idle timeout is valid"),
    );
    let list_active_sessions = Arc::new(ListActiveSessions::new(Arc::clone(
        &auth_session_repository,
    )));
    let revoke_session = Arc::new(RevokeSession::new(Arc::clone(&auth_session_repository)));
    let revoke_all_sessions =
        Arc::new(RevokeAllSessions::new(Arc::clone(&auth_session_repository)));
    let revoke_other_sessions = Arc::new(RevokeOtherSessions::new(Arc::clone(
        &auth_session_repository,
    )));
    let auth_state = match config.otp_provider {
        OtpProviderMode::Fake => {
            let provider = Arc::new(FakeOtpProvider::new());
            let delivery: Arc<dyn OtpDelivery> = provider.clone();
            let code_generator: Arc<dyn OtpCodeGenerator> = provider;
            let hmac_key = config
                .otp_hmac_key
                .expect("Config::load requires OTP_HMAC_KEY when OTP is enabled");
            let otp_policy = OtpPolicy {
                code_ttl: chrono::Duration::minutes(5),
                resend_cooldown: chrono::Duration::seconds(30),
                max_attempts: 5,
            };
            let request_otp = Arc::new(
                RequestOtp::new(
                    Arc::clone(&auth_otp_repository),
                    Arc::clone(&delivery),
                    Arc::clone(&code_generator),
                    hmac_key,
                    otp_policy,
                )
                .expect("the built-in OTP policy is valid"),
            );
            let verify_otp = Arc::new(
                VerifyOtp::new(
                    Arc::clone(&auth_otp_repository),
                    hmac_key,
                    otp_policy.max_attempts,
                )
                .expect("the built-in OTP attempt limit is valid"),
            );
            let create_session = Arc::new(
                CreateSession::new(
                    Arc::clone(&auth_session_repository),
                    chrono::Duration::minutes(30),
                    chrono::Duration::days(30),
                )
                .expect("the built-in session timeouts are valid"),
            );
            let complete_login = Arc::new(CompleteOtpLogin::new(
                verify_otp,
                Arc::clone(&auth_user_repository),
                create_session,
            ));
            tracing::warn!("Development-only fixed OTP provider enabled; use code 000000");
            AuthState::new(delivery, code_generator)
                .with_user_repository(Arc::clone(&auth_user_repository))
                .with_otp_use_cases(request_otp, complete_login)
        }
        OtpProviderMode::Disabled => {
            tracing::info!("OTP delivery is disabled");
            AuthState::disabled().with_user_repository(auth_user_repository)
        }
    }
    .with_session_use_cases(
        validate_session,
        list_active_sessions,
        revoke_session,
        revoke_all_sessions,
        revoke_other_sessions,
    );
    let delivery_address_repository: Arc<dyn DeliveryAddressRepository> =
        Arc::new(PostgresDeliveryAddressRepository::new(pool.clone()));
    let delivery_catalog_repository: Arc<dyn DeliveryCatalogRepository> =
        Arc::new(PostgresDeliveryCatalogRepository::new(pool.clone()));
    let delivery_state =
        DeliveryState::new(delivery_address_repository, delivery_catalog_repository);
    let category_repository: Arc<dyn CategoryRepository> =
        Arc::new(PostgresCategoryRepository::new(pool.clone()));
    let attribute_repository: Arc<dyn AttributeRepository> =
        Arc::new(PostgresAttributeRepository::new(pool.clone()));
    let attribute_read_repository: Arc<dyn AttributeReadRepository> =
        Arc::new(PostgresAttributeReadRepository::new(pool.clone()));
    let product_type_repository: Arc<dyn ProductTypeRepository> =
        Arc::new(PostgresProductTypeRepository::new(pool.clone()));
    let axis_config_repository: Arc<dyn AxisConfigRepository> =
        Arc::new(PostgresAxisConfigRepository::new(pool.clone()));
    let product_type_read_repository: Arc<dyn ProductTypeReadRepository> =
        Arc::new(PostgresProductTypeReadRepository::new(pool.clone()));
    let category_filter_repository: Arc<dyn CategoryFilterRepository> =
        Arc::new(PostgresCategoryFilterRepository::new(pool.clone()));
    let product_variant_repository: Arc<dyn ProductVariantRepository> =
        Arc::new(PostgresProductVariantRepository::new(pool.clone()));
    let product_repository: Arc<dyn ProductRepository> =
        Arc::new(PostgresProductRepository::new(pool.clone()));

    // Product owns the outbox; Inventory owns the consumer transaction and inbox.
    let inventory_repository: Arc<dyn InventoryRepository> =
        Arc::new(PostgresInventoryRepository::new(pool.clone()));
    let inventory_read_repository: Arc<dyn StockMovementReadRepository> =
        Arc::new(PostgresStockMovementReadRepository::new(pool.clone()));
    let inventory_reservation_read_repository: Arc<dyn StockReservationReadRepository> =
        Arc::new(PostgresStockReservationReadRepository::new(pool.clone()));
    let inventory_reader_state = InventoryReaderState::new(
        inventory_read_repository,
        inventory_reservation_read_repository,
    );
    let inventory_reservation_repository: Arc<dyn StockReservationRepository> =
        Arc::new(PostgresStockReservationRepository::new(pool.clone()));
    let stock_reservation_expiry =
        ExpireDueStockReservations::new(Arc::clone(&inventory_reservation_repository));
    let inventory_writer_state =
        InventoryWriterState::new(Arc::clone(&inventory_reservation_repository));

    let order_repository: Arc<dyn OrderRepository> =
        Arc::new(PostgresOrderRepository::new(pool.clone()));
    let pending_order_expiry = Arc::new(ExpirePendingOrders::new(Arc::clone(&order_repository)));

    let order_reservation_repository: Arc<dyn OrderReservationRepository> =
        Arc::new(PostgresOrderReservationRepository::new(pool.clone()));
    let order_inventory_gateway = Arc::new(InventoryOrderGateway::new(
        pool.clone(),
        Arc::clone(&inventory_repository),
        Arc::clone(&inventory_reservation_repository),
    ));
    let reservation_workflow = Arc::new(
        ProcessOrderReservations::new(
            order_reservation_repository,
            order_inventory_gateway,
            Duration::from_secs(60),
        )
        .expect("the configured order reservation lease is valid"),
    );
    let order_state = OrderState::new(Arc::clone(&reservation_workflow));

    let lifecycle_dispatcher: Arc<dyn SellableItemRegistry> = Arc::new(
        InventorySellableItemAdapter::new(Arc::clone(&inventory_repository)),
    );
    tokio::spawn(run_sellable_item_lifecycle_relay(
        pool.clone(),
        lifecycle_dispatcher,
        inventory_repository,
    ));

    let category_product_type_catalog: Arc<dyn CategoryProductTypeCatalog> = Arc::new(
        CategoryProductTypeCatalogAdapter::new(Arc::clone(&product_type_read_repository)),
    );
    let category_attribute_catalog: Arc<dyn CategoryAttributeCatalog> = Arc::new(
        CategoryAttributeCatalogAdapter::new(Arc::clone(&attribute_read_repository)),
    );
    let category_state = CategoryState::new(
        category_repository,
        category_filter_repository,
        category_product_type_catalog,
        category_attribute_catalog,
    );
    let attribute_state = AttributeState::new(Arc::clone(&attribute_repository));
    let attribute_reader_state = AttributeReaderState::new(Arc::clone(&attribute_read_repository));
    let attribute_validator = Arc::new(AttributeValueValidator::new(Arc::clone(
        &attribute_read_repository,
    )));
    let attribute_catalog: Arc<dyn AttributeCatalog> = Arc::new(AttributeCatalogAdapter::new(
        attribute_validator,
        Arc::clone(&attribute_read_repository),
    ));
    let product_type_catalog: Arc<dyn ProductTypeCatalog> = Arc::new(
        ProductTypeCatalogAdapter::new(Arc::clone(&product_type_read_repository)),
    );
    let product_state = ProductState::new(
        product_repository,
        Arc::clone(&product_variant_repository),
        attribute_catalog,
        product_type_catalog,
    );
    let product_type_attribute_catalog: Arc<dyn ProductTypeAttributeCatalog> = Arc::new(
        ProductTypeAttributeCatalogAdapter::new(Arc::clone(&attribute_read_repository)),
    );
    let product_type_state = ProductTypeState::new(
        product_type_repository,
        product_type_attribute_catalog,
        axis_config_repository,
    );
    let product_type_reader_state = ProductTypeReaderState::new(product_type_read_repository);

    let state = AppState::new(
        AppFeatureStates {
            auth: auth_state,
            delivery: delivery_state,
            category: category_state,
            attribute: attribute_state,
            attribute_reader: attribute_reader_state,
            product: product_state,
            product_type: product_type_state,
            product_type_reader: product_type_reader_state,
            inventory_reader: inventory_reader_state,
            inventory_writer: inventory_writer_state,
            order: Some(order_state),
        },
        AppStateOptions {
            admin_api_key: config.admin_api_key.clone(),
            db_pool: Some(readiness_pool),
            request_timeout_secs: config.request_timeout_secs,
            cors_allowed_origins: config.cors_allowed_origins.clone(),
        },
    );

    (
        app_router(state),
        reservation_workflow,
        stock_reservation_expiry,
        pending_order_expiry,
    )
}

async fn run_stock_reservation_expiry_worker(
    expiry: ExpireDueStockReservations,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = interval.tick() => {
                match expiry.execute(ExpireDueStockReservationsRequest {
                    now: chrono::Utc::now(),
                    limit: 100,
                }).await {
                    Ok(result) if result.expired_count > 0 => {
                        tracing::info!(
                            expired_count = result.expired_count,
                            "Expired due inventory stock reservations"
                        );
                    }
                    Ok(_) => {}
                    Err(error) => {
                        tracing::error!(%error, "Inventory stock reservation expiry failed");
                    }
                }
            }
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }

    tracing::info!("Inventory stock reservation expiry worker stopped");
}

async fn run_pending_order_expiry_worker(
    expiry: Arc<ExpirePendingOrders>,
    mut shutdown: watch::Receiver<bool>,
) {
    let mut interval = tokio::time::interval(Duration::from_secs(30));
    interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    loop {
        tokio::select! {
            _ = interval.tick() => {
                match expiry.execute(chrono::Utc::now(), 100).await {
                    Ok(expired) if !expired.is_empty() => {
                        tracing::info!(expired_count = expired.len(), "Expired pending-payment orders");
                    }
                    Ok(_) => {}
                    Err(error) => tracing::error!(%error, "Pending order expiry failed"),
                }
            }
            changed = shutdown.changed() => {
                if changed.is_err() || *shutdown.borrow() {
                    break;
                }
            }
        }
    }

    tracing::info!("Pending order expiry worker stopped");
}

async fn run_order_reservation_worker(
    workflow: Arc<ProcessOrderReservations>,
    mut shutdown: watch::Receiver<bool>,
) {
    loop {
        if *shutdown.borrow() {
            break;
        }

        let delay = match workflow.process_next().await {
            Ok(OrderReservationWorkflowOutcome::NoWork) => Duration::from_secs(1),
            Ok(OrderReservationWorkflowOutcome::Reserved { order_id }) => {
                tracing::info!(%order_id, "Order inventory reservations completed");
                Duration::ZERO
            }
            Ok(OrderReservationWorkflowOutcome::Compensated { order_id }) => {
                tracing::warn!(%order_id, "Order inventory reservations were compensated");
                Duration::ZERO
            }
            Ok(OrderReservationWorkflowOutcome::RetryReady { order_id, reason }) => {
                tracing::warn!(%order_id, %reason, "Order reservation work is ready for retry");
                Duration::from_secs(2)
            }
            Err(error) => {
                tracing::error!(%error, "Order reservation worker failed to process an attempt");
                Duration::from_secs(2)
            }
        };

        if !delay.is_zero() {
            tokio::select! {
                _ = tokio::time::sleep(delay) => {}
                changed = shutdown.changed() => {
                    if changed.is_err() || *shutdown.borrow() {
                        break;
                    }
                }
            }
        }
    }

    tracing::info!("Order reservation worker stopped");
}
