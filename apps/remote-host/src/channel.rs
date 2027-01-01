//! ChannelServer-compatible single ordinary world. Port numbers are local
//! launcher routes, never public TCP listeners.
use super::*;
use aes::{
    Aes128,
    cipher::{BlockEncrypt, KeyInit, generic_array::GenericArray},
};
use flate2::{Compression, write::ZlibEncoder};
use std::io::Write;

const SCRIPT: &str = "[server]\n1\n10 `格兰之森` 22 `[granfloris]` 5 0 0 0 0 0 0 0 0 0 0 `Lv.01~86`\n[/server]\r\n[dungeon]\r\n`[granfloris]` `格兰之森` 3 6 7 8\r\n[/dungeon]\r\n\0";

fn directory(online: u32) -> Vec<u8> {
    let mut v = Vec::new();
    for n in [1u32, 1, 1] {
        v.extend(n.to_le_bytes());
    }
    v.extend(b"#ch.10");
    v.resize(32, 0);
    v.extend(64u32.to_le_bytes());
    v.extend(online.to_le_bytes());
    v.extend(b"127.0.0.1");
    v.resize(72, 0);
    v.extend(u32::from(GAME).to_le_bytes());
    v
}

fn protect(mut bytes: Vec<u8>, key: &[u8; 16]) -> io::Result<Vec<u8>> {
    let cipher = Aes128::new_from_slice(key).expect("fixed channel key length");
    bytes.resize(bytes.len().next_multiple_of(16), 0);
    for chunk in bytes.chunks_exact_mut(16) {
        cipher.encrypt_block(GenericArray::from_mut_slice(chunk));
    }
    let mut z = ZlibEncoder::new(Vec::new(), Compression::fast());
    z.write_all(&bytes)?;
    z.finish()
}

pub async fn serve(stream: &mut Stream, world: &GatewayHost) -> io::Result<()> {
    let now =
        time::OffsetDateTime::now_utc().to_offset(time::UtcOffset::from_hms(8, 0, 0).unwrap());
    let date = format!(
        "{:04}{:02}{:02}000006",
        now.year(),
        u8::from(now.month()),
        now.day()
    );
    let mut key = [0; 16];
    key[..14].copy_from_slice(date.as_bytes());
    for _ in 0..16 {
        let mut h = [0; 11];
        stream.read_exact(&mut h).await?;
        let len = u32::from_le_bytes(h[2..6].try_into().unwrap()) as usize;
        if h[0] != 0 || !(11..=4096).contains(&len) {
            return Err(invalid());
        }
        stream.read_exact(&mut vec![0; len - 11]).await?;
        let data = match h[1] {
            11 => {
                let mut b = vec![0; 36];
                b[4..20].copy_from_slice(&key);
                b
            }
            9 => protect(encoding_rs::GBK.encode(SCRIPT).0.into_owned(), &key)?,
            17 => protect(directory(world.online_count()), &key)?,
            _ => return Err(invalid()),
        };
        let mut reply = [0; 11];
        reply[0] = 124;
        reply[1] = h[1] + 1;
        reply[10] = 1;
        reply[2..6].copy_from_slice(&((data.len() + 11) as u32).to_le_bytes());
        stream.write_all(&reply).await?;
        stream.write_all(&data).await?;
        stream.flush().await?;
        if h[1] == 17 {
            return Ok(());
        }
    }
    Err(invalid())
}
