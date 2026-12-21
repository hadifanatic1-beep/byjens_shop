use diesel::prelude::*;
use diesel::sql_types::Integer;

#[derive(Debug, QueryableByName)]
pub struct AdvisoryLockRow {
    #[diesel(sql_type = Integer)]
    #[allow(dead_code)]
    pub acquired: i32,
}
