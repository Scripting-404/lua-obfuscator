use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring, JNI_TRUE};
use jni::JNIEnv;
use std::collections::HashSet;
use std::fmt::Write as FmtWrite;

const U16_MASK: u32 = 0xFFFF;
const PRNG_MULT: u32 = 25173;
const PRNG_ADD: u32 = 13849;

const MIX_A: u32 = 197;
const MIX_B: u32 = 113;
const MIX_C: u32 = 71;
const MIX_D: u32 = 43;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObfLevel {
    Light,
    Medium,
    Hard,
}

struct LevelProfile {
    block1: (usize, usize),
    block2: (usize, usize),
    decoys: (usize, usize),
    fragment: (usize, usize),
    env_probes: (usize, usize),
}

impl ObfLevel {
    pub fn parse(level: &str) -> Result<Self, String> {
        match level.trim().to_ascii_lowercase().as_str() {
            "" | "hard" => Ok(ObfLevel::Hard),
            "medium" => Ok(ObfLevel::Medium),
            "light" | "lightly" => Ok(ObfLevel::Light),
            _ => Err("Invalid obfuscation level. Choose lightly, medium, or hard.".to_string()),
        }
    }

    fn profile(&self) -> LevelProfile {
        match self {
            ObfLevel::Light => LevelProfile {
                block1: (31, 53),
                block2: (35, 59),
                decoys: (16, 24),
                fragment: (45, 85),
                env_probes: (80, 160),
            },
            ObfLevel::Medium => LevelProfile {
                block1: (23, 49),
                block2: (27, 55),
                decoys: (64, 96),
                fragment: (25, 65),
                env_probes: (500, 900),
            },
            ObfLevel::Hard => LevelProfile {
                block1: (9, 27),
                block2: (11, 31),
                decoys: (256, 384),
                fragment: (8, 32),
                env_probes: (2500, 4000),
            },
        }
    }
}

const ASCII_LETTERS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
const CONFUSING_CHARS: &[u8] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyzIlIOoOlI1oO0";

fn rand_name(rng: &mut fastrand::Rng, len_override: Option<usize>) -> String {
    let length = len_override.unwrap_or_else(|| rng.usize(9..=17)).max(2);
    let mut out = String::with_capacity(length);
    let first = ASCII_LETTERS[rng.usize(0..ASCII_LETTERS.len())] as char;
    out.push(first);
    for _ in 1..length {
        let ch = CONFUSING_CHARS[rng.usize(0..CONFUSING_CHARS.len())] as char;
        out.push(ch);
    }
    out
}

fn unique_name(rng: &mut fastrand::Rng, used: &mut HashSet<String>) -> String {
    loop {
        let name = rand_name(rng, None);
        if used.insert(name.clone()) {
            return name;
        }
    }
}

fn make_permutation(length: usize, seed: u32) -> Vec<usize> {
    let mut state = seed & U16_MASK;
    let mut perm: Vec<usize> = (0..length).collect();
    for position in (1..length).rev() {
        state = (state
            .wrapping_mul(PRNG_MULT)
            .wrapping_add(PRNG_ADD)
            .wrapping_add((position as u32).wrapping_mul(97)))
            & U16_MASK;
        let swap_index = (state as usize) % (position + 1);
        perm.swap(position, swap_index);
    }
    perm
}

pub fn encrypt_round(
    source: &[u8],
    seed1: u32,
    seed2: u32,
    seed3: u32,
    seed4: u32,
    block_size: usize,
) -> Vec<u8> {
    let mut encrypted = Vec::with_capacity(source.len());
    let mut block_start = 0usize;

    while block_start < source.len() {
        let block_end = (block_start + block_size).min(source.len());
        let block = &source[block_start..block_end];
        let block_length = block.len();
        let bl = block_length as u32;
        let bs = block_start as u32;

        let perm_seed = (seed1
            + seed2
            + seed3.wrapping_mul(bs + 1)
            + seed4.wrapping_mul(bl)
            + bs.wrapping_mul(MIX_A))
            & U16_MASK;

        let permutation = make_permutation(block_length, perm_seed);

        let mut state = (seed1
            + seed3
            + (bs + 1).wrapping_mul(17)
            + bl.wrapping_mul(MIX_B))
            & U16_MASK;

        let mut previous_cipher = ((seed4 + bs + bl) & 0xFF) as u8;
        let mut transformed = vec![0u8; block_length];

        for (destination, &original_index) in permutation.iter().enumerate() {
            let dest_u32 = destination as u32;
            let orig_u32 = original_index as u32;
            let absolute_index = bs + orig_u32 + 1;

            state = (state
                .wrapping_mul(PRNG_MULT)
                .wrapping_add(PRNG_ADD)
                .wrapping_add(orig_u32)
                .wrapping_add(dest_u32)
                .wrapping_add(bl))
                & U16_MASK;

            let mut value = block[original_index];
            let rotation = (seed2 + orig_u32 + dest_u32 + state + bl) & 7;
            value = value.rotate_left(rotation);

            let add_value = (((state >> 8)
                ^ (seed4 & 0xFF)
                ^ (absolute_index.wrapping_mul(13))
                ^ (dest_u32.wrapping_mul(MIX_C)))
                & 0xFF) as u8;
            value = value.wrapping_add(add_value);

            let xor_value = (((seed3 & 0xFF)
                + dest_u32.wrapping_mul(29)
                + (state & 0xFF)
                + absolute_index.wrapping_mul(7)
                + bl.wrapping_mul(MIX_D))
                & 0xFF) as u8;
            value ^= xor_value;

            let feedback = previous_cipher
                ^ (((state >> 8) & 0xFF) as u8)
                ^ ((seed1 & 0xFF) as u8)
                ^ ((absolute_index.wrapping_mul(11) & 0xFF) as u8);
            value ^= feedback;

            let final_mix = (((seed4 >> 8)
                + dest_u32.wrapping_mul(17)
                + orig_u32.wrapping_mul(31)
                + state)
                & 0xFF) as u8;
            value ^= final_mix;

            previous_cipher = value;
            transformed[destination] = value;
        }

        encrypted.extend_from_slice(&transformed);
        block_start = block_end;
    }

    encrypted
}

pub fn decrypt_round(
    encrypted: &[u8],
    seed1: u32,
    seed2: u32,
    seed3: u32,
    seed4: u32,
    block_size: usize,
) -> Vec<u8> {
    let mut decrypted = Vec::with_capacity(encrypted.len());
    let mut block_start = 0usize;

    while block_start < encrypted.len() {
        let block_end = (block_start + block_size).min(encrypted.len());
        let block = &encrypted[block_start..block_end];
        let block_length = block.len();
        let bl = block_length as u32;
        let bs = block_start as u32;

        let perm_seed = (seed1
            + seed2
            + seed3.wrapping_mul(bs + 1)
            + seed4.wrapping_mul(bl)
            + bs.wrapping_mul(MIX_A))
            & U16_MASK;

        let permutation = make_permutation(block_length, perm_seed);

        let mut state = (seed1
            + seed3
            + (bs + 1).wrapping_mul(17)
            + bl.wrapping_mul(MIX_B))
            & U16_MASK;

        let mut previous_cipher = ((seed4 + bs + bl) & 0xFF) as u8;
        let mut output = vec![0u8; block_length];

        for (destination, &original_index) in permutation.iter().enumerate() {
            let dest_u32 = destination as u32;
            let orig_u32 = original_index as u32;
            let absolute_index = bs + orig_u32 + 1;

            state = (state
                .wrapping_mul(PRNG_MULT)
                .wrapping_add(PRNG_ADD)
                .wrapping_add(orig_u32)
                .wrapping_add(dest_u32)
                .wrapping_add(bl))
                & U16_MASK;

            let mut value = block[destination];
            let current_cipher = value;

            let final_mix = (((seed4 >> 8)
                + dest_u32.wrapping_mul(17)
                + orig_u32.wrapping_mul(31)
                + state)
                & 0xFF) as u8;
            value ^= final_mix;

            let feedback = previous_cipher
                ^ (((state >> 8) & 0xFF) as u8)
                ^ ((seed1 & 0xFF) as u8)
                ^ ((absolute_index.wrapping_mul(11) & 0xFF) as u8);
            value ^= feedback;

            let xor_value = (((seed3 & 0xFF)
                + dest_u32.wrapping_mul(29)
                + (state & 0xFF)
                + absolute_index.wrapping_mul(7)
                + bl.wrapping_mul(MIX_D))
                & 0xFF) as u8;
            value ^= xor_value;

            let add_value = (((state >> 8)
                ^ (seed4 & 0xFF)
                ^ (absolute_index.wrapping_mul(13))
                ^ (dest_u32.wrapping_mul(MIX_C)))
                & 0xFF) as u8;
            value = value.wrapping_sub(add_value);

            let rotation = (seed2 + orig_u32 + dest_u32 + state + bl) & 7;
            value = value.rotate_right(rotation);

            output[original_index] = value;
            previous_cipher = current_cipher;
        }

        decrypted.extend_from_slice(&output);
        block_start = block_end;
    }

    decrypted
}

fn integrity_digest(data: &[u8]) -> (u32, u32, u32, u32) {
    let mut h1: u32 = 0x1357;
    let mut h2: u32 = 0x2468;
    let mut h3: u32 = 0x369C;
    let mut h4: u32 = 0x4ACE;

    for (idx, &val) in data.iter().enumerate() {
        let index = (idx + 1) as u32;
        let value = val as u32;
        h1 = (h1 * 257 + value + index) & U16_MASK;
        h2 = (h2 * 263 + value * 3 + index * 7) & U16_MASK;
        h3 = (h3 * 269 + value * 5 + index * 11) & U16_MASK;
        h4 = (h4 * 271 + value * 7 + index * 17) & U16_MASK;
    }

    (h1, h2, h3, h4)
}

fn cipher_digest(data: &[u8]) -> (u32, u32, u32) {
    let mut h1: u32 = 0x5A31;
    let mut h2: u32 = 0x71C9;
    let mut h3: u32 = 0x42D7;

    for (idx, &val) in data.iter().enumerate() {
        let index = (idx + 1) as u32;
        let value = val as u32;
        h1 = (h1 * 251 + value + index * 3) & U16_MASK;
        h2 = (h2 * 277 + value * 7 + index * 13) & U16_MASK;
        h3 = (h3 * 283 + value * 11 + index * 19) & U16_MASK;
    }

    (h1, h2, h3)
}

fn push_num_expr(out: &mut String, rng: &mut fastrand::Rng, value: i64) {
    if value == 0 {
        let a = rng.i64(100..=9000);
        let _ = write!(out, "({a}-{a})");
        return;
    }
    if value < 0 {
        out.push_str("-(");
        push_num_expr(out, rng, -value);
        out.push(')');
        return;
    }
    match rng.u8(0..=8) {
        0 => {
            let a = rng.i64(1..=5000);
            let _ = write!(out, "({a}+({}))", value - a);
        }
        1 => {
            let a = rng.i64((value + 1)..=(value + 5000));
            let _ = write!(out, "({a}-{})", a - value);
        }
        2 | 7 => {
            let a = rng.i64(1..=1000);
            let _ = write!(out, "(({value}+{a})-{a})");
        }
        3 => {
            let a = rng.i64(1..=200);
            let b = rng.i64(1..=200);
            let _ = write!(out, "(({value}+{a})+{b}-{a}-{b})");
        }
        4 => {
            let a = rng.i64(1..=100);
            let _ = write!(out, "(({value}*1)+{a}-{a})");
        }
        5 => {
            let a = rng.i64(2..=31);
            let _ = write!(out, "(({value}*{a})/{a})");
        }
        6 => {
            let a = rng.i64(1..=300);
            let b = rng.i64(1..=300);
            let _ = write!(out, "((({value}+{a})-{a})+({b}-{b}))");
        }
        _ => {
            let a = rng.i64(2..=19);
            let _ = write!(out, "(({value}*{a})/{a})");
        }
    }
}

fn num_expr(rng: &mut fastrand::Rng, value: i64) -> String {
    let mut s = String::with_capacity(24);
    push_num_expr(&mut s, rng, value);
    s
}

fn push_lua_escaped_bytes(out: &mut String, data: &[u8]) {
    out.reserve(data.len() * 4);
    for &b in data {
        out.push('\\');
        out.push((b'0' + (b / 100)) as char);
        out.push((b'0' + ((b / 10) % 10)) as char);
        out.push((b'0' + (b % 10)) as char);
    }
}

fn make_token_alphabet(rng: &mut fastrand::Rng) -> (u8, u8) {
    const CANDIDATES: &[u8] =
        b"!#$%&()*+,-./:;<=>?@[]^_{|}~ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";
    let idx0 = rng.usize(0..CANDIDATES.len());
    let token_zero = CANDIDATES[idx0];
    let mut idx1 = rng.usize(0..(CANDIDATES.len() - 1));
    if idx1 >= idx0 {
        idx1 += 1;
    }
    let token_one = CANDIDATES[idx1];
    (token_zero, token_one)
}

fn encode_binary_tokens(data: &[u8], token_zero: u8, token_one: u8) -> Vec<u8> {
    let mut table = [[0u8; 8]; 256];
    for (val, entry) in table.iter_mut().enumerate() {
        for shift in 0..8 {
            let bit = (val >> (7 - shift)) & 1;
            entry[shift] = if bit == 1 { token_one } else { token_zero };
        }
    }
    let mut out = Vec::with_capacity(data.len() * 8);
    for &b in data {
        out.extend_from_slice(&table[b as usize]);
    }
    out
}

fn decode_binary_tokens(tokens: &[u8], token_zero: u8, token_one: u8) -> Result<Vec<u8>, String> {
    if tokens.len() % 8 != 0 {
        return Err("Token payload is not byte aligned.".to_string());
    }
    let mut out = Vec::with_capacity(tokens.len() / 8);
    for chunk in tokens.chunks_exact(8) {
        let mut val = 0u8;
        for &ch in chunk {
            val <<= 1;
            if ch == token_one {
                val |= 1;
            } else if ch != token_zero {
                return Err("Invalid token character.".to_string());
            }
        }
        out.push(val);
    }
    Ok(out)
}

fn fragment_tokens<'a>(
    rng: &mut fastrand::Rng,
    encoded: &'a [u8],
    min_chunks: usize,
    max_chunks: usize,
) -> Vec<(usize, &'a [u8])> {
    let mut fragments = Vec::new();
    let mut cursor = 0usize;
    let mut index = 0usize;
    while cursor < encoded.len() {
        let amount = rng.usize(min_chunks..=max_chunks) * 8;
        let end = (cursor + amount).min(encoded.len());
        fragments.push((index, &encoded[cursor..end]));
        cursor = end;
        index += 1;
    }
    rng.shuffle(&mut fragments);
    fragments
}

pub fn obfuscate_lua(source: &str, level_str: &str, verify: bool) -> Result<String, String> {
    if source.trim().is_empty() {
        return Err("No Lua source was supplied.".to_string());
    }

    let level = ObfLevel::parse(level_str)?;
    let profile = level.profile();
    let src = source.as_bytes();

    let mut rng = fastrand::Rng::new();
    let mut used = HashSet::with_capacity(128);
    let mut n = || unique_name(&mut rng, &mut used);

    let v_byte = n();
    let v_char = n();
    let v_len = n();
    let v_concat = n();
    let v_insert = n();
    let v_floor = n();
    let v_load = n();
    let v_xor = n();

    let mut v_seeds = Vec::with_capacity(40);
    for _ in 0..40 {
        v_seeds.push(n());
    }
    let mut v_blocksizes = Vec::with_capacity(10);
    for _ in 0..10 {
        v_blocksizes.push(n());
    }

    let v_parts = n();
    let v_payload = n();
    let v_decoded = n();
    let v_source = n();
    let v_result = n();
    let v_blocklen = n();
    let v_state = n();
    let v_perm = n();
    let v_i = n();
    let v_j = n();
    let v_k = n();
    let v_original = n();
    let v_absolute = n();
    let v_value = n();
    let v_rotation = n();
    let v_add = n();
    let v_x = n();
    let v_previous = n();
    let v_current = n();
    let v_feedback = n();
    let v_finalmix = n();
    let v_h1 = n();
    let v_h2 = n();
    let v_h3 = n();
    let v_h4 = n();
    let v_expect1 = n();
    let v_expect2 = n();
    let v_expect3 = n();
    let v_expect4 = n();
    let v_ch1 = n();
    let v_ch2 = n();
    let v_ch3 = n();
    let v_cexpect1 = n();
    let v_cexpect2 = n();
    let v_cexpect3 = n();
    let v_length = n();
    let v_expectlen = n();
    let v_noise = n();
    let v_fn = n();
    let v_err = n();
    let v_bitcount = n();
    let v_bytevalue = n();
    let v_token = n();
    let v_zerochar = n();
    let v_onechar = n();
    let v_guard = n();

    let mut seeds = [0u32; 40];
    for s in &mut seeds {
        *s = rng.u32(0..=0xFFFF);
    }

    let mut block_sizes = [0usize; 10];
    for idx in 0..10 {
        let range = if idx % 2 == 0 {
            profile.block1
        } else {
            profile.block2
        };
        block_sizes[idx] = rng.usize(range.0..=range.1);
    }

    let (token_zero, token_one) = make_token_alphabet(&mut rng);

    let mut current_buf = src.to_vec();
    for layer in 0..10 {
        let s = &seeds[layer * 4..layer * 4 + 4];
        current_buf = encrypt_round(&current_buf, s[0], s[1], s[2], s[3], block_sizes[layer]);
    }
    let encrypted10 = current_buf;

    if verify {
        let mut rt = encrypted10.clone();
        for layer in (0..10).rev() {
            let s = &seeds[layer * 4..layer * 4 + 4];
            rt = decrypt_round(&rt, s[0], s[1], s[2], s[3], block_sizes[layer]);
        }
        if rt != src {
            return Err("Internal ten-layer encryption/decryption error.".to_string());
        }
    }

    let (expected_h1, expected_h2, expected_h3, expected_h4) = integrity_digest(src);
    let (expected_ch1, expected_ch2, expected_ch3) = cipher_digest(&encrypted10);

    let token_payload = encode_binary_tokens(&encrypted10, token_zero, token_one);
    let indexed_fragments = fragment_tokens(
        &mut rng,
        &token_payload,
        profile.fragment.0,
        profile.fragment.1,
    );

    let mut out = String::with_capacity(token_payload.len() * 4 + 65536);
    out.push_str("-- This file was protected using Scripting 404 Obfuscator v4.2 [https://script-hub-by.scripting0404.workers.dev]\n\nreturn(function(...)");

    let _ = write!(
        out,
        "local {v_byte}=string.byte local {v_char}=string.char local {v_len}=string.len \
         local {v_concat}=table.concat local {v_insert}=table.insert local {v_floor}=math.floor \
         local {v_load}=loadstring or load \
         if not {v_load} then error('Loadstring Is Not Supported On This Executer') end \
         local function {v_xor}({v_i},{v_j}) \
         {v_i}={v_i}%256 {v_j}={v_j}%256 local {v_k}=0 local {v_x}=1 \
         while {v_i}>0 or {v_J}>0 do \
         local {v_value}={v_i}%2 local {v_add}={v_j}%2 \
         if {v_value}~={v_add} then {v_k}={v_k}+{v_x} end \
         {v_i}={v_floor}({v_i}/2) {v_j}={v_floor}({v_j}/2) {v_x}={v_x}*2 \
         end return {v_k}%256 end",
        v_J = v_j
    );

    for i in 0..40 {
        let _ = write!(
            out,
            " local {}={}",
            v_seeds[i],
            num_expr(&mut rng, seeds[i] as i64)
        );
    }
    for i in 0..10 {
        let _ = write!(
            out,
            " local {}={}",
            v_blocksizes[i],
            num_expr(&mut rng, block_sizes[i] as i64)
        );
    }

    let _ = write!(
        out,
        " local {v_zerochar}={} local {v_onechar}={}",
        num_expr(&mut rng, token_zero as i64),
        num_expr(&mut rng, token_one as i64)
    );

    let noise_a = rng.i64(1000..=9000);
    let noise_b = rng.i64(1000..=9000);
    let _ = write!(
        out,
        " local {v_noise}=({}*{} - {}*{}) if {v_noise}~={} then return nil end",
        num_expr(&mut rng, noise_a),
        num_expr(&mut rng, noise_b),
        num_expr(&mut rng, noise_a),
        num_expr(&mut rng, noise_b),
        num_expr(&mut rng, 0)
    );

    let guard_value = rng.i64(1000..=50000);
    let guard_a = rng.i64(100..=10000);
    let guard_b = guard_value - guard_a;
    let _ = write!(
        out,
        " local {v_guard}=({}+{}) if {v_guard}~={} then error('Internal Error') end",
        num_expr(&mut rng, guard_a),
        num_expr(&mut rng, guard_b),
        num_expr(&mut rng, guard_value)
    );

    let v_fenv = unique_name(&mut rng, &mut used);
    let v_facc = unique_name(&mut rng, &mut used);
    let v_ftmp = unique_name(&mut rng, &mut used);

    let decoy_count = rng.usize(profile.decoys.0..=profile.decoys.1);
    let mut expected_acc: i64 = 0;
    let _ = write!(out, " local {v_fenv}={{}} local {v_facc}=0");
    for _ in 0..decoy_count {
        let len_f = rng.usize(9..=17);
        let field = rand_name(&mut rng, Some(len_f));
        let value = rng.i64(0..=65535);
        let add = rng.i64(1..=65535);
        expected_acc += value % 257;
        let _ = write!(
            out,
            " {v_fenv}.{field}={} {v_fenv}.{field}={v_fenv}.{field}+{}-{} {v_facc}={v_facc}+({v_fenv}.{field}%257)",
            num_expr(&mut rng, value),
            num_expr(&mut rng, add),
            num_expr(&mut rng, add)
        );
    }
    let _ = write!(
        out,
        " local {v_ftmp}=({v_facc}%{}) if {v_ftmp}~={} then error('Internal Error') end {v_fenv}=nil",
        num_expr(&mut rng, 1000003),
        num_expr(&mut rng, expected_acc % 1000003)
    );

    let v_getfenv = unique_name(&mut rng, &mut used);
    let v_envprobe = unique_name(&mut rng, &mut used);
    let v_envsink = unique_name(&mut rng, &mut used);
    let v_envseed = unique_name(&mut rng, &mut used);

    let env_seed_val = rng.i64(1..=65535);
    let _ = write!(
        out,
        " local {v_getfenv}=getfenv local {v_envsink}=0 local {v_envseed}={} local {v_envprobe}={{}}",
        num_expr(&mut rng, env_seed_val)
    );

    let fake_env_calls = rng.usize(profile.env_probes.0..=profile.env_probes.1);
    const FAKE_INDICES: [i64; 13] = [0, 1, 2, -1, -2, 3, 4, 5, 7, 8, 16, 32, 64];
    for _ in 0..fake_env_calls {
        let idx = FAKE_INDICES[rng.usize(0..FAKE_INDICES.len())];
        let salt = rng.i64(1..=65535);
        let len_f = rng.usize(8..=15);
        let field = rand_name(&mut rng, Some(len_f));
        let _ = write!(
            out,
            " {v_envprobe}.{field}=pcall({v_getfenv},{}) {v_envsink}=({v_envsink}+{})%65536 if {v_envprobe}.{field}==nil then {v_envsink}=({v_envsink}+1)%65536 end",
            num_expr(&mut rng, idx),
            num_expr(&mut rng, salt)
        );
    }
    let _ = write!(out, " {v_envsink}=({v_envsink}+{v_envseed}*0)%65536");

    let v_tamper = unique_name(&mut rng, &mut used);
    let _ = write!(
        out,
        " local {v_tamper}=false \
         if string.byte~={v_byte} or string.char~={v_char} or string.len~={v_len} or \
         table.concat~={v_concat} or table.insert~={v_insert} or math.floor~={v_floor} then {v_tamper}=true end \
         if {v_tamper} then error('Runtime integrity check failed') end"
    );

    let _ = write!(out, " local {v_parts}={{}}");
    for (index, fragment) in indexed_fragments {
        let _ = write!(out, " {v_parts}[{}]=\"" , index + 1);
        push_lua_escaped_bytes(&mut out, fragment);
        out.push('"');
    }

    let _ = write!(
        out,
        " local {v_payload}={v_concat}({v_parts}) \
         local {v_expectlen}={} \
         if {v_len}({v_payload})~=({v_expectlen}*8) then error('Protected payload length failure') end \
         local {v_decoded}={{}} local {v_i}=1 local {v_length}={v_len}({v_payload}) \
         while {v_i}<={v_length} do \
         local {v_bytevalue}=0 \
         for {v_bitcount}=1,8 do \
         local {v_token}={v_byte}({v_payload},{v_i}+{v_bitcount}-1) \
         if {v_token}=={v_onechar} then {v_bytevalue}={v_bytevalue}*2+1 \
         elseif {v_token}=={v_zerochar} then {v_bytevalue}={v_bytevalue}*2 \
         else error('Protected token validation failure') end \
         end \
         {v_insert}({v_decoded},{v_char}({v_bytevalue})) \
         {v_i}={v_i}+8 \
         end \
         local {v_source}={v_concat}({v_decoded}) \
         if {v_len}({v_source})~={v_expectlen} then error('Internal Error') end",
        num_expr(&mut rng, encrypted10.len() as i64)
    );

    let _ = write!(
        out,
        " local {v_ch1}=0x5A31 local {v_ch2}=0x71C9 local {v_ch3}=0x42D7 \
         for {v_i}=1,{v_len}({v_source}) do \
         local {v_value}={v_byte}({v_source},{v_i}) \
         {v_ch1}=({v_ch1}*251+{v_value}+{v_i}*3)%65536 \
         {v_ch2}=({v_ch2}*277+{v_value}*7+{v_i}*13)%65536 \
         {v_ch3}=({v_ch3}*283+{v_value}*11+{v_i}*19)%65536 \
         end \
         local {v_cexpect1}={} local {v_cexpect2}={} local {v_cexpect3}={} \
         if {v_ch1}~={v_cexpect1} or {v_ch2}~={v_cexpect2} or {v_ch3}~={v_cexpect3} then error('Internal Error') end",
        num_expr(&mut rng, expected_ch1 as i64),
        num_expr(&mut rng, expected_ch2 as i64),
        num_expr(&mut rng, expected_ch3 as i64)
    );

    for layer in (0..10).rev() {
        let ls1 = &v_seeds[layer * 4];
        let ls2 = &v_seeds[layer * 4 + 1];
        let ls3 = &v_seeds[layer * 4 + 2];
        let ls4 = &v_seeds[layer * 4 + 3];
        let lbs = &v_blocksizes[layer];

        let _ = write!(
            out,
            " local {v_result}={{}} local {v_i}=1 \
             while {v_i}<={v_len}({v_source}) do \
             local {v_blocklen}=math.min({lbs},{v_len}({v_source})-{v_i}+1) \
             local {v_perm}={{}} \
             for {v_j}=1,{v_blocklen} do {v_perm}[{v_j}]={v_j}-1 end \
             {v_state}=({ls1}+{ls2}+{ls3}*{v_i}+{ls4}*{v_blocklen}+({v_i}-1)*{MIX_A})%65536 \
             for {v_j}={v_blocklen},2,-1 do \
             {v_state}=({v_state}*25173+13849+({v_j}-1)*97)%65536 \
             local {v_k}=({v_state}%{v_j})+1 \
             local {v_x}={v_perm}[{v_j}] {v_perm}[{v_j}]={v_perm}[{v_k}] {v_perm}[{v_k}]={v_x} \
             end \
             {v_state}=({ls1}+{ls3}+{v_i}*17+{v_blocklen}*{MIX_B})%65536 \
             local {v_previous}=({ls4}+{v_i}-1+{v_blocklen})%256 \
             local {v_decoded}={{}} \
             for {v_j}=1,{v_blocklen} do \
             local {v_original}={v_perm}[{v_j}] \
             local {v_absolute}={v_i}+{v_original} \
             {v_state}=({v_state}*25173+13849+{v_original}+({v_j}-1)+{v_blocklen})%65536 \
             local {v_value}={v_byte}({v_source},{v_i}+{v_j}-1) \
             {v_current}={v_value} \
             local {v_finalmix}=(math.floor({ls4}/256)+({v_j}-1)*17+{v_original}*31+{v_state})%256 \
             {v_value}={v_xor}({v_value},{v_finalmix}) \
             {v_feedback}={v_xor}({v_previous},math.floor({v_state}/256)) \
             {v_feedback}={v_xor}({v_feedback},{ls1}%256) \
             {v_feedback}={v_xor}({v_feedback},{v_absolute}*11)%256 \
             {v_value}={v_xor}({v_value},{v_feedback}) \
             local {v_x}=(({ls3}%256)+({v_j}-1)*29+({v_state}%256)+{v_absolute}*7+{v_blocklen}*{MIX_D})%256 \
             {v_value}={v_xor}({v_value},{v_x}) \
             local {v_add}={v_xor}({v_xor}(math.floor({v_state}/256)%256,{ls4}%256),{v_absolute}*13) \
             {v_add}={v_xor}({v_add},({v_j}-1)*{MIX_C})%256 \
             {v_value}=({v_value}-{v_add})%256 \
             local {v_rotation}=({ls2}+{v_original}+({v_j}-1)+{v_state}+{v_blocklen})%8 \
             if {v_rotation}~=0 then \
             local {v_x}=2^{v_rotation} \
             local {v_add}=2^(8-{v_rotation}) \
             {v_value}=({v_floor}({v_value}/{v_x})+(({v_value}%{v_x})*{v_add}))%256 \
             end \
             {v_decoded}[{v_original}+1]={v_value} \
             {v_previous}={v_current} \
             end \
             for {v_j}=1,{v_blocklen} do {v_insert}({v_result},{v_char}({v_decoded}[{v_j}])) end \
             {v_i}={v_i}+{v_blocklen} \
             end \
             {v_source}={v_concat}({v_result})"
        );
    }

    let _ = write!(
        out,
        " local {v_h1}=0x1357 local {v_h2}=0x2468 local {v_h3}=0x369C local {v_h4}=0x4ACE \
         for {v_i}=1,{v_len}({v_source}) do \
         local {v_value}={v_byte}({v_source},{v_i}) \
         {v_h1}=({v_h1}*257+{v_value}+{v_i})%65536 \
         {v_h2}=({v_h2}*263+{v_value}*3+{v_i}*7)%65536 \
         {v_h3}=({v_h3}*269+{v_value}*5+{v_i}*11)%65536 \
         {v_h4}=({v_h4}*271+{v_value}*7+{v_i}*17)%65536 \
         end \
         local {v_expect1}={} local {v_expect2}={} local {v_expect3}={} local {v_expect4}={} \
         if {v_h1}~={v_expect1} or {v_h2}~={v_expect2} or {v_h3}~={v_expect3} or {v_h4}~={v_expect4} then error('Internal Error') end \
         if {v_len}({v_source})~={} then error('Internal Error') end \
         if string.byte~={v_byte} or string.char~={v_char} or string.len~={v_len} or \
         table.concat~={v_concat} or table.insert~={v_insert} or math.floor~={v_floor} then \
         error('Runtime tamper detected') end \
         local {v_fn},{v_err}={v_load}({v_source}) \
         if not {v_fn} then error('Internal Error: '..tostring({v_err})) end \
         return {v_fn}(...) \
         end)(...)",
        num_expr(&mut rng, expected_h1 as i64),
        num_expr(&mut rng, expected_h2 as i64),
        num_expr(&mut rng, expected_h3 as i64),
        num_expr(&mut rng, expected_h4 as i64),
        num_expr(&mut rng, src.len() as i64)
    );

    Ok(out)
}


// ═════════════════════════════════════════════════════════════════════════════
// DEOBFUSCATOR (Scripting 404 v4.2 + Lua escape unwrapper)
// ═════════════════════════════════════════════════════════════════════════════

struct ExprParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> ExprParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn skip_ws(&mut self) {
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_whitespace() {
            self.pos += 1;
        }
    }

    fn parse_expr(&mut self) -> Option<i64> {
        let mut lhs = self.parse_term()?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            match self.bytes[self.pos] {
                b'+' => {
                    self.pos += 1;
                    lhs = lhs.checked_add(self.parse_term()?)?;
                }
                b'-' => {
                    self.pos += 1;
                    lhs = lhs.checked_sub(self.parse_term()?)?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_term(&mut self) -> Option<i64> {
        let mut lhs = self.parse_factor()?;
        loop {
            self.skip_ws();
            if self.pos >= self.bytes.len() {
                break;
            }
            match self.bytes[self.pos] {
                b'*' => {
                    self.pos += 1;
                    lhs = lhs.checked_mul(self.parse_factor()?)?;
                }
                b'/' => {
                    self.pos += 1;
                    let rhs = self.parse_factor()?;
                    if rhs == 0 {
                        return None;
                    }
                    lhs = lhs.checked_div(rhs)?;
                }
                _ => break,
            }
        }
        Some(lhs)
    }

    fn parse_factor(&mut self) -> Option<i64> {
        self.skip_ws();
        if self.pos >= self.bytes.len() {
            return None;
        }
        if self.bytes[self.pos] == b'-' {
            self.pos += 1;
            return self.parse_factor()?.checked_neg();
        }
        if self.bytes[self.pos] == b'+' {
            self.pos += 1;
            return self.parse_factor();
        }
        if self.bytes[self.pos] == b'(' {
            self.pos += 1;
            let val = self.parse_expr()?;
            self.skip_ws();
            if self.pos < self.bytes.len() && self.bytes[self.pos] == b')' {
                self.pos += 1;
                return Some(val);
            }
            return None;
        }
        let start = self.pos;
        while self.pos < self.bytes.len() && self.bytes[self.pos].is_ascii_digit() {
            self.pos += 1;
        }
        if start == self.pos {
            return None;
        }
        std::str::from_utf8(&self.bytes[start..self.pos])
            .ok()?
            .parse::<i64>()
            .ok()
    }
}

fn eval_lua_arith(expr: &str) -> Option<i64> {
    let mut p = ExprParser::new(expr);
    let val = p.parse_expr()?;
    p.skip_ws();
    if p.pos == p.bytes.len() {
        Some(val)
    } else {
        None
    }
}

fn unescape_lua_bytes(escaped: &str) -> Vec<u8> {
    let b = escaped.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\\' && i + 1 < b.len() {
            if b[i + 1].is_ascii_digit() {
                let mut val: u16 = 0;
                let mut digits = 0;
                while digits < 3 && i + 1 + digits < b.len() && b[i + 1 + digits].is_ascii_digit() {
                    val = val * 10 + (b[i + 1 + digits] - b'0') as u16;
                    digits += 1;
                }
                out.push((val & 0xFF) as u8);
                i += 1 + digits;
                continue;
            } else if b[i + 1] == b'x' && i + 3 < b.len() {
                if let Ok(s) = std::str::from_utf8(&b[i + 2..i + 4]) {
                    if let Ok(v) = u8::from_str_radix(s, 16) {
                        out.push(v);
                        i += 4;
                        continue;
                    }
                }
            } else {
                let ch = match b[i + 1] {
                    b'n' => b'\n',
                    b'r' => b'\r',
                    b't' => b'\t',
                    other => other,
                };
                out.push(ch);
                i += 2;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    out
}

pub fn deobfuscate_lua(source: &str) -> Result<String, String> {
    if source.trim().is_empty() {
        return Err("No Lua source was supplied.".to_string());
    }

    // Locate end of V_XOR helper: "%256 end"
    let xor_end_marker = "%256 end";
    if let Some(xor_pos) = source.find(xor_end_marker) {
        let mut cursor = xor_pos + xor_end_marker.len();
        let bytes = source.as_bytes();

        // Parse 52 consecutive `local <ident>=(...)` expressions:
        // 40 seeds + 10 block_sizes + token_zero + token_one
        let mut vals = Vec::with_capacity(52);
        while vals.len() < 52 && cursor < bytes.len() {
            while cursor < bytes.len() && bytes[cursor].is_ascii_whitespace() {
                cursor += 1;
            }
            if !source[cursor..].starts_with("local ") {
                break;
            }
            cursor += 6;
            while cursor < bytes.len() && bytes[cursor] != b'=' {
                cursor += 1;
            }
            if cursor >= bytes.len() {
                break;
            }
            cursor += 1; // skip '='
            let expr_start = cursor;
            let mut depth = 0i32;
            while cursor < bytes.len() {
                match bytes[cursor] {
                    b'(' => depth += 1,
                    b')' => {
                        depth -= 1;
                        cursor += 1;
                        if depth == 0 {
                            break;
                        }
                        continue;
                    }
                    b' ' | b'\n' | b'\r' | b'\t' if depth == 0 => break,
                    _ => {}
                }
                cursor += 1;
            }
            let expr_str = source[expr_start..cursor].trim();
            if let Some(v) = eval_lua_arith(expr_str) {
                vals.push(v);
            } else {
                break;
            }
        }

        if vals.len() == 52 {
            let mut seeds = [0u32; 40];
            for i in 0..40 {
                seeds[i] = (vals[i] & 0xFFFF) as u32;
            }
            let mut block_sizes = [0usize; 10];
            for i in 0..10 {
                block_sizes[i] = vals[40 + i].max(1) as usize;
            }
            let token_zero = (vals[50] & 0xFF) as u8;
            let token_one = (vals[51] & 0xFF) as u8;

            // Find V_PARTS={}
            if let Some(parts_decl) = source.find("={}") {
                // Find the last `local <v_parts>={}` before `="\`
                let search_area = &source[cursor..];
                if let Some(first_elem) = search_area.find("]=\"") {
                    // Extract all `<v_parts>[<idx>]="<str>"`
                    let mut p = first_elem;
                    // Walk back to find '['
                    while p > 0 && search_area.as_bytes()[p] != b'[' {
                        p -= 1;
                    }
                    // Walk back to find variable name start
                    let mut name_start = p;
                    while name_start > 0
                        && (search_area.as_bytes()[name_start - 1].is_ascii_alphanumeric()
                            || search_area.as_bytes()[name_start - 1] == b'_')
                    {
                        name_start -= 1;
                    }
                    let parts_var = &search_area[name_start..p];
                    let prefix = format!("{parts_var}[");
                    let mut frags: Vec<(usize, Vec<u8>)> = Vec::new();
                    let mut scan = name_start;
                    while let Some(rel) = search_area[scan..].find(&prefix) {
                        let idx_start = scan + rel + prefix.len();
                        let Some(rb) = search_area[idx_start..].find("]=\"") else {
                            break;
                        };
                        let idx_str = &search_area[idx_start..idx_start + rb];
                        let Ok(idx) = idx_str.parse::<usize>() else {
                            break;
                        };
                        let str_start = idx_start + rb + 3;
                        let Some(str_end_rel) = search_area[str_start..].find('"') else {
                            break;
                        };
                        let escaped = &search_area[str_start..str_start + str_end_rel];
                        frags.push((idx, unescape_lua_bytes(escaped)));
                        scan = str_start + str_end_rel + 1;
                    }

                    if !frags.is_empty() {
                        frags.sort_by_key(|(idx, _)| *idx);
                        let total_len: usize = frags.iter().map(|(_, v)| v.len()).sum();
                        let mut token_payload = Vec::with_capacity(total_len);
                        for (_, frag) in frags {
                            token_payload.extend_from_slice(&frag);
                        }
                        let encrypted10 = decode_binary_tokens(&token_payload, token_zero, token_one)?;
                        let mut buf = encrypted10;
                        for layer in (0..10).rev() {
                            let s = &seeds[layer * 4..layer * 4 + 4];
                            buf = decrypt_round(&buf, s[0], s[1], s[2], s[3], block_sizes[layer]);
                        }
                        return String::from_utf8(buf)
                            .map_err(|e| format!("Decoded payload is not valid UTF-8: {e}"));
                    }
                }
                let _ = parts_decl;
            }
        }
    }

    // Fallback: if the user pasted a string-escaped Lua snippet (e.g. \072\101\108\108\111)
    if source.contains('\\') {
        let unescaped = unescape_lua_bytes(source);
        if let Ok(txt) = String::from_utf8(unescaped) {
            if txt != source {
                return Ok(txt);
            }
        }
    }

    Err("Format tidak dikenali sebagai payload Scripting 404 v4.2 atau string Lua ter-escape.".to_string())
}

#[no_mangle]
pub extern "system" fn Java_com_scripting404_obfuscator_RustEngine_deobfuscate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    source: JString<'local>,
) -> jstring {
    let src_str: String = match env.get_string(&source) {
        Ok(s) => s.into(),
        Err(e) => return make_error_jstring(&mut env, &format!("JNI source error: {e}")),
    };

    match deobfuscate_lua(&src_str) {
        Ok(result) => {
            let payload = format!("OK:{result}");
            env.new_string(payload)
                .map(|s| s.into_raw())
                .unwrap_or(std::ptr::null_mut())
        }
        Err(err) => make_error_jstring(&mut env, &err),
    }
}

#[no_mangle]
pub extern "system" fn Java_com_scripting404_obfuscator_RustEngine_obfuscate<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    source: JString<'local>,
    level: JString<'local>,
    verify: jboolean,
) -> jstring {
    let src_str: String = match env.get_string(&source) {
        Ok(s) => s.into(),
        Err(e) => return make_error_jstring(&mut env, &format!("JNI source error: {e}")),
    };
    let lvl_str: String = match env.get_string(&level) {
        Ok(s) => s.into(),
        Err(e) => return make_error_jstring(&mut env, &format!("JNI level error: {e}")),
    };

    match obfuscate_lua(&src_str, &lvl_str, verify == JNI_TRUE) {
        Ok(result) => {
            let payload = format!("OK:{result}");
            env.new_string(payload)
                .map(|s| s.into_raw())
                .unwrap_or(std::ptr::null_mut())
        }
        Err(err) => make_error_jstring(&mut env, &err),
    }
}

fn make_error_jstring(env: &mut JNIEnv, msg: &str) -> jstring {
    let payload = format!("ERR:{msg}");
    env.new_string(payload)
        .map(|s| s.into_raw())
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let data = b"print('Hello from Scripting 404 Rust Engine!')\nlocal x = 12345";
        let enc = encrypt_round(data, 1234, 5678, 9101, 1121, 13);
        let dec = decrypt_round(&enc, 1234, 5678, 9101, 1121, 13);
        assert_eq!(dec, data);
    }

    #[test]
    fn test_token_roundtrip() {
        let data = b"\x00\xFF\x55\xAAhello";
        let enc = encode_binary_tokens(data, b'A', b'Z');
        let dec = decode_binary_tokens(&enc, b'A', b'Z').unwrap();
        assert_eq!(dec, data);
    }

    #[test]
    fn test_obfuscate_all_levels_verified() {
        let sample = "local a = 1 + 2\nprint('ok', a)";
        for lvl in ["light", "medium", "hard"] {
            let res = obfuscate_lua(sample, lvl, true).expect("obfuscate failed");
            assert!(res.starts_with("-- This file was protected using Scripting 404 Obfuscator v4.2"));
            assert!(res.contains("return(function(...)"));
        }
    }

    #[test]
    fn test_obfuscate_then_deobfuscate() {
        let sample = "-- Title: AutoFarm\nlocal a = 10\nprint('hello', a)";
        for lvl in ["light", "medium", "hard"] {
            let obf = obfuscate_lua(sample, lvl, false).expect("obfuscate failed");
            let deobf = deobfuscate_lua(&obf).expect("deobfuscate failed");
            assert_eq!(deobf, sample);
        }
    }
}


// ===== Android DEX inspection (offline, bounded parser) =====
fn dex_u16(data: &[u8], off: usize) -> Result<u16, String> {
    let b = data.get(off..off + 2).ok_or("DEX truncated while reading u16")?;
    Ok(u16::from_le_bytes([b[0], b[1]]))
}
fn dex_u32(data: &[u8], off: usize) -> Result<u32, String> {
    let b = data.get(off..off + 4).ok_or("DEX truncated while reading u32")?;
    Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}
fn dex_uleb(data: &[u8], mut off: usize) -> Result<(usize, usize), String> {
    let mut value = 0usize;
    let mut shift = 0;
    for _ in 0..5 {
        let byte = *data.get(off).ok_or("DEX truncated in ULEB128")?;
        off += 1;
        value |= ((byte & 0x7f) as usize).checked_shl(shift).ok_or("ULEB128 overflow")?;
        if byte & 0x80 == 0 { return Ok((value, off)); }
        shift += 7;
    }
    Err("Invalid ULEB128 value".to_string())
}
fn dex_string(data: &[u8], off: usize) -> Result<String, String> {
    let (_, mut p) = dex_uleb(data, off)?;
    let end = data[p..].iter().position(|b| *b == 0).map(|n| p+n)
        .ok_or("Unterminated DEX string")?;
    let value = String::from_utf8_lossy(&data[p..end]).into_owned();
    p = end;
    let _ = p;
    Ok(value)
}
pub fn inspect_dex(data: &[u8]) -> Result<String, String> {
    if data.len() < 112 { return Err("File is too small to be a DEX file.".into()); }
    if &data[0..4] != b"dex\n" || data[7] != 0 {
        return Err("Invalid DEX magic. Select an Android .dex file.".into());
    }
    let file_size = dex_u32(data, 32)? as usize;
    let header_size = dex_u32(data, 36)? as usize;
    if header_size != 112 || file_size > data.len() || file_size < 112 {
        return Err("Invalid DEX header or declared file size.".into());
    }
    let string_count = dex_u32(data, 56)? as usize;
    let string_off = dex_u32(data, 60)? as usize;
    let type_count = dex_u32(data, 64)? as usize;
    let type_off = dex_u32(data, 68)? as usize;
    let method_count = dex_u32(data, 88)? as usize;
    let method_off = dex_u32(data, 92)? as usize;
    let class_count = dex_u32(data, 96)? as usize;
    let class_off = dex_u32(data, 100)? as usize;
    for (name, count, off, width) in [
        ("string_ids", string_count, string_off, 4usize),
        ("type_ids", type_count, type_off, 4usize),
        ("method_ids", method_count, method_off, 8usize),
        ("class_defs", class_count, class_off, 32usize),
    ] {
        let bytes = count.checked_mul(width).ok_or("DEX table size overflow")?;
        if count > 2_000_000 || (count > 0 && (off < 112 || off.checked_add(bytes).filter(|e| *e <= file_size).is_none())) {
            return Err(format!("Invalid or out-of-range {name} table."));
        }
    }
    let mut strings = Vec::with_capacity(string_count);
    for i in 0..string_count {
        let off = dex_u32(data, string_off + i*4)? as usize;
        if off >= file_size { return Err("String data offset is out of range.".into()); }
        strings.push(dex_string(&data[..file_size], off)?);
    }
    let mut types = Vec::with_capacity(type_count);
    for i in 0..type_count {
        let idx = dex_u32(data, type_off + i*4)? as usize;
        types.push(strings.get(idx).cloned().unwrap_or_else(|| "<invalid-type>".into()));
    }
    let mut methods = Vec::with_capacity(method_count);
    for i in 0..method_count {
        let p = method_off + i*8;
        let class_idx = dex_u16(data, p)? as usize;
        let name_idx = dex_u32(data, p+4)? as usize;
        let owner = types.get(class_idx).cloned().unwrap_or_else(|| "<unknown>".into());
        let name = strings.get(name_idx).cloned().unwrap_or_else(|| "<unknown>".into());
        methods.push((owner, name));
    }
    let mut out = String::new();
    out.push_str("Scripting 404 — DEX Analysis\n");
    out.push_str("============================\n");
    out.push_str(&format!("File size: {} bytes\nDEX version: {}\nStrings: {}\nTypes: {}\nMethods: {}\nClasses: {}\n\n",
        file_size, String::from_utf8_lossy(&data[4..7]), string_count, type_count, method_count, class_count));
    out.push_str("CLASSES\n-------\n");
    for i in 0..class_count {
        let p = class_off + i*32;
        let class_idx = dex_u32(data, p)? as usize;
        let desc = types.get(class_idx).map(String::as_str).unwrap_or("<invalid-class>");
        out.push_str(desc);
        out.push('\n');
    }
    out.push_str("\nMETHOD INDEX\n------------\n");
    for (owner, name) in methods.iter().take(20000) {
        out.push_str(owner); out.push_str(" -> "); out.push_str(name); out.push('\n');
    }
    if methods.len() > 20000 { out.push_str("\n[Method list truncated at 20,000 entries]\n"); }
    out.push_str("\nSTRING POOL (first 2,000)\n------------------------\n");
    for (i, value) in strings.iter().take(2000).enumerate() {
        let clean: String = value.chars().filter(|c| !c.is_control() || *c == '\t').collect();
        out.push_str(&format!("[{i}] {clean}\n"));
    }
    if strings.len() > 2000 { out.push_str("\n[String pool truncated at 2,000 entries]\n"); }
    out.push_str("\nNOTE: This is structural DEX analysis, not full Java/Kotlin source reconstruction. ");
    out.push_str("Obfuscated identifiers cannot generally be restored without mapping/debug metadata.\n");
    Ok(out)
}

#[no_mangle]
pub extern "system" fn Java_com_scripting404_obfuscator_RustEngine_analyzeDex<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    encoded: JString<'local>,
) -> jstring {
    let input: String = match env.get_string(&encoded) {
        Ok(s) => s.into(),
        Err(e) => return make_error_jstring(&mut env, &format!("JNI input error: {e}")),
    };
    let decoded = match base64::Engine::decode(&base64::engine::general_purpose::STANDARD, input.as_bytes()) {
        Ok(bytes) => bytes,
        Err(_) => return make_error_jstring(&mut env, "Invalid Base64 file data."),
    };
    match inspect_dex(&decoded) {
        Ok(result) => env.new_string(format!("OK:{result}"))
            .map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut()),
        Err(err) => make_error_jstring(&mut env, &err),
    }
}
