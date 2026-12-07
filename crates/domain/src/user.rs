use crate::error::DomainError;

pub const PASSWORD_MIN_LEN: usize = 12;
pub const PASSWORD_MAX_LEN: usize = 128;

/// Username: 3-32 karakter, huruf kecil/angka/`_`/`-`/`.`.
pub fn validate_username(s: &str) -> Result<(), DomainError> {
    let ok_len = (3..=32).contains(&s.len());
    let ok_chars = s
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || matches!(c, '_' | '-' | '.'));
    if ok_len && ok_chars {
        Ok(())
    } else {
        Err(DomainError::Invalid("username"))
    }
}

pub fn validate_password(s: &str) -> Result<(), DomainError> {
    let n = s.chars().count();
    if (PASSWORD_MIN_LEN..=PASSWORD_MAX_LEN).contains(&n) {
        Ok(())
    } else {
        Err(DomainError::Invalid("password"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn username_rules() {
        assert!(validate_username("admin.01").is_ok());
        assert!(validate_username("ab").is_err());
        assert!(validate_username("Admin").is_err());
        assert!(validate_username("a b c").is_err());
        assert!(validate_username(&"a".repeat(33)).is_err());
    }

    #[test]
    fn password_rules() {
        assert!(validate_password("short").is_err());
        assert!(validate_password("panjang-cukup-123").is_ok());
        assert!(validate_password(&"x".repeat(129)).is_err());
    }
}
