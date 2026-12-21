use diesel::prelude::*;
use diesel::sql_types::Bool;

#[derive(Debug, QueryableByName)]
pub struct CategoryHierarchyCheckRow {
    #[diesel(sql_type = Bool)]
    pub would_create_cycle: bool,

    #[diesel(sql_type = Bool)]
    pub existing_cycle_detected: bool,
}
