use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel::sql_types::{Bool, Integer, Nullable, Text, Timestamptz, Uuid as SqlUuid, Varchar};
use uuid::Uuid;

#[derive(Debug, QueryableByName)]
pub struct CategoryTreeRow {
    #[diesel(sql_type = SqlUuid)]
    pub id: Uuid,

    #[diesel(sql_type = Text)]
    pub title_fa: String,

    #[diesel(sql_type = Text)]
    pub title_en: String,

    #[diesel(sql_type = Varchar)]
    pub slug: String,

    #[diesel(sql_type = Nullable<Text>)]
    pub description: Option<String>,

    #[diesel(sql_type = Nullable<SqlUuid>)]
    pub parent_id: Option<Uuid>,

    #[diesel(sql_type = Integer)]
    pub sort: i32,

    #[diesel(sql_type = Integer)]
    pub depth: i32,

    #[diesel(sql_type = Bool)]
    pub is_cycle: bool,

    #[diesel(sql_type = Timestamptz)]
    pub created_at: DateTime<Utc>,

    #[diesel(sql_type = Timestamptz)]
    pub updated_at: DateTime<Utc>,
}
