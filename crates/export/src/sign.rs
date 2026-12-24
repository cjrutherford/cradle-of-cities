//! Signs an Android app, by scheme 2 of <https://source.android.com/docs/security/features/apksigning/v2>.
//! Every Android the game runs on knows it. The signature goes between the files in
//! the app and their list, and covers all of both.

use sha2::{Digest, Sha256};

use crate::Key;

const BLOCK: u32 = 0x7109_871a;
/// RSA with SHA-256, in chunks of 1 MB.
const HOW: u32 = 0x0103;
const CHUNK: usize = 1 << 20;
/// How the last part of a zip begins, and how long it is without a remark.
const END: &[u8] = b"PK\x05\x06";
const END_SIZE: usize = 22;

/// With its length before it.
fn sized(inside: &[&[u8]]) -> Vec<u8> {
    let inside = inside.concat();
    [&(inside.len() as u32).to_le_bytes()[..], &inside].concat()
}

pub fn sign(app: &[u8], key: &Key) -> Result<Vec<u8>, String> {
    let end = app.len().checked_sub(END_SIZE);
    let end = end.filter(|at| app[*at..].starts_with(END));
    let end = end.ok_or("The app cannot be signed: it does not end like a zip.")?;
    let number = app[end + 16..end + 20].try_into().expect("four bytes");
    let list = u32::from_le_bytes(number) as usize;
    if list > end {
        return Err("The app cannot be signed: its list is in the wrong place.".into());
    }

    let mut chunks = 0u32;
    let mut all = Vec::new();
    for part in [&app[..list], &app[list..end], &app[end..]] {
        for chunk in part.chunks(CHUNK) {
            let sum = Sha256::new_with_prefix([0xa5]);
            let sum = sum.chain_update((chunk.len() as u32).to_le_bytes());
            all.extend(sum.chain_update(chunk).finalize());
            chunks += 1;
        }
    }
    let sum = Sha256::new_with_prefix([0x5a]).chain_update(chunks.to_le_bytes());
    let sum = sum.chain_update(all).finalize();

    let how = HOW.to_le_bytes();
    let sums = sized(&[&sized(&[&how, &sized(&[&sum])])]);
    let certificates = sized(&[&sized(&[&key.certificate])]);
    let says = [sums, certificates, sized(&[])].concat();
    let signature = key.sign(&says)?;
    let signature = sized(&[&sized(&[&how, &sized(&[&signature])])]);
    let signer = [sized(&[&says]), signature, sized(&[&key.public()?])].concat();
    let signers = sized(&[&sized(&[&signer])]);

    let mut block = (signers.len() as u64 + 4).to_le_bytes().to_vec();
    block.extend(BLOCK.to_le_bytes());
    block.extend(signers);
    let size = (block.len() as u64 + 8 + 16).to_le_bytes();
    let block = [&size[..], &block, &size, b"APK Sig Block 42"].concat();

    let moved = u32::try_from(list + block.len()).map_err(|_| "The app is too large.")?;
    let mut signed = Vec::with_capacity(app.len() + block.len());
    signed.extend(&app[..list]);
    signed.extend(block);
    signed.extend(&app[list..]);
    let at = signed.len() - END_SIZE + 16;
    signed[at..at + 4].copy_from_slice(&moved.to_le_bytes());
    Ok(signed)
}
