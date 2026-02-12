//! Wincode Schema implementations for shred header types.
use {
    super::{CodingShredHeader, ShredCommonHeader, ShredVariant},
    solana_clock::Slot,
    solana_signature::Signature,
    std::mem::MaybeUninit,
    wincode::{config::DefaultConfig, containers::Pod, io::Writer, SchemaWrite, WriteResult},
};

// Helper to serialize the header tuple
pub fn serialize_headers(
    common: &ShredCommonHeader,
    coding: &CodingShredHeader,
) -> Result<Vec<u8>, wincode::WriteError> {
    let mut buffer = vec![MaybeUninit::uninit(); size_of_headers(common, coding)?];
    let written = write_headers(&mut buffer, common, coding)?;
    Ok(unsafe { std::mem::transmute::<Vec<MaybeUninit<u8>>, Vec<u8>>(buffer[..written].to_vec()) })
}

const fn size_of_headers(
    _common: &ShredCommonHeader,
    _coding: &CodingShredHeader,
) -> WriteResult<usize> {
    let common_size = std::mem::size_of::<Signature>() // 64 bytes
        + 1 // ShredVariant encoded as 1 byte
        + std::mem::size_of::<Slot>() // 8 bytes
        + std::mem::size_of::<u32>() // index: 4 bytes
        + std::mem::size_of::<u16>() // version: 2 bytes
        + std::mem::size_of::<u32>(); // fec_set_index: 4 bytes
    let coding_size = std::mem::size_of::<u16>() // num_data_shreds: 2 bytes
        + std::mem::size_of::<u16>() // num_coding_shreds: 2 bytes
        + std::mem::size_of::<u16>(); // position: 2 bytes
    Ok(common_size + coding_size)
}

fn write_headers(
    buffer: &mut [MaybeUninit<u8>],
    common: &ShredCommonHeader,
    coding: &CodingShredHeader,
) -> WriteResult<usize> {
    let total_len = buffer.len();
    let mut writer = buffer;

    // Write ShredCommonHeader fields
    <Pod<Signature> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &common.signature)?;
    write_shred_variant(writer.by_ref(), &common.shred_variant)?;
    <Pod<Slot> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &common.slot)?;
    <Pod<u32> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &common.index)?;
    <Pod<u16> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &common.version)?;
    <Pod<u32> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &common.fec_set_index)?;

    // Write CodingShredHeader fields
    <Pod<u16> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &coding.num_data_shreds)?;
    <Pod<u16> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &coding.num_coding_shreds)?;
    <Pod<u16> as SchemaWrite<DefaultConfig>>::write(writer.by_ref(), &coding.position)?;

    writer.finish()?;
    Ok(total_len - writer.len())
}

fn write_shred_variant(writer: impl Writer, variant: &ShredVariant) -> WriteResult<()> {
    let byte: u8 = match variant {
        ShredVariant::MerkleCode {
            proof_size,
            resigned,
            ..
        } => {
            let mut byte = 0b0110_0000u8;
            if *resigned {
                byte |= 0b0001_0000;
            }
            byte | (proof_size & 0x0F)
        }
        ShredVariant::MerkleData {
            proof_size,
            resigned,
            ..
        } => {
            let mut byte = 0b1000_0000u8;
            if *resigned {
                byte |= 0b0010_0000;
            }
            byte | (proof_size & 0x0F)
        }
        ShredVariant::LegacyCode => 0b0101_1010,
        ShredVariant::LegacyData => 0b1010_0101,
    };
    <Pod<u8> as SchemaWrite<DefaultConfig>>::write(writer, &byte)
}
