//! Decode editable MPQ entries after the archive adapter has resolved a block.
//! Inspect each sector independently. MPQ stores incompressible sectors verbatim.
use flate2::{Decompress, FlushDecompress, Status};
use std::io::Read;

const INVALID: &str = "Invalid MPQ sector data";
type Result<T> = std::result::Result<T, &'static str>;

fn inflate(data: &[u8], expected: usize, out: &mut Vec<u8>) -> Result<()> {
    // Limit output incrementally. Never preallocate a block from its declared size.
    let mut decoder = Decompress::new(true);
    let mut buffer = [0; 16384];
    loop {
        let start = decoder.total_in() as usize;
        let before = decoder.total_out() as usize;
        let status = decoder
            .decompress(&data[start..], &mut buffer, FlushDecompress::None)
            .map_err(|_| INVALID)?;
        let after = decoder.total_out() as usize;
        if after > expected {
            return Err(INVALID);
        }
        out.extend_from_slice(&buffer[..after - before]);
        if status == Status::StreamEnd {
            return Ok(());
        }
        if start == decoder.total_in() as usize && before == after {
            return Err(INVALID);
        }
    }
}

fn append(chunk: &[u8], expected: usize, out: &mut Vec<u8>) -> Result<()> {
    let before = out.len();
    if chunk.len() == expected {
        out.extend_from_slice(chunk);
        return Ok(());
    }
    if chunk.len() > expected {
        return Err(INVALID);
    }
    match chunk.split_first() {
        Some((2, bytes)) => inflate(bytes, expected, out)?,
        Some((16, bytes)) => {
            bzip2::read::BzDecoder::new(bytes)
                .take(expected as u64 + 1)
                .read_to_end(out)
                .map_err(|_| INVALID)?;
        }
        _ => return Err(INVALID),
    }
    if out.len() - before != expected {
        return Err(INVALID);
    }
    Ok(())
}

pub fn decode(data: &[u8], size: u32, shift: Option<u32>, has_crc: bool) -> Result<Vec<u8>> {
    let size = size as usize;
    let mut out = Vec::new();
    let Some(shift) = shift else {
        append(data, size, &mut out)?;
        return Ok(out);
    };
    let sector = 1usize
        .checked_shl(shift.checked_add(9).ok_or(INVALID)?)
        .ok_or(INVALID)?;
    let count = size.div_ceil(sector);
    let table = 4 * (count + 1 + usize::from(has_crc));
    if table > data.len() {
        return Err(INVALID);
    }
    let offset = |i: usize| u32::from_le_bytes(data[i * 4..i * 4 + 4].try_into().unwrap()) as usize;
    if offset(0) < table || offset(count) > data.len() {
        return Err(INVALID);
    }
    for i in 0..count {
        let chunk = data.get(offset(i)..offset(i + 1)).ok_or(INVALID)?;
        append(chunk, sector.min(size - out.len()), &mut out)?;
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    fn zlib(data: &[u8]) -> Vec<u8> {
        let mut writer = flate2::write::ZlibEncoder::new(vec![2], flate2::Compression::default());
        writer.write_all(data).unwrap();
        writer.finish().unwrap()
    }
    #[test]
    fn mixed_sectors() {
        let mut compressed = bzip2::write::BzEncoder::new(vec![16], bzip2::Compression::default());
        compressed.write_all(&[1; 350]).unwrap();
        let tail = compressed.finish().unwrap();
        let mut data = Vec::new();
        for pos in [16u32, 528, 528 + tail.len() as u32, 528 + tail.len() as u32] {
            data.extend(pos.to_le_bytes());
        }
        data.extend([2; 512]);
        data.extend(tail);
        assert_eq!(
            decode(&data, 862, Some(0), true).unwrap(),
            [vec![2; 512], vec![1; 350]].concat()
        );
        assert!(decode(&data[..data.len() - 1], 862, Some(0), true).is_err());
        data[4..8].copy_from_slice(&8u32.to_le_bytes());
        assert!(decode(&data, 862, Some(0), true).is_err());
    }
    #[test]
    fn single_unit_and_malformed_sizes() {
        let raw = vec![42; 65536];
        let packed = zlib(&raw);
        assert_eq!(decode(&packed, 65536, None, false).unwrap(), raw);
        for size in [65535, 65537, u32::MAX] {
            assert!(decode(&packed, size, None, false).is_err())
        }
        assert!(decode(&packed[..packed.len() - 1], 65536, None, false).is_err());
        assert!(decode(&packed, 65536, Some(64), false).is_err());
        assert!(decode(&[3, 4], 32, None, false).is_err());
    }
}
