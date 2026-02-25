use bytes::{Buf, BufMut, BytesMut};
use prost::Message;
use sha1::{Digest, Sha1};

use crate::error::{FutuError, Result};

pub const HEADER_FLAG: &[u8; 2] = b"FT";
pub const HEADER_SIZE: usize = 44;

// Protocol IDs
pub const PROTO_ID_INIT_CONNECT: u32 = 1001;
pub const PROTO_ID_GET_GLOBAL_STATE: u32 = 1002;
pub const PROTO_ID_KEEP_ALIVE: u32 = 1004;
pub const PROTO_ID_TRD_GET_ACC_LIST: u32 = 2001;
pub const PROTO_ID_TRD_UNLOCK_TRADE: u32 = 2005;
pub const PROTO_ID_TRD_GET_POSITION_LIST: u32 = 2102;

#[derive(Debug, Clone)]
pub struct ProtoHeader {
    pub proto_id: u32,
    pub proto_fmt_type: u8,
    pub proto_ver: u8,
    pub serial_no: u32,
    pub body_len: u32,
    pub body_sha1: [u8; 20],
}

impl ProtoHeader {
    pub fn encode(&self) -> BytesMut {
        let mut buf = BytesMut::with_capacity(HEADER_SIZE);
        buf.put_slice(HEADER_FLAG);
        buf.put_u32_le(self.proto_id);
        buf.put_u8(self.proto_fmt_type);
        buf.put_u8(self.proto_ver);
        buf.put_u32_le(self.serial_no);
        buf.put_u32_le(self.body_len);
        buf.put_slice(&self.body_sha1);
        buf.put_bytes(0, 8); // reserved
        buf
    }

    pub fn decode(buf: &mut BytesMut) -> Result<Self> {
        if buf.len() < HEADER_SIZE {
            return Err(FutuError::Io(std::io::Error::new(
                std::io::ErrorKind::UnexpectedEof,
                "not enough data for header",
            )));
        }

        let flag = &buf[0..2];
        if flag != HEADER_FLAG {
            return Err(FutuError::InvalidHeaderFlag);
        }
        buf.advance(2);

        let proto_id = buf.get_u32_le();
        let proto_fmt_type = buf.get_u8();
        let proto_ver = buf.get_u8();
        let serial_no = buf.get_u32_le();
        let body_len = buf.get_u32_le();

        let mut body_sha1 = [0u8; 20];
        body_sha1.copy_from_slice(&buf[..20]);
        buf.advance(20);
        buf.advance(8); // reserved

        Ok(ProtoHeader {
            proto_id,
            proto_fmt_type,
            proto_ver,
            serial_no,
            body_len,
            body_sha1,
        })
    }
}

pub fn sha1_hash(data: &[u8]) -> [u8; 20] {
    let mut hasher = Sha1::new();
    hasher.update(data);
    hasher.finalize().into()
}

pub fn build_packet<M: Message>(proto_id: u32, serial_no: u32, msg: &M) -> BytesMut {
    let body = msg.encode_to_vec();
    let body_sha1 = sha1_hash(&body);

    let header = ProtoHeader {
        proto_id,
        proto_fmt_type: 0, // Protobuf
        proto_ver: 0,
        serial_no,
        body_len: body.len() as u32,
        body_sha1,
    };

    let mut packet = header.encode();
    packet.extend_from_slice(&body);
    packet
}

pub fn parse_packet(buf: &mut BytesMut) -> Result<(ProtoHeader, bytes::Bytes)> {
    if buf.len() < HEADER_SIZE {
        return Err(FutuError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "not enough data for header",
        )));
    }

    // Peek at body_len without consuming
    let body_len = u32::from_le_bytes([buf[12], buf[13], buf[14], buf[15]]) as usize;
    let total_len = HEADER_SIZE + body_len;

    if buf.len() < total_len {
        return Err(FutuError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "not enough data for body",
        )));
    }

    let mut header_buf = buf.split_to(HEADER_SIZE).into();
    let header = ProtoHeader::decode(&mut header_buf)?;
    let body = buf.split_to(body_len).freeze();

    // Verify SHA1
    let computed = sha1_hash(&body);
    if computed != header.body_sha1 {
        return Err(FutuError::Sha1Mismatch);
    }

    Ok((header, body))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_header_roundtrip() {
        let header = ProtoHeader {
            proto_id: PROTO_ID_INIT_CONNECT,
            proto_fmt_type: 0,
            proto_ver: 0,
            serial_no: 1,
            body_len: 0,
            body_sha1: sha1_hash(&[]),
        };

        let encoded = header.encode();
        assert_eq!(encoded.len(), HEADER_SIZE);

        let mut buf = encoded;
        let decoded = ProtoHeader::decode(&mut buf).unwrap();
        assert_eq!(decoded.proto_id, PROTO_ID_INIT_CONNECT);
        assert_eq!(decoded.serial_no, 1);
        assert_eq!(decoded.body_len, 0);
    }

    #[test]
    fn test_build_and_parse_packet() {
        use crate::pb::keep_alive;

        let req = keep_alive::Request {
            c2s: keep_alive::C2s { time: 1234567890 },
        };
        let packet = build_packet(PROTO_ID_KEEP_ALIVE, 42, &req);

        let mut buf = BytesMut::from(&packet[..]);
        let (header, body) = parse_packet(&mut buf).unwrap();
        assert_eq!(header.proto_id, PROTO_ID_KEEP_ALIVE);
        assert_eq!(header.serial_no, 42);

        let decoded = keep_alive::Request::decode(body).unwrap();
        assert_eq!(decoded.c2s.time, 1234567890);
    }
}
