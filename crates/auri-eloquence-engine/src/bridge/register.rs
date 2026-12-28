//! Translated from `src/eci/api/eci_register.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

const REFUSED: i32 = -1;

/// C: `src/eci/api/eci_register.c`, `registerLanguage`.
pub fn registerLanguage(m: &mut Machine, d: Ref, va: &[i32]) -> R<i32> {
    let _ = (m, d, va);
    Ok(REFUSED)
}

/// C: `src/eci/api/eci_register.c`, `registerPhoneme`.
pub fn registerPhoneme(m: &mut Machine, d: Ref, va: &[i32]) -> R<i32> {
    let _ = (m, d, va);
    Ok(REFUSED)
}

/// C: `src/eci/api/eci_register.c`, `registerVoice`.
pub fn registerVoice(m: &mut Machine, d: Ref, va: &[i32]) -> R<i32> {
    let _ = (m, d, va);
    Ok(REFUSED)
}

/// C: `src/eci/api/eci_register.c`, `registerSAPIVoice`.
pub fn registerSAPIVoice(m: &mut Machine, d: Ref, va: &[i32]) -> R<i32> {
    let _ = (m, d, va);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registering_is_refused_except_sapi() {
        let mut m = Machine::new();
        assert_eq!(registerLanguage(&mut m, 0, &[1, 2]).unwrap(), -1);
        assert_eq!(registerPhoneme(&mut m, 0, &[]).unwrap(), -1);
        assert_eq!(registerVoice(&mut m, 0, &[3]).unwrap(), -1);
        assert_eq!(registerSAPIVoice(&mut m, 0, &[]).unwrap(), 0);
    }
}
