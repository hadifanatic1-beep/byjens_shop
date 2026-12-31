use std::{env, error::Error, process::ExitCode, sync::Arc};

use byjens_shop::{
    features::inventory::{
        application::ReconcileStockLedger,
        infrastructure::PostgresStockLedgerReconciliationRepository,
    },
    shared::{database::create_pool, pagination::Pagination},
};

const PAGE_SIZE: u32 = 100;

#[tokio::main]
async fn main() -> Result<ExitCode, Box<dyn Error>> {
    dotenvy::dotenv().ok();
    let database_url = env::var("DATABASE_URL")?;
    let pool = create_pool(&database_url)
        .map_err(|error| std::io::Error::other(format!("Database pool: {error}")))?;
    let repository = Arc::new(PostgresStockLedgerReconciliationRepository::new(pool));
    let reconcile = ReconcileStockLedger::new(repository);

    let mut page_number = 1;
    let mut summary = None;
    let mut issue_count = 0_u64;

    loop {
        let page = reconcile
            .execute(Pagination::new(Some(page_number), Some(PAGE_SIZE)))
            .await?;

        if summary.is_none() {
            summary = Some((
                page.stock_levels_checked,
                page.movements_checked,
                page.issues.total,
            ));
        }

        for issue in &page.issues.items {
            issue_count += 1;
            println!(
                "issue={} item={} warehouse={} movement_sequence={:?} projection_sequence={:?} ledger_sequence={:?} projection_on_hand={:?} ledger_on_hand={:?}",
                issue.code.as_str(),
                issue.inventory_item_id,
                issue.warehouse_id,
                issue.movement_sequence,
                issue.projection_sequence,
                issue.ledger_sequence,
                issue.projection_on_hand,
                issue.ledger_on_hand,
            );
        }

        let total_pages = page
            .issues
            .total
            .div_ceil(u64::from(page.issues.per_page));
        if u64::from(page_number) >= total_pages {
            break;
        }
        page_number += 1;
    }

    let (stock_levels, movements, total_issues) = summary.unwrap_or((0, 0, 0));
    println!(
        "reconciliation_complete stock_levels_checked={stock_levels} movements_checked={movements} issues_found={total_issues} issues_reported={issue_count}"
    );

    if total_issues == 0 {
        Ok(ExitCode::SUCCESS)
    } else {
        Ok(ExitCode::FAILURE)
    }
}
