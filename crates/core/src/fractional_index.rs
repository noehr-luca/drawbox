//! Appending keys in Excalidraw's fractional index format
//! (<https://github.com/rocicorp/fractional-indexing>, base62 digits).
//! Only the "after the last element" case is needed here; Excalidraw
//! repairs any index it considers invalid when it loads a file.

const DIGITS: &[u8] = b"0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

fn integer_length(head: u8) -> Option<usize> {
    match head {
        b'a'..=b'z' => Some((head - b'a') as usize + 2),
        b'A'..=b'Z' => Some((b'Z' - head) as usize + 2),
        _ => None,
    }
}

/// Is `key` a well-formed fractional index?
pub fn is_valid(key: &str) -> bool {
    let b = key.as_bytes();
    let Some(&head) = b.first() else { return false };
    let Some(len) = integer_length(head) else {
        return false;
    };
    if b.len() < len || !b.iter().all(|c| DIGITS.contains(c)) {
        return false;
    }
    // The smallest integer ("A000...") is reserved, and the fractional
    // part must not end with '0'.
    let frac = &b[len..];
    !(frac.last() == Some(&b'0'))
}

fn increment_integer(int: &[u8]) -> Option<Vec<u8>> {
    let head = int[0];
    let mut digs: Vec<u8> = int[1..].to_vec();
    let mut carry = true;
    for d in digs.iter_mut().rev() {
        let pos = DIGITS.iter().position(|c| c == d)? + 1;
        if pos == DIGITS.len() {
            *d = b'0';
        } else {
            *d = DIGITS[pos];
            carry = false;
            break;
        }
    }
    if carry {
        if head == b'Z' {
            return Some(b"a0".to_vec());
        }
        if head == b'z' {
            return None;
        }
        let h = head + 1;
        if h > b'a' {
            digs.push(b'0');
        } else {
            digs.pop();
        }
        let mut out = vec![h];
        out.extend(digs);
        return Some(out);
    }
    let mut out = vec![head];
    out.extend(digs);
    Some(out)
}

/// Midpoint between fractional part `a` and the end of the key space.
fn midpoint_to_end(a: &[u8]) -> Vec<u8> {
    let digit_a = a
        .first()
        .and_then(|c| DIGITS.iter().position(|d| d == c))
        .unwrap_or(0);
    let digit_b = DIGITS.len();
    if digit_b - digit_a > 1 {
        vec![DIGITS[(digit_a + digit_b).div_ceil(2)]]
    } else {
        let mut out = vec![DIGITS[digit_a]];
        out.extend(midpoint_to_end(a.get(1..).unwrap_or(&[])));
        out
    }
}

/// A key that sorts after `last` (or the first key when `last` is None).
pub fn key_after(last: Option<&str>) -> String {
    let Some(a) = last.filter(|k| is_valid(k)) else {
        return "a0".into();
    };
    let b = a.as_bytes();
    let len = integer_length(b[0]).expect("valid key");
    let (int, frac) = b.split_at(len);
    let out = match increment_integer(int) {
        Some(i) => i,
        None => {
            let mut v = int.to_vec();
            v.extend(midpoint_to_end(frac));
            v
        }
    };
    String::from_utf8(out).expect("ascii")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_is_increasing() {
        let mut k = key_after(None);
        assert_eq!(k, "a0");
        let mut seen = vec![k.clone()];
        for _ in 0..200 {
            let next = key_after(Some(&k));
            assert!(next > k, "{next} > {k}");
            assert!(is_valid(&next), "{next}");
            seen.push(next.clone());
            k = next;
        }
        assert_eq!(seen[1], "a1");
        assert_eq!(seen[10], "aA");
        assert_eq!(seen[62], "b00");
    }

    #[test]
    fn after_fractional_key() {
        assert_eq!(key_after(Some("a0V")), "a1");
        assert!(key_after(Some("Zz")).as_str() > "Zz");
    }
}
