//! The secret of a started agent.

use std::fmt;

/// The length of a token as text: 32 hexadecimal digits
pub(super) const TEXT_LEN: usize = 32;

/// Whoever has it speaks as the agent it was made for. It goes to the agent's environment alone: never an argument,
/// saved, logged or shown. It is worth nothing after the agent's end.
#[derive(Clone)]
pub(super) struct Token([u8; 16]);

impl PartialEq for Token {
    /// Looks at every byte whatever the first ones are, so the time it takes tells nothing about the token
    fn eq(&self, other: &Self) -> bool {
        // Hidden from the optimiser, which could stop at the first difference
        let pairs = self.0.iter().zip(other.0);
        pairs.fold(0, |differs, (a, b)| std::hint::black_box(differs | (a ^ b))) == 0
    }
}

impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Token(hidden)")
    }
}

impl Token {
    /// A new one from the system's random bytes
    pub(super) fn random() -> Result<Token, getrandom::Error> {
        let mut bytes = [0; 16];
        getrandom::fill(&mut bytes)?;
        Ok(Token(bytes))
    }

    pub(super) fn to_text(&self) -> String {
        format!("{:032x}", u128::from_be_bytes(self.0))
    }

    /// The token that `text` is, as [`Token::to_text`] writes it and in no other form
    pub(super) fn parse(text: &str) -> Option<Token> {
        let is_plain = text.len() == TEXT_LEN && text.bytes().all(|b| b.is_ascii_hexdigit());
        let number = u128::from_str_radix(text, 16).ok().filter(|_| is_plain)?;
        Some(Token(number.to_be_bytes()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_read_as_written_and_never_shown() {
        let token = Token::random().unwrap();
        let text = token.to_text();
        assert_eq!(Token::parse(&text), Some(token.clone()));
        assert_ne!(Token::random().unwrap(), token);
        assert!(!format!("{token:?}").contains(&text));
        let signed = format!("+{}", &text[1..]);
        for wrong in ["", &text[1..], &format!("{text}0"), &signed] {
            assert!(Token::parse(wrong).is_none(), "{wrong:?}");
        }
    }
}
