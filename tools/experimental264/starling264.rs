//! Read-only 26.4 engine smoke test. The optional region is never opened writable.
use horizon_core::{nbt::{Limits, read_named}, position::BlockPos, version};
use horizon_world::{WORLD_DATA_VERSION, chunk::ChunkData, region::RegionFile};
use std::{env, error::Error};

fn main() -> Result<(), Box<dyn Error>> {
    assert_eq!(version::PROTOCOL_VERSION, 778);
    assert_eq!(version::DATA_VERSION, 5136);
    assert_eq!(WORLD_DATA_VERSION, version::DATA_VERSION);
    let args: Vec<_> = env::args().skip(1).collect();
    let (chunk, pos) = match &args[..] {
        [] => {
            // A section with a single-state palette; no packed data array required.
            let raw = b"\x0a\0\0\x03\0\x0bDataVersion\0\0\x14\x10\x09\0\x08sections\x0a\0\0\0\x01\x01\0\x01Y\0\x0a\0\x0cblock_states\x09\0\x07palette\x0a\0\0\0\x01\x08\0\x02id\0\x0fminecraft:stone\0\0\0\0";
            let (root, used) = read_named(raw, Limits::default())?;
            assert_eq!(used, raw.len());
            (ChunkData::new(root)?, BlockPos::new(0, 0, 0))
        }
        [path, x, y, z] => {
            let pos = BlockPos::new(x.parse()?, y.parse()?, z.parse()?);
            let mut region = RegionFile::open(path)?;
            let record = region.read(pos.chunk())?.ok_or("chunk not generated")?;
            (ChunkData::new(record.nbt(Limits::default())?)?, pos)
        }
        _ => return Err("expected: [r.X.Z.mca blockX blockY blockZ]".into()),
    };
    if chunk.position() != pos.chunk() { return Err("wrong region or chunk".into()); }
    let block = chunk.block(pos)?.ok_or("missing block section")?;
    if args.is_empty() { assert_eq!(block.name, "minecraft:stone"); }
    println!("{} protocol {}: {}", version::VERSION_ID, version::PROTOCOL_VERSION, block.name);
    Ok(())
}
