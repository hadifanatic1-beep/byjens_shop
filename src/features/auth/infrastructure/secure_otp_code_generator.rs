//! Production-grade random OTP code generation.

use crate::features::auth::{application::ports::OtpCodeGenerator, domain::OtpCode};

#[derive(Debug, Default, Clone, Copy)]
pub struct SecureOtpCodeGenerator;

impl OtpCodeGenerator for SecureOtpCodeGenerator {
    fn generate(&self) -> OtpCode {
        OtpCode::generate()
    }
}
