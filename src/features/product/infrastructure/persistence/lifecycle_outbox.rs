use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel_async::{AsyncPgConnection, RunQueryDsl};
use uuid::Uuid;

use crate::schema::product_sellable_item_outbox;

/// Inserts one immutable lifecycle fact on the caller's Product transaction.
/// The outbox intentionally has no FK to the sellable identity: retirement
/// must survive the owner's cascading delete.
pub(super) async fn enqueue_sellable_item_lifecycle(
    conn: &mut AsyncPgConnection,
    reference: Uuid,
    revision: i16,
    transition: &str,
    occurred_at: DateTime<Utc>,
) -> Result<(), diesel::result::Error> {
    let event_id = Uuid::new_v4();
    let event_type = match transition {
        "registered" => "sellable_item.registered",
        "retired" => "sellable_item.retired",
        _ => return Err(diesel::result::Error::RollbackTransaction),
    };
    let payload = serde_json::json!({
        "event_id": event_id,
        "reference": reference,
        "revision": revision,
        "transition": transition,
        "schema_version": 1,
        "occurred_at": occurred_at,
    });

    diesel::insert_into(product_sellable_item_outbox::table)
        .values((
            product_sellable_item_outbox::id.eq(event_id),
            product_sellable_item_outbox::subject_id.eq(reference),
            product_sellable_item_outbox::subject_revision.eq(revision),
            product_sellable_item_outbox::event_type.eq(event_type),
            product_sellable_item_outbox::schema_version.eq(1_i16),
            product_sellable_item_outbox::payload.eq(payload),
            product_sellable_item_outbox::occurred_at.eq(occurred_at),
            product_sellable_item_outbox::available_at.eq(occurred_at),
            product_sellable_item_outbox::attempts.eq(0_i32),
            product_sellable_item_outbox::claimed_until.eq::<Option<DateTime<Utc>>>(None),
            product_sellable_item_outbox::claim_token.eq::<Option<Uuid>>(None),
            product_sellable_item_outbox::delivered_at.eq::<Option<DateTime<Utc>>>(None),
            product_sellable_item_outbox::dead_lettered_at.eq::<Option<DateTime<Utc>>>(None),
            product_sellable_item_outbox::last_error.eq::<Option<String>>(None),
        ))
        .execute(conn)
        .await?;

    Ok(())
}
