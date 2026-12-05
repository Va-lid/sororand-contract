use soroban_sdk::{
    crypto::bls12_381::{G1Affine, G2Affine},
    vec, Bytes, BytesN, Env,
};
use sororand_types::SoroRandError;

const DRAND_QUICKNET_DST: &[u8] = b"BLS_SIG_BLS12381G1_XMD:SHA-256_SSWU_RO_NUL_";

/// Uncompressed BLS12-381 G2 generator (`X_c1 || X_c0 || Y_c1 || Y_c0`).
const G2_GENERATOR: [u8; 192] = [
    // X_c1
    0x13, 0xe0, 0x2b, 0x60, 0x52, 0x71, 0x9f, 0x60, 0x7d, 0xac, 0xd3, 0xa0, 0x88, 0x27, 0x4f, 0x65,
    0x59, 0x6b, 0xd0, 0xd0, 0x99, 0x20, 0xb6, 0x1a, 0xb5, 0xda, 0x61, 0xbb, 0xdc, 0x7f, 0x50, 0x49,
    0x33, 0x4c, 0xf1, 0x12, 0x13, 0x94, 0x5d, 0x57, 0xe5, 0xac, 0x7d, 0x05, 0x5d, 0x04, 0x2b, 0x7e,
    // X_c0
    0x02, 0x4a, 0xa2, 0xb2, 0xf0, 0x8f, 0x0a, 0x91, 0x26, 0x08, 0x05, 0x27, 0x2d, 0xc5, 0x10, 0x51,
    0xc6, 0xe4, 0x7a, 0xd4, 0xfa, 0x40, 0x3b, 0x02, 0xb4, 0x51, 0x0b, 0x64, 0x7a, 0xe3, 0xd1, 0x77,
    0x0b, 0xac, 0x03, 0x26, 0xa8, 0x05, 0xbb, 0xef, 0xd4, 0x80, 0x56, 0xc8, 0xc1, 0x21, 0xbd, 0xb8,
    // Y_c1
    0x06, 0x06, 0xc4, 0xa0, 0x2e, 0xa7, 0x34, 0xcc, 0x32, 0xac, 0xd2, 0xb0, 0x2b, 0xc2, 0x8b, 0x99,
    0xcb, 0x3e, 0x28, 0x7e, 0x85, 0xa7, 0x63, 0xaf, 0x26, 0x74, 0x92, 0xab, 0x57, 0x2e, 0x99, 0xab,
    0x3f, 0x37, 0x0d, 0x27, 0x5c, 0xec, 0x1d, 0xa1, 0xaa, 0xa9, 0x07, 0x5f, 0xf0, 0x5f, 0x79, 0xbe,
    // Y_c0
    0x0c, 0xe5, 0xd5, 0x27, 0x72, 0x7d, 0x6e, 0x11, 0x8c, 0xc9, 0xcd, 0xc6, 0xda, 0x2e, 0x35, 0x1a,
    0xad, 0xfd, 0x9b, 0xaa, 0x8c, 0xbd, 0xd3, 0xa7, 0x6d, 0x42, 0x9a, 0x69, 0x51, 0x60, 0xd1, 0x2c,
    0x92, 0x3a, 0xc9, 0xcc, 0x3b, 0xac, 0xa2, 0x89, 0xe1, 0x93, 0x54, 0x86, 0x08, 0xb8, 0x28, 0x01,
];

/// BLS12-381 base field modulus p (little-endian 64-bit limbs).
const P: [u64; 6] = [
    0xb9feffffffffaaab,
    0x1eabfffeb153ffff,
    0x6730d2a0f6b0f624,
    0x64774b84f38512bf,
    0x4b1ba7b6434bacd7,
    0x1a0111ea397fe69a,
];

/// -p^{-1} mod 2^64.
const INV: u64 = 0x89f3fffcfffcfffd;

/// 2^384 mod p (Montgomery R = 1).
const R1: [u64; 6] = [
    0x760900000002fffd,
    0xebf4000bc40c0002,
    0x5f48985753c758ba,
    0x77ce585370525745,
    0x5c071a97a256ec6d,
    0x15f65ec3fa80e493,
];

/// 2^768 mod p.
const R2: [u64; 6] = [
    0xf4df1f341c341746,
    0x0a76e6a609d104f1,
    0x8de5476c4c95b6d5,
    0x67eb88a9939d83c0,
    0x9a793e85b519952d,
    0x11988fe592cae3aa,
];

const P_PLUS_1_DIV_4: [u64; 6] = [
    0xee7fbfffffffeaab,
    0x07aaffffac54ffff,
    0xd9cc34a83dac3d89,
    0xd91dd2e13ce144af,
    0x92c6e9ed90d2eb35,
    0x0680447a8e5ff9a6,
];

const P_MINUS_2: [u64; 6] = [
    0xb9feffffffffaaa9,
    0x1eabfffeb153ffff,
    0x6730d2a0f6b0f624,
    0x64774b84f38512bf,
    0x4b1ba7b6434bacd7,
    0x1a0111ea397fe69a,
];

const P_MINUS_1_DIV_2: [u64; 6] = [
    0xdcff7fffffffd555,
    0x0f55ffff58a9ffff,
    0xb39869507b587b12,
    0xb23ba5c279c2895f,
    0x258dd3db21a5d66b,
    0x0d0088f51cbff34d,
];

/// 4 in Montgomery form.
const FOUR: Fp = Fp([
    0xaa270000000cfff3,
    0x53cc0032fc34000a,
    0x478fe97a6b0a807f,
    0xb1d37ebee6ba24d7,
    0x8ec9733bbf78ab2f,
    0x09d645513d83de7e,
]);

/// Element of Fp in Montgomery representation.
#[derive(Copy, Clone, Eq, PartialEq)]
struct Fp([u64; 6]);

impl Fp {
    const ZERO: Self = Self([0; 6]);
    const ONE: Self = Self(R1);

    fn from_be_bytes(bytes: &[u8]) -> Result<Self, SoroRandError> {
        if bytes.len() != 48 {
            return Err(SoroRandError::VerificationFailed);
        }
        let mut limbs = [0u64; 6];
        for i in 0..6 {
            let offset = (5 - i) * 8;
            limbs[i] = u64::from_be_bytes([
                bytes[offset],
                bytes[offset + 1],
                bytes[offset + 2],
                bytes[offset + 3],
                bytes[offset + 4],
                bytes[offset + 5],
                bytes[offset + 6],
                bytes[offset + 7],
            ]);
        }
        if !lt_limbs(&limbs, &P) {
            return Err(SoroRandError::VerificationFailed);
        }
        Ok(Self(limbs).mul(&Self(R2)))
    }

    fn to_be_bytes(self) -> [u8; 48] {
        let raw = self.montgomery_reduce_self();
        let mut out = [0u8; 48];
        for i in 0..6 {
            let offset = (5 - i) * 8;
            let b = raw[i].to_be_bytes();
            out[offset..offset + 8].copy_from_slice(&b);
        }
        out
    }

    fn is_zero(self) -> bool {
        self.0 == [0; 6]
    }

    fn is_gt_half(self) -> bool {
        let raw = self.montgomery_reduce_self();
        gt_limbs(&raw, &P_MINUS_1_DIV_2)
    }

    fn add(self, rhs: Self) -> Self {
        let mut res = [0u64; 6];
        let mut carry = 0u128;
        for i in 0..6 {
            let sum = (self.0[i] as u128) + (rhs.0[i] as u128) + carry;
            res[i] = sum as u64;
            carry = sum >> 64;
        }
        if carry != 0 || !lt_limbs(&res, &P) {
            res = sub_limbs(&res, &P);
        }
        Self(res)
    }

    fn sub(self, rhs: Self) -> Self {
        if lt_limbs(&self.0, &rhs.0) {
            let sum = add_limbs_unchecked(&self.0, &P);
            Self(sub_limbs(&sum, &rhs.0))
        } else {
            Self(sub_limbs(&self.0, &rhs.0))
        }
    }

    fn neg(self) -> Self {
        if self.is_zero() {
            self
        } else {
            Self(sub_limbs(&P, &self.0))
        }
    }

    fn mul(self, rhs: &Self) -> Self {
        let mut t = [0u64; 12];
        for i in 0..6 {
            let mut carry = 0u128;
            for j in 0..6 {
                let prod =
                    (self.0[i] as u128) * (rhs.0[j] as u128) + (t[i + j] as u128) + carry;
                t[i + j] = prod as u64;
                carry = prod >> 64;
            }
            t[i + 6] = carry as u64;
        }
        Self(mont_reduce(t))
    }

    fn square(self) -> Self {
        self.mul(&self)
    }

    fn pow(self, exp: &[u64; 6]) -> Self {
        let mut res = Self::ONE;
        let mut base = self;
        for &limb in exp.iter() {
            for bit in 0..64 {
                if (limb >> bit) & 1 == 1 {
                    res = res.mul(&base);
                }
                base = base.square();
            }
        }
        res
    }

    fn inv(self) -> Option<Self> {
        if self.is_zero() {
            None
        } else {
            Some(self.pow(&P_MINUS_2))
        }
    }

    fn sqrt(self) -> Option<Self> {
        let root = self.pow(&P_PLUS_1_DIV_4);
        if root.square() == self {
            Some(root)
        } else {
            None
        }
    }

    fn montgomery_reduce_self(self) -> [u64; 6] {
        let mut t = [0u64; 12];
        t[..6].copy_from_slice(&self.0);
        mont_reduce(t)
    }
}

/// Element of Fp2 = Fp[u] / (u^2 + 1).
#[derive(Copy, Clone, Eq, PartialEq)]
struct Fp2 {
    c0: Fp,
    c1: Fp,
}

impl Fp2 {
    fn add(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.add(rhs.c0),
            c1: self.c1.add(rhs.c1),
        }
    }

    fn sub(self, rhs: Self) -> Self {
        Self {
            c0: self.c0.sub(rhs.c0),
            c1: self.c1.sub(rhs.c1),
        }
    }

    fn neg(self) -> Self {
        Self {
            c0: self.c0.neg(),
            c1: self.c1.neg(),
        }
    }

    fn mul(self, rhs: Self) -> Self {
        let aa = self.c0.mul(&rhs.c0);
        let bb = self.c1.mul(&rhs.c1);
        let c0 = aa.sub(bb);
        let c1 = self
            .c0
            .add(self.c1)
            .mul(&rhs.c0.add(rhs.c1))
            .sub(aa)
            .sub(bb);
        Self { c0, c1 }
    }

    fn square(self) -> Self {
        self.mul(self)
    }

    fn sqrt(self) -> Option<Self> {
        if self.c1.is_zero() {
            if let Some(r) = self.c0.sqrt() {
                return Some(Self {
                    c0: r,
                    c1: Fp::ZERO,
                });
            }
            let r = self.c0.neg().sqrt()?;
            return Some(Self {
                c0: Fp::ZERO,
                c1: r,
            });
        }

        let alpha = self.c0.square().add(self.c1.square());
        let gamma = alpha.sqrt()?;
        let two = Fp::ONE.add(Fp::ONE);
        let inv_two = two.inv()?;

        let mut delta = self.c0.add(gamma).mul(&inv_two);
        let x0 = match delta.sqrt() {
            Some(r) => r,
            None => {
                delta = self.c0.sub(gamma).mul(&inv_two);
                delta.sqrt()?
            }
        };
        let x1 = self.c1.mul(&two.mul(&x0).inv()?);
        Some(Self { c0: x0, c1: x1 })
    }

    fn is_gt_half(self) -> bool {
        if !self.c1.is_zero() {
            self.c1.is_gt_half()
        } else {
            self.c0.is_gt_half()
        }
    }
}

fn lt_limbs(a: &[u64; 6], b: &[u64; 6]) -> bool {
    for i in (0..6).rev() {
        if a[i] < b[i] {
            return true;
        }
        if a[i] > b[i] {
            return false;
        }
    }
    false
}

fn gt_limbs(a: &[u64; 6], b: &[u64; 6]) -> bool {
    lt_limbs(b, a)
}

fn add_limbs_unchecked(a: &[u64; 6], b: &[u64; 6]) -> [u64; 6] {
    let mut res = [0u64; 6];
    let mut carry = 0u128;
    for i in 0..6 {
        let sum = (a[i] as u128) + (b[i] as u128) + carry;
        res[i] = sum as u64;
        carry = sum >> 64;
    }
    res
}

fn sub_limbs(a: &[u64; 6], b: &[u64; 6]) -> [u64; 6] {
    let mut res = [0u64; 6];
    let mut borrow = 0u128;
    for i in 0..6 {
        let diff = (a[i] as u128).wrapping_sub((b[i] as u128) + borrow);
        res[i] = diff as u64;
        borrow = if (diff >> 127) != 0 { 1 } else { 0 };
    }
    res
}

fn mont_reduce(mut t: [u64; 12]) -> [u64; 6] {
    let mut overflow = 0u64;
    for i in 0..6 {
        let k = t[i].wrapping_mul(INV);
        let mut carry = 0u128;
        for j in 0..6 {
            let prod = (k as u128) * (P[j] as u128) + (t[i + j] as u128) + carry;
            t[i + j] = prod as u64;
            carry = prod >> 64;
        }
        let mut idx = i + 6;
        while carry != 0 && idx < 12 {
            let sum = (t[idx] as u128) + carry;
            t[idx] = sum as u64;
            carry = sum >> 64;
            idx += 1;
        }
        overflow += carry as u64;
    }
    let mut res = [0u64; 6];
    res.copy_from_slice(&t[6..12]);
    if overflow != 0 || !lt_limbs(&res, &P) {
        res = sub_limbs(&res, &P);
    }
    res
}

/// Decompresses a 48-byte Zcash-format G1 point into 96-byte uncompressed big-endian `X || Y`.
pub fn decompress_g1(compressed: &BytesN<48>) -> Result<[u8; 96], SoroRandError> {
    let mut raw = compressed.to_array();
    let flags = raw[0] & 0xe0;
    // Compression bit (0x80) must be set; infinity bit (0x40) must be clear.
    if (flags & 0x80) == 0 || (flags & 0x40) != 0 {
        return Err(SoroRandError::VerificationFailed);
    }
    let y_flag = (flags & 0x20) != 0;
    raw[0] &= 0x1f;

    let x = Fp::from_be_bytes(&raw)?;
    let rhs = x.square().mul(&x).add(FOUR);
    let mut y = rhs.sqrt().ok_or(SoroRandError::VerificationFailed)?;
    if y.is_gt_half() != y_flag {
        y = y.neg();
    }

    let mut out = [0u8; 96];
    out[..48].copy_from_slice(&x.to_be_bytes());
    out[48..].copy_from_slice(&y.to_be_bytes());
    Ok(out)
}

/// Decompresses a 96-byte Zcash-format G2 point into 192-byte uncompressed `X_c1 || X_c0 || Y_c1 || Y_c0`.
pub fn decompress_g2(compressed: &BytesN<96>) -> Result<[u8; 192], SoroRandError> {
    let mut raw = compressed.to_array();
    let flags = raw[0] & 0xe0;
    if (flags & 0x80) == 0 || (flags & 0x40) != 0 {
        return Err(SoroRandError::VerificationFailed);
    }
    let y_flag = (flags & 0x20) != 0;
    raw[0] &= 0x1f;

    let x_c1 = Fp::from_be_bytes(&raw[..48])?;
    let x_c0 = Fp::from_be_bytes(&raw[48..])?;
    let x = Fp2 { c0: x_c0, c1: x_c1 };

    let b_g2 = Fp2 { c0: FOUR, c1: FOUR };
    let rhs = x.square().mul(x).add(b_g2);
    let mut y = rhs.sqrt().ok_or(SoroRandError::VerificationFailed)?;
    if y.is_gt_half() != y_flag {
        y = y.neg();
    }

    let mut out = [0u8; 192];
    out[..48].copy_from_slice(&x.c1.to_be_bytes());
    out[48..96].copy_from_slice(&x.c0.to_be_bytes());
    out[96..144].copy_from_slice(&y.c1.to_be_bytes());
    out[144..].copy_from_slice(&y.c0.to_be_bytes());
    Ok(out)
}

fn negate_g1_uncompressed(uncompressed: &[u8; 96]) -> Result<[u8; 96], SoroRandError> {
    let y = Fp::from_be_bytes(&uncompressed[48..])?;
    let neg_y = y.neg();
    let mut out = *uncompressed;
    out[48..].copy_from_slice(&neg_y.to_be_bytes());
    Ok(out)
}

/// Verifies a `drand` `quicknet` (`bls-unchained-g1-rfc9380`) signature on-chain.
pub fn verify_drand_signature(
    env: &Env,
    public_key_g2: &BytesN<96>,
    round: u64,
    signature_g1: &BytesN<48>,
) -> Result<(), SoroRandError> {
    let bls = env.crypto().bls12_381();

    let pk_uncompressed = decompress_g2(public_key_g2)?;
    let pk = G2Affine::from_bytes(BytesN::from_array(env, &pk_uncompressed));
    if !bls.g2_is_in_subgroup(&pk) {
        return Err(SoroRandError::VerificationFailed);
    }

    let sig_uncompressed = decompress_g1(signature_g1)?;
    let sig = G1Affine::from_bytes(BytesN::from_array(env, &sig_uncompressed));
    if !bls.g1_is_in_subgroup(&sig) {
        return Err(SoroRandError::VerificationFailed);
    }

    let neg_sig_uncompressed = negate_g1_uncompressed(&sig_uncompressed)?;
    let neg_sig = G1Affine::from_bytes(BytesN::from_array(env, &neg_sig_uncompressed));

    let msg_hash = env
        .crypto()
        .sha256(&Bytes::from_array(env, &round.to_be_bytes()))
        .to_bytes();
    let hm = bls.hash_to_g1(
        &Bytes::from_slice(env, &msg_hash.to_array()),
        &Bytes::from_slice(env, DRAND_QUICKNET_DST),
    );
    let g2_gen = G2Affine::from_bytes(BytesN::from_array(env, &G2_GENERATOR));

    let valid = bls.pairing_check(vec![env, neg_sig, hm], vec![env, g2_gen, pk]);
    if !valid {
        return Err(SoroRandError::VerificationFailed);
    }
    Ok(())
}
