use dof100_domain::native_binding_text::{BindingText, BindingTextError as E};

fn accepts_exact(bytes: &[u8]) {
    let accepted = BindingText::parse(bytes).unwrap();
    assert_eq!(accepted.as_bytes(), bytes);
    assert_eq!(accepted.as_bytes().as_ptr(), bytes.as_ptr());
}

fn line(value: &[u8]) -> Vec<u8> {
    let mut bytes = b"ATTACK\t".to_vec();
    bytes.extend_from_slice(value);
    bytes.push(b'\n');
    bytes
}

#[test]
fn original_decimal_syntax_is_accepted_without_range_or_normalization() {
    accepts_exact(b"ATTACK\t45\nJUMP\t46\n");
    for value in [
        &b"0"[..],
        b"-1",
        b"+45",
        b"00045",
        b" 45 ",
        b"2147483648",
        b"99999999999999999999",
        b"45\r",
        b"\x0b\r -0\x0c\r ",
    ] {
        accepts_exact(&line(value));
    }
}

#[test]
fn original_non_decimal_and_empty_values_are_rejected() {
    for value in [
        &b"x"[..],
        b" ",
        b"+",
        b"-",
        b"12x",
        b"0x20",
        b"1.5",
        b"1 2",
        b"12-3",
        b"",
        b"+ 45",
        b"--1",
        b"1\r2",
        b"\x0b\x0c",
        b"\xc2\xa045",
        b"\xef\xbc\x91",
    ] {
        assert!(BindingText::parse(&line(value)).is_err(), "{value:?}");
    }
}

#[test]
fn each_row_requires_one_tab_nonempty_name_and_final_lf() {
    for bytes in [
        &b"ATTACK\t99"[..],
        b"ATTACK\t99\nJUMP\t12",
        b"ATTACK\t\t45\n",
        b"\t45\n",
        b"ATTACK\t45\0\n",
        b"ATTACK 45\n",
        b"ATTACK\t\n",
        b"\n",
        b"ATTACK\t45\n\n",
        b"ATTACK\t45\t\n",
        b"AT\0TACK\t45\n",
    ] {
        assert!(BindingText::parse(bytes).is_err(), "{bytes:?}");
    }
    assert_eq!(
        BindingText::parse(b"ATTACK\t99"),
        Err(E::MissingLineTerminator)
    );
    assert_eq!(BindingText::parse(b"ATTACK\t45\0\n"), Err(E::ContainsNul));
    assert_eq!(BindingText::parse(b"\t45\n"), Err(E::InvalidRow));
    assert_eq!(BindingText::parse(b"ATTACK\t+\n"), Err(E::InvalidDecimal));
}

#[test]
fn exact_original_byte_length_bound_and_opaque_name_bytes() {
    assert_eq!(BindingText::parse(b""), Err(E::InvalidLength));
    let mut limit = b"A\t".to_vec();
    limit.resize(BindingText::LENGTH_LIMIT - 2, b'9');
    limit.push(b'\n');
    assert_eq!(limit.len(), 1399);
    accepts_exact(&limit);
    limit.insert(limit.len() - 1, b'9');
    assert_eq!(limit.len(), 1400);
    assert_eq!(BindingText::parse(&limit), Err(E::InvalidLength));

    // Names are nonempty raw bytes, not decoded strings or a key vocabulary.
    accepts_exact(b"\xff\x01\r\t0001\n");
    accepts_exact(b" \t1\n \t2\n");
    accepts_exact(b"A\t1\nA\t2\n");
}
