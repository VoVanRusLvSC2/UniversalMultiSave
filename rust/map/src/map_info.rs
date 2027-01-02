//! Bounded MapInfo reader. Only the player table is needed by the compiler.
type Result<T> = std::result::Result<T, &'static str>;

struct Reader<'a>(&'a [u8]);
impl<'a> Reader<'a> {
    fn take(&mut self, n: usize) -> Result<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n).ok_or("Truncated MapInfo.")?;
        self.0 = rest;
        Ok(head)
    }
    fn word(&mut self) -> Result<u32> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn string(&mut self) -> Result<()> {
        let end = self
            .0
            .iter()
            .position(|&b| b == 0)
            .ok_or("Unterminated MapInfo string.")?;
        self.take(end + 1)?;
        Ok(())
    }
    fn blob(&mut self) -> Result<()> {
        let len = u16::from_le_bytes(self.take(2)?.try_into().unwrap());
        self.take(len.into())?;
        Ok(())
    }

    fn header(&mut self) -> Result<()> {
        if self.take(4)? != b"IpaM" {
            return Err("Unsupported MapInfo version.");
        }
        let version = self.word()?;
        if !matches!(version, 32 | 34 | 38 | 39) {
            return Err("Unsupported MapInfo version.");
        }
        self.take(16)?;
        for _ in 0..2 {
            match self.word()? {
                0 | 1 => (),
                2 => self.string()?,
                _ => return Err("Invalid MapInfo mode."),
            }
        }
        self.string()?;
        self.string()?;
        if version == 39 {
            self.string()?;
        }
        self.take(8)?;
        self.string()?;
        self.string()?;
        self.take(24)?;
        self.string()?;
        self.blob()?;
        self.take(24)?;
        if version == 38 {
            // Only the observed short header with empty extension fields.
            // Never scan for a plausible player count in an unknown layout.
            if self.take(3)? != [0; 3] {
                return Err("Unsupported MapInfo 38 extension.");
            }
            self.take(25)?;
            if self.take(6)? != [0; 6] {
                return Err("Unsupported MapInfo 38 extension.");
            }
        } else if version == 39 {
            self.string()?;
            self.blob()?;
            self.blob()?;
            self.take(25)?;
            let authors = self.word()?;
            if authors > 999 {
                return Err("Invalid author count.");
            }
            for _ in 0..authors {
                self.string()?;
                self.take(12)?;
            }
            self.blob()?;
        } else {
            self.take(29)?;
        }
        Ok(())
    }
}

/// MapInfo permits neutral and computer rows outside the set of human slots.
pub fn human_slots(data: &[u8]) -> Result<Vec<u8>> {
    let mut input = Reader(data);
    input.header()?;
    let count = input.word()?;
    if !(1..=16).contains(&count) {
        return Err("Invalid player count.");
    }
    let mut seats = [None; 17];
    for _ in 0..count {
        let seat = usize::from(input.take(1)?[0]);
        let role = input.word()?;
        if role > 4 || seat >= seats.len() || seats[seat].replace(role).is_some() {
            return Err("Invalid player table.");
        }
        input.take(4)?;
        input.string()?;
        input.take(12)?;
        input.string()?;
    }
    let slots: Vec<_> = seats
        .iter()
        .enumerate()
        .filter_map(|(slot, role)| (*role == Some(1)).then_some(slot as u8))
        .collect();
    if slots.is_empty() || slots.contains(&0) || slots.contains(&16) {
        return Err("Specify human slots from 1 to 15.");
    }
    Ok(slots)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn example(version: u8, rows: &[(u8, u8)]) -> Vec<u8> {
        let mut data = b"IpaM".to_vec();
        data.extend([version, 0, 0, 0]);
        data.extend([0; 16]);
        data.extend([2, 0, 0, 0, b'X', 0, 1, 0, 0, 0]);
        data.extend([0; 2 + 8 + 2 + 24 + 1 + 2 + 24]);
        if version == 39 {
            // Extra header string, variable section, one author and final blob.
            data.extend([0; 1 + 1 + 2 + 2 + 25]);
            data.extend([1, 0, 0, 0, b'Z', 0]);
            data.extend([0; 14]);
        } else if version == 38 {
            data.extend([0; 3]);
            data.extend([0x21; 25]);
            data.extend([0; 6]);
        } else {
            data.extend([0; 29]);
        }
        data.extend((rows.len() as u32).to_le_bytes());
        for &(seat, role) in rows {
            data.extend([seat, role, 0, 0, 0]);
            data.extend([0; 18]);
        }
        data
    }
    #[test]
    fn versions_and_truncation() {
        for version in [32, 34, 38, 39] {
            let data = example(version, &[(0, 0), (7, 1), (3, 2), (2, 1)]);
            assert_eq!(human_slots(&data), Ok(vec![2, 7]));
            for end in 0..data.len() {
                assert!(human_slots(&data[..end]).is_err());
            }
        }
    }
    #[test]
    fn short_header_never_scans_past_an_unknown_extension() {
        let data = example(38, &[(0, 3), (1, 1), (2, 1), (3, 1), (4, 1), (5, 2)]);
        assert_eq!(human_slots(&data), Ok(vec![1, 2, 3, 4]));
        let base = data.len() - 6 * 23 - 4 - 34;
        for index in (0..3).chain(28..34) {
            let mut other = data.clone();
            other[base + index] = 1;
            assert!(human_slots(&other).is_err());
        }
    }

    #[test]
    fn invalid_rows() {
        for rows in [
            vec![],
            vec![(0, 1)],
            vec![(16, 1)],
            vec![(1, 1), (1, 3)],
            vec![(1, 5)],
            vec![(17, 1)],
            vec![(3, 2)],
        ] {
            assert!(human_slots(&example(39, &rows)).is_err());
        }
    }
}
