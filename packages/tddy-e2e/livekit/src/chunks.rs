//! Messages larger than one data packet.
//!
//! A packet that starts with a zero byte is a part of a message: after it come the message id, the number of parts and the
//! index of this one, each a little-endian `u32`, then the bytes. Any other packet is a whole message.

const MARK: u8 = 0;
const HEADER: usize = 13;

/// Puts the parts of one sender's messages together. The channel is ordered, so the parts of a message arrive in a row.
#[derive(Debug, Default)]
pub(crate) struct Reassembler {
    message_id: u32,
    parts: u32,
    bytes: Vec<u8>,
}

impl Reassembler {
    /// The message this packet completes, if it does.
    pub(crate) fn accept(&mut self, packet: Vec<u8>) -> Result<Option<Vec<u8>>, String> {
        if packet.first() != Some(&MARK) {
            return Ok(Some(packet));
        }
        if packet.len() < HEADER {
            return Err(format!("a part of {} bytes has no header", packet.len()));
        }
        let number = |at: usize| {
            u32::from_le_bytes([packet[at], packet[at + 1], packet[at + 2], packet[at + 3]])
        };
        let (message_id, total, index) = (number(1), number(5), number(9));
        if index == 0 {
            *self = Self {
                message_id,
                ..Self::default()
            };
        }
        if message_id != self.message_id || index != self.parts {
            return Err(format!(
                "part {index} of message {message_id} came after {} parts of message {}",
                self.parts, self.message_id
            ));
        }
        self.bytes.extend_from_slice(&packet[HEADER..]);
        self.parts += 1;
        if self.parts < total {
            return Ok(None);
        }
        Ok(Some(std::mem::take(self).bytes))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    fn part(message_id: u32, total: u32, index: u32, bytes: &[u8]) -> Vec<u8> {
        let mut packet = vec![MARK];
        for number in [message_id, total, index] {
            packet.extend(number.to_le_bytes());
        }
        packet.extend(bytes);
        packet
    }

    #[test]
    fn a_packet_without_the_mark_is_a_whole_message() {
        assert_eq!(
            Reassembler::default().accept(b"\x08hi".to_vec()),
            Ok(Some(b"\x08hi".to_vec()))
        );
    }

    #[test]
    fn a_message_is_whole_with_its_last_part() {
        // Given
        let mut packets = Reassembler::default();

        // When
        let first = packets.accept(part(7, 2, 0, b"one "));
        let last = packets.accept(part(7, 2, 1, b"two"));
        let next = packets.accept(part(8, 1, 0, b"three"));

        // Then
        assert_eq!(first, Ok(None));
        assert_eq!(last, Ok(Some(b"one two".to_vec())));
        assert_eq!(next, Ok(Some(b"three".to_vec())));
    }

    #[test]
    fn a_missing_part_is_an_error() {
        // Given
        let mut packets = Reassembler::default();
        packets.accept(part(7, 3, 0, b"one ")).unwrap();

        // When
        let skipped = packets.accept(part(7, 3, 2, b"three"));

        // Then
        assert_eq!(
            skipped,
            Err("part 2 of message 7 came after 1 parts of message 7".to_string())
        );
    }
}
