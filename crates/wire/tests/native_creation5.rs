use dof100_wire::{NativeCreation5Accepted, NativeCreation5Reply, NativeCreation5Request};

#[test]
fn exact_eight_and_twelve_byte_tails_and_raw_alias() {
    let short = [9, 1, 0, 0, 0, b'A', 0, 0, 255, 0, 1, 0, 0, 0];
    let long = [10, 1, 0, 0, 0, b'B', 0, 0, 0, 0, 0, 0, 255, 0, 1, 0, 0, 0];
    for (body, job, name) in [(short.as_slice(), 9, b'A'), (long.as_slice(), 10, b'B')] {
        let request = NativeCreation5Request::decode(body).unwrap();
        assert_eq!(
            (request.job(), request.raw_branch(), request.name()),
            (job, 1, [name].as_slice())
        );
        for end in 0..body.len() {
            assert!(NativeCreation5Request::decode(&body[..end]).is_err());
        }
        let mut extra = body.to_vec();
        extra.push(0);
        assert!(NativeCreation5Request::decode(&extra).is_err());
    }
    let mut malformed = short;
    for index in [0, 2, 6, 7, 8, 9, 11] {
        malformed.copy_from_slice(&short);
        malformed[index] = 42;
        assert!(NativeCreation5Request::decode(&malformed).is_err());
    }
}

#[test]
fn reply_accepts_only_exact_known_body() {
    let accepted =
        NativeCreation5Reply::Accepted(NativeCreation5Accepted::new(49, b"ABC").unwrap());
    let raw = [1, 49, 0, 3, 0, 0, 0, b'A', b'B', b'C'];
    assert_eq!(accepted.encode(), raw);
    assert_eq!(NativeCreation5Reply::decode(&raw).unwrap(), accepted);
    assert_eq!(NativeCreation5Reply::Rejected20.encode(), [0, 20, 0]);
    assert_eq!(
        NativeCreation5Reply::decode(&[0, 20, 0]).unwrap(),
        NativeCreation5Reply::Rejected20
    );
    assert!(NativeCreation5Reply::decode(&[0, 1, 0]).is_err());
    assert!(NativeCreation5Accepted::new(50, b"A").is_err());
    assert!(NativeCreation5Accepted::new(1, b"").is_err());
    for end in 0..raw.len() {
        assert!(NativeCreation5Reply::decode(&raw[..end]).is_err());
    }
}
