use super::*;

impl ClearCounter {
    pub(super) fn feed_bytewise(&mut self, bytes: &[u8]) {
        for &b in bytes {
            self.state = match (self.state, b) {
                (_, 0x1b) => 1,
                (1, b'[') => 2,
                (2, b'2' | b'3') => 3,
                (1, b'c') | (3, b'J') => {
                    self.count += 1;
                    0
                }
                _ => 0,
            };
        }
    }
}
