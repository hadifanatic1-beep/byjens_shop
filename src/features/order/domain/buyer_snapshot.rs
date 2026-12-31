use super::error::OrderDomainError;

const NAME_MAX: usize = 160;
const EMAIL_MAX: usize = 254;
const PHONE_MAX: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BuyerSnapshot {
    name: String,
    email: String,
    phone: Option<String>,
}

impl BuyerSnapshot {
    pub fn new(
        name: impl Into<String>,
        email: impl Into<String>,
        phone: Option<String>,
    ) -> std::result::Result<Self, OrderDomainError> {
        let name = name.into().trim().to_owned();
        let email = email.into().trim().to_ascii_lowercase();
        let phone = phone
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());

        if name.is_empty() || name.chars().count() > NAME_MAX {
            return Err(OrderDomainError::InvalidBuyerName);
        }
        if email.is_empty()
            || email.len() > EMAIL_MAX
            || !email.contains('@')
            || email.starts_with('@')
            || email.ends_with('@')
        {
            return Err(OrderDomainError::InvalidBuyerEmail);
        }
        if phone
            .as_ref()
            .is_some_and(|value| value.chars().count() > PHONE_MAX)
        {
            return Err(OrderDomainError::InvalidBuyerPhone);
        }

        Ok(Self { name, email, phone })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn email(&self) -> &str {
        &self.email
    }

    pub fn phone(&self) -> Option<&str> {
        self.phone.as_deref()
    }
}
