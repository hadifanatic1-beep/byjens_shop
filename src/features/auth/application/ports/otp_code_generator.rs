//! OTP code generation policy, kept behind an application port.

use crate::features::auth::domain::OtpCode;

pub trait OtpCodeGenerator: Send + Sync {
    fn generate(&self) -> OtpCode;
}
