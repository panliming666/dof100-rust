//! Live stream framing matching C# dev Wire.cs and GameServer.Transport.cs.
//! Packet integrity and the channel byte transform establish no account identity.
use crate::{Direction, MAX_FRAME_LENGTH, MessageKey, WireError, checksum, parse_exact};
use std::io::{self, Read, Write};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeClientPacket {
    pub key: MessageKey,
    pub sequence: u16,
    pub body: Vec<u8>,
}

/// Match Wire.DecodeClient: validate the transmitted checksum before applying
/// the class0/op1 channel transform. A class1/op1 login body is left unchanged.
pub fn decode_native_client_packet(bytes: &[u8]) -> Result<NativeClientPacket, WireError> {
    let frame = parse_exact(Direction::ClientToServer, bytes)?;
    if checksum(&bytes[11..]) != u32::from_le_bytes(frame.integrity_field()) {
        return Err(WireError::InvalidChecksum);
    }
    let mut body = frame.body().to_vec();
    if frame.key()
        == (MessageKey {
            class: 0,
            opcode: 1,
        })
    {
        for byte in &mut body {
            *byte = byte.rotate_right(2) ^ 0xb5;
        }
    }
    Ok(NativeClientPacket {
        key: frame.key(),
        sequence: frame.sequence(),
        body,
    })
}

/// Match Wire.EncodeServer. For compressed notifications, the caller supplies
/// the already encoded compressed body, as C# does. Its special header uses
/// integrity=1 and sequence=0. No compression is inferred from body content.
pub fn encode_native_server_packet(
    key: MessageKey,
    sequence: u16,
    body: &[u8],
    compressed: bool,
) -> Result<Vec<u8>, WireError> {
    if body.len() > MAX_FRAME_LENGTH - 16 {
        return Err(WireError::FrameTooLarge);
    }
    if compressed && key.class != 0 {
        return Err(WireError::UnsupportedExtension);
    }
    let mut frame = vec![0; 16 + body.len()];
    frame[0] = key.class;
    frame[1..3].copy_from_slice(&key.opcode.to_le_bytes());
    let length = frame.len() as i32;
    frame[3..7].copy_from_slice(&length.to_le_bytes());
    frame[11..13].copy_from_slice(&sequence.to_le_bytes());
    frame[16..].copy_from_slice(body);
    if key
        == (MessageKey {
            class: 0,
            opcode: 1,
        })
    {
        for byte in &mut frame[16..] {
            *byte = (*byte ^ 0xb5).rotate_left(2);
        }
    }
    if compressed {
        frame[11..16].fill(0);
        frame[15] = 1;
        frame[7..11].copy_from_slice(&1u32.to_le_bytes());
    } else {
        let integrity = checksum(&frame[11..]);
        frame[7..11].copy_from_slice(&integrity.to_le_bytes());
    }
    Ok(frame)
}

/// Read exactly one C# client packet without absorbing the next packet.
/// Clean EOF is None; partial header/body, invalid lengths and bad checksums
/// are errors. Length is bounded before allocating the body.
pub fn read_native_client_packet<R: Read>(
    reader: &mut R,
) -> io::Result<Option<NativeClientPacket>> {
    let mut header = [0; 13];
    loop {
        match reader.read(&mut header[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error),
        }
    }
    reader.read_exact(&mut header[1..])?;
    let length = i32::from_le_bytes(header[3..7].try_into().expect("fixed header"));
    let length = usize::try_from(length).map_err(|_| invalid(WireError::InvalidLength))?;
    if length < header.len() {
        return Err(invalid(WireError::InvalidLength));
    }
    if length > MAX_FRAME_LENGTH {
        return Err(invalid(WireError::FrameTooLarge));
    }
    let mut bytes = vec![0; length];
    bytes[..header.len()].copy_from_slice(&header);
    reader.read_exact(&mut bytes[header.len()..])?;
    decode_native_client_packet(&bytes)
        .map(Some)
        .map_err(invalid)
}

fn invalid(error: WireError) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

/// One connection's serialized writer. Ordinary responses advance the native
/// u16 sequence with the same wrap behavior as C#; compressed responses do not.
/// Any failed frame/write permanently closes this writer's publication path.
pub struct NativeServerWriter<W> {
    writer: W,
    sequence: u16,
    failed: bool,
}
impl<W: Write> NativeServerWriter<W> {
    pub fn new(writer: W) -> Self {
        Self {
            writer,
            sequence: 0,
            failed: false,
        }
    }
    pub fn next_sequence(&self) -> u16 {
        self.sequence
    }
    pub fn failed(&self) -> bool {
        self.failed
    }
    pub fn write_packet(
        &mut self,
        key: MessageKey,
        body: &[u8],
        compressed: bool,
    ) -> io::Result<()> {
        if self.failed {
            return Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "native output is closed",
            ));
        }
        let sequence = if compressed {
            0
        } else {
            let value = self.sequence;
            self.sequence = self.sequence.wrapping_add(1);
            value
        };
        let result = encode_native_server_packet(key, sequence, body, compressed)
            .map_err(invalid)
            .and_then(|bytes| self.writer.write_all(&bytes));
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    pub fn into_inner(self) -> W {
        self.writer
    }
}
