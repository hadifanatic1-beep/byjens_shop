use std::sync::Arc;

use crate::features::order::application::ProcessOrderReservations;

#[derive(Clone)]
pub struct OrderState {
    pub process_reservations: Arc<ProcessOrderReservations>,
}

impl OrderState {
    pub fn new(process_reservations: Arc<ProcessOrderReservations>) -> Self {
        Self {
            process_reservations,
        }
    }
}
