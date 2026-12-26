use dof100_wire::{
    MAX_FRAME_LENGTH, MessageKey, NativeServerWriter, WireError, checksum,
    decode_native_client_packet, encode_native_server_packet, read_native_client_packet,
};
use std::io::{self, Cursor, Read, Write};

fn client(key: MessageKey, sequence: u16, body: &[u8]) -> Vec<u8> {
    let mut bytes = vec![0; 13 + body.len()];
    bytes[0] = key.class;
    bytes[1..3].copy_from_slice(&key.opcode.to_le_bytes());
    let length = bytes.len() as i32;
    bytes[3..7].copy_from_slice(&length.to_le_bytes());
    bytes[11..13].copy_from_slice(&sequence.to_le_bytes());
    bytes[13..].copy_from_slice(body);
    let crc = checksum(&bytes[11..]);
    bytes[7..11].copy_from_slice(&crc.to_le_bytes());
    bytes
}

#[test]
fn ordinary_login_and_channel_op1_have_different_body_rules() {
    let login = MessageKey {
        class: 1,
        opcode: 1,
    };
    let body = [0, 1, 0x80, 0xff];
    assert_eq!(
        decode_native_client_packet(&client(login, 91, &body))
            .unwrap()
            .body,
        body
    );
    // Independent literal channel transform for [0,1,128,255].
    let channel = MessageKey {
        class: 0,
        opcode: 1,
    };
    let packet = client(channel, 92, &[0xd6, 0xd2, 0xd4, 0x29]);
    let decoded = decode_native_client_packet(&packet).unwrap();
    assert_eq!(decoded.key, channel);
    assert_eq!(decoded.sequence, 92);
    assert_eq!(decoded.body, body);
    let mut corrupt = packet;
    corrupt[13] ^= 1;
    assert_eq!(
        decode_native_client_packet(&corrupt),
        Err(WireError::InvalidChecksum)
    );
}

struct Bytewise<R>(R);
impl<R: Read> Read for Bytewise<R> {
    fn read(&mut self, bytes: &mut [u8]) -> io::Result<usize> {
        let end = bytes.len().min(1);
        self.0.read(&mut bytes[..end])
    }
}

#[test]
fn fragmented_stream_keeps_packet_boundaries_and_clean_eof() {
    let key = MessageKey {
        class: 1,
        opcode: 4,
    };
    let first = client(key, 8, &[0, 0]);
    let second = client(key, 9, &[1, 0, 7]);
    let mut stream = Bytewise(Cursor::new([first, second].concat()));
    let a = read_native_client_packet(&mut stream).unwrap().unwrap();
    let b = read_native_client_packet(&mut stream).unwrap().unwrap();
    assert_eq!((a.sequence, a.body), (8, vec![0, 0]));
    assert_eq!((b.sequence, b.body), (9, vec![1, 0, 7]));
    assert_eq!(read_native_client_packet(&mut stream).unwrap(), None);
}

#[test]
fn partial_header_body_and_unbounded_lengths_fail() {
    let packet = client(
        MessageKey {
            class: 1,
            opcode: 8,
        },
        0,
        &[1, 2, 3],
    );
    for cut in 1..packet.len() {
        let error = read_native_client_packet(&mut Cursor::new(&packet[..cut])).unwrap_err();
        assert_eq!(error.kind(), io::ErrorKind::UnexpectedEof);
    }
    for length in [-1, 0, 12, MAX_FRAME_LENGTH as i32 + 1] {
        let mut header = [0; 13];
        header[3..7].copy_from_slice(&length.to_le_bytes());
        assert_eq!(
            read_native_client_packet(&mut Cursor::new(header))
                .unwrap_err()
                .kind(),
            io::ErrorKind::InvalidData
        );
    }
}

#[test]
fn compressed_notification_does_not_consume_ordinary_sequence() {
    let key = MessageKey {
        class: 0,
        opcode: 342,
    };
    let mut writer = NativeServerWriter::new(Vec::new());
    writer.write_packet(key, &[10], false).unwrap();
    writer.write_packet(key, &[20], true).unwrap();
    writer.write_packet(key, &[30], false).unwrap();
    assert_eq!(writer.next_sequence(), 2);
    let bytes = writer.into_inner();
    assert_eq!(&bytes[11..13], &[0, 0]);
    assert_eq!(&bytes[17 + 7..17 + 16], &[1, 0, 0, 0, 0, 0, 0, 0, 1]);
    assert_eq!(&bytes[34 + 11..34 + 13], &[1, 0]);
}

struct Disconnect {
    writes: usize,
}
impl Write for Disconnect {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        self.writes += 1;
        Err(io::Error::new(io::ErrorKind::BrokenPipe, "disconnected"))
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn failed_publication_permanently_stops_that_writer() {
    let key = MessageKey {
        class: 1,
        opcode: 4,
    };
    let mut writer = NativeServerWriter::new(Disconnect { writes: 0 });
    assert!(writer.write_packet(key, &[1], false).is_err());
    assert!(writer.failed());
    assert!(writer.write_packet(key, &[1], false).is_err());
    assert_eq!(writer.next_sequence(), 1);
    assert_eq!(writer.into_inner().writes, 1);
}

#[test]
fn sequence_wrap_and_output_bounds_match_the_native_writer() {
    let key = MessageKey {
        class: 1,
        opcode: 8,
    };
    let mut writer = NativeServerWriter::new(io::sink());
    for _ in 0..=u16::MAX {
        writer.write_packet(key, &[], false).unwrap();
    }
    assert_eq!(writer.next_sequence(), 0);
    assert_eq!(
        encode_native_server_packet(key, 0, &vec![0; MAX_FRAME_LENGTH - 15], false),
        Err(WireError::FrameTooLarge)
    );
    assert_eq!(
        encode_native_server_packet(key, 0, &[], true),
        Err(WireError::UnsupportedExtension)
    );
}

fn unhex(text: &str) -> Vec<u8> {
    assert_eq!(text.len() % 2, 0);
    (0..text.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&text[i..i + 2], 16).unwrap())
        .collect()
}

#[test]
#[ignore = "requires actual pinned C# Wire.cs oracle; run explicitly in GitHub Actions"]
fn exact_csharp_dev_frames() {
    let path =
        std::env::var("DOF100_CSHARP_TRANSPORT_VECTORS").expect("actual C# oracle output path");
    let rows = std::fs::read_to_string(path).unwrap();
    let mut count = 0;
    for row in rows.lines() {
        let fields: Vec<_> = row.split('\t').collect();
        assert_eq!(fields.len(), 7);
        let key = MessageKey {
            class: fields[1].parse().unwrap(),
            opcode: fields[2].parse().unwrap(),
        };
        let sequence = fields[3].parse().unwrap();
        let compressed = fields[4] == "1";
        let body = unhex(fields[5]);
        let raw = unhex(fields[6]);
        match fields[0] {
            "S2C" => assert_eq!(
                encode_native_server_packet(key, sequence, &body, compressed).unwrap(),
                raw
            ),
            "C2S" => {
                let decoded = decode_native_client_packet(&raw).unwrap();
                assert_eq!(
                    (decoded.key, decoded.sequence, decoded.body),
                    (key, sequence, body)
                );
            }
            _ => panic!("unrecognized source vector"),
        }
        count += 1;
    }
    assert_eq!(count, 16, "all source cases must actually run");
}
