//! The wire format of the original's PROTOCOL.md. Plain std, so it can be tested on its own.

pub const CUSTOM_PAYLOAD: &str = "minecraft:custom_payload";
pub const REGISTER: &str = "minecraft:register";
pub const VERSION: &str = "marlowcrystal:version";
pub const CHALLENGE: &str = "marlowcrystal:challenge";
pub const CHALLENGE_RESPONSE: &str = "marlowcrystal:challenge_response";
pub const OPT_OUT: &str = "marlowcrystal:opt_out";
pub const OPT_OUT_ACK: &str = "marlowcrystal:opt_out_ack";

/// The original's version this port follows, so servers can reason about its behaviour.
const MAJOR: i32 = 2;
const MINOR: i32 = 0;
const PATCH: i32 = 1;
const SNAPSHOT: bool = false;
/// 0 is Fabric and 1 NeoForge; claiming either would be untrue.
const LOADER: i32 = 2;
/// Unknown: the build does not give the mod its commit.
const COMMIT: &str = "";
const DIRTY: bool = false;
/// 2026-12-28T00:00:00Z. A constant, as mods may not have a build script.
const BUILD_TIMESTAMP_MS: i64 = 1_798_416_000_000;

#[derive(Debug, PartialEq, Eq)]
pub enum Incoming {
    OptOut,
    Challenge(i32),
    /// One of our channels with a body the original could not decode.
    Malformed,
}

/// `None` for a channel that is not ours.
pub fn decode(channel: &str, data: &[u8]) -> Option<Incoming> {
    match channel {
        // The body is defined as empty, but a server that sends bytes still means "disable".
        OPT_OUT => Some(Incoming::OptOut),
        CHALLENGE => Some(match <[u8; 4]>::try_from(data) {
            Ok(bytes) => Incoming::Challenge(i32::from_be_bytes(bytes)),
            Err(_) => Incoming::Malformed,
        }),
        _ => None,
    }
}

fn write_var_int(out: &mut Vec<u8>, value: i32) {
    let mut rest = value as u32;
    while rest >= 0x80 {
        out.push(rest as u8 | 0x80);
        rest >>= 7;
    }
    out.push(rest as u8);
}

fn write_string(out: &mut Vec<u8>, value: &str) {
    write_var_int(out, value.len() as i32);
    out.extend_from_slice(value.as_bytes());
}

pub fn version() -> Vec<u8> {
    let mut out = Vec::new();
    write_var_int(&mut out, MAJOR);
    write_var_int(&mut out, MINOR);
    write_var_int(&mut out, PATCH);
    out.push(u8::from(SNAPSHOT));
    write_var_int(&mut out, LOADER);
    write_string(&mut out, COMMIT);
    out.push(u8::from(DIRTY));
    out.extend_from_slice(&BUILD_TIMESTAMP_MS.to_be_bytes());
    out
}

pub fn challenge_response(id: i32) -> Vec<u8> {
    id.to_be_bytes().to_vec()
}

/// The channels we listen on, 0-separated as `minecraft:register` wants them.
/// A Paper server drops plugin messages for channels the client never announced.
pub fn register() -> Vec<u8> {
    [CHALLENGE, OPT_OUT].join("\0").into_bytes()
}

/// The body of a serverbound `minecraft:custom_payload` packet: channel, then the raw bytes.
pub fn custom_payload(channel: &str, data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    write_string(&mut out, channel);
    out.extend_from_slice(data);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn version_bytes() {
        assert_eq!(
            version(),
            [2, 0, 1, 0, 2, 0, 0, 0x00, 0x00, 0x01, 0xA2, 0xB9, 0xF2, 0x64, 0x00]
        );
    }

    #[test]
    fn var_ints() {
        for (value, bytes) in [
            (0, &[0x00][..]),
            (127, &[0x7F]),
            (128, &[0x80, 0x01]),
            (300, &[0xAC, 0x02]),
            (-1, &[0xFF, 0xFF, 0xFF, 0xFF, 0x0F]),
        ] {
            let mut out = Vec::new();
            write_var_int(&mut out, value);
            assert_eq!(out, bytes, "{value}");
        }
    }

    #[test]
    fn challenge_round_trip() {
        assert_eq!(
            decode(CHALLENGE, &[0x80, 0, 0, 1]),
            Some(Incoming::Challenge(i32::MIN + 1))
        );
        assert_eq!(challenge_response(i32::MIN + 1), [0x80, 0, 0, 1]);
        assert_eq!(challenge_response(-2), [0xFF, 0xFF, 0xFF, 0xFE]);
    }

    #[test]
    fn malformed_challenge_does_not_panic() {
        for data in [&[][..], &[1], &[1, 2, 3], &[1, 2, 3, 4, 5]] {
            assert_eq!(decode(CHALLENGE, data), Some(Incoming::Malformed));
        }
    }

    #[test]
    fn opt_out_and_other_channels() {
        assert_eq!(decode(OPT_OUT, &[]), Some(Incoming::OptOut));
        assert_eq!(decode(OPT_OUT, &[0]), Some(Incoming::OptOut));
        assert_eq!(decode(OPT_OUT_ACK, &[]), None);
        assert_eq!(decode("minecraft:brand", &[]), None);
    }

    #[test]
    fn register_body() {
        assert_eq!(register(), b"marlowcrystal:challenge\0marlowcrystal:opt_out");
    }

    #[test]
    fn custom_payload_body() {
        assert_eq!(custom_payload("a:b", &[9, 8]), [3, b'a', b':', b'b', 9, 8]);
        assert_eq!(custom_payload(OPT_OUT_ACK, &[])[0] as usize, OPT_OUT_ACK.len());
    }
}
