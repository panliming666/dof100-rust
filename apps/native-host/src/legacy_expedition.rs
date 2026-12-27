//! Source C433 reads the old expedition window only. The original server
//! has no active expeditions or rewards behind this query.
pub fn response(admitted: bool, body: &[u8]) -> &'static [u8] {
    if !admitted || !(2..=7).contains(&body.len()) || usize::from(body[0]) != body.len() - 1 {
        return &[0, 20, 0];
    }
    let mut seen = 0u8;
    for &area in &body[1..] {
        if !(1..=6).contains(&area) || seen & (1 << area) != 0 {
            return &[0, 20, 0];
        }
        seen |= 1 << area;
    }
    &[1, 0]
}

pub fn publish(
    admitted: bool,
    body: &[u8],
    mut send: impl FnMut(&[u8]) -> std::io::Result<()>,
) -> std::io::Result<()> {
    send(response(admitted, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn all_ordered_region_sets_and_invalid_single_regions() {
        fn visit(regions: &mut Vec<u8>, count: &mut usize) {
            if !regions.is_empty() {
                let mut body = vec![regions.len() as u8];
                body.extend(regions.iter());
                assert_eq!(response(true, &body), [1, 0]);
                assert_eq!(response(false, &body), [0, 20, 0]);
                *count += 1;
            }
            for area in 1..=6 {
                if regions.contains(&area) {
                    continue;
                }
                regions.push(area);
                visit(regions, count);
                regions.pop();
            }
        }
        let mut count = 0;
        visit(&mut Vec::new(), &mut count);
        assert_eq!(count, 1956);
        for area in 0..=u8::MAX {
            assert_eq!(
                response(true, &[1, area]),
                if (1..=6).contains(&area) {
                    &[1, 0][..]
                } else {
                    &[0, 20, 0][..]
                }
            );
        }
    }

    #[test]
    fn both_reply_shapes_have_one_send_boundary_no_fallback() {
        for (admitted, body) in [
            (true, &[1, 3][..]),
            (true, &[2, 3, 3][..]),
            (false, &[1, 3][..]),
        ] {
            let mut attempts = 0;
            let err = publish(admitted, body, |sent| {
                attempts += 1;
                assert_eq!(sent, response(admitted, body));
                Err(std::io::Error::other("expedition query send fault"))
            });
            assert!(err.is_err());
            assert_eq!(attempts, 1);
        }
    }
}
