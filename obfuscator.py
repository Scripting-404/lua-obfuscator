"""
Obfuscator source-to-source untuk Lua/Luau (Roblox).

Level: lexical/source obfuscation kuat —
  1) enkripsi setiap string literal secara individual (XOR, key acak per string)
  2) penyamaran angka literal jadi ekspresi aritmatika
  3) control-flow flattening: statement top-level dibungkus dispatcher
     while/if berbasis state-variable, diselingi junk state (dead code)
  4) semua di-minify jadi satu baris, nama variabel bantuan acak

INI BUKAN VM bytecode obfuscator (seperti Luraph). Ini transformasi
source-to-source: hasilnya tetap kode Lua biasa, hanya dibuat jauh lebih
sulit dibaca & di-static-analyze dibanding source asli. Untuk proteksi
tingkat VM sungguhan dibutuhkan compiler + custom bytecode interpreter
(proyek terpisah yang jauh lebih besar).

Batasan yang diketahui (demi keamanan/korektnya hasil):
  - Tidak melakukan rename variabel (butuh full parser Lua utk aman).
  - Long string [[ ]] / long comment --[[ ]] tidak dienkripsi, hanya
    dilindungi (di-skip) agar penghitungan blok tetap akurat.
  - Pemisahan statement top-level berbasis baris + pelacakan kata kunci
    blok (function/if/for/while/do/repeat...end/until). Bekerja baik untuk
    script dengan format wajar; script yang sangat tidak lazim (banyak
    statement disambung dalam satu baris tanpa pemisah jelas) bisa saja
    tergabung jadi satu chunk — tetap aman secara semantik, hanya kurang
    "pecah".
"""

import random
import re


# --------------------------------------------------------------------------
# Tokenizer ringan: hanya untuk memisahkan STRING / LONGSTRING / COMMENT /
# LONGCOMMENT dari CODE biasa, supaya pass berikutnya tidak salah mengubah
# isi string/komentar.
# --------------------------------------------------------------------------

_LONG_OPEN_RE = re.compile(r"\[(=*)\[")


def _match_long_bracket(src, i):
    """Jika src[i:] diawali '[=*[', kembalikan (isi, panjang_total)."""
    m = _LONG_OPEN_RE.match(src, i)
    if not m:
        return None
    eqs = m.group(1)
    close = "]" + eqs + "]"
    end = src.find(close, m.end())
    if end == -1:
        return None
    full_end = end + len(close)
    return src[i:full_end], full_end - i


def tokenize(src):
    """Yield (kind, text). kind: CODE, STRING, LONGSTRING, COMMENT, LONGCOMMENT."""
    i, n = 0, len(src)
    buf_start = 0

    def flush_code(upto):
        if upto > buf_start:
            yield ("CODE", src[buf_start:upto])

    tokens = []
    while i < n:
        c = src[i]

        if c == "-" and src[i:i + 2] == "--":
            lb = _match_long_bracket(src, i + 2)
            if lb is not None:
                text, length = lb
                tokens.append(("CODE", src[buf_start:i]))
                tokens.append(("LONGCOMMENT", "--" + text))
                i += 2 + length
                buf_start = i
                continue
            nl = src.find("\n", i)
            end = nl if nl != -1 else n
            tokens.append(("CODE", src[buf_start:i]))
            tokens.append(("COMMENT", src[i:end]))
            i = end
            buf_start = i
            continue

        if c in ("'", '"'):
            j = i + 1
            while j < n:
                if src[j] == "\\":
                    j += 2
                    continue
                if src[j] == c or src[j] == "\n":
                    j += 1
                    break
                j += 1
            else:
                j = n
            tokens.append(("CODE", src[buf_start:i]))
            tokens.append(("STRING", src[i:j]))
            i = j
            buf_start = i
            continue

        if c == "[":
            lb = _match_long_bracket(src, i)
            if lb is not None:
                text, length = lb
                tokens.append(("CODE", src[buf_start:i]))
                tokens.append(("LONGSTRING", text))
                i += length
                buf_start = i
                continue

        i += 1

    tokens.append(("CODE", src[buf_start:i]))
    return [t for t in tokens if t[1] != ""]


# --------------------------------------------------------------------------
# 1) Enkripsi string literal
# --------------------------------------------------------------------------

_ESCAPES = {
    "a": "\a", "b": "\b", "f": "\f", "n": "\n", "r": "\r",
    "t": "\t", "v": "\v", "\\": "\\", '"': '"', "'": "'", "\n": "\n",
}


def _unescape_lua_string(body):
    """body = isi string tanpa quote pembuka/penutup. None jika ada escape
    yang tidak kita dukung (lebih aman dilewati daripada salah decode)."""
    out = []
    i, n = 0, len(body)
    while i < n:
        c = body[i]
        if c != "\\":
            out.append(c)
            i += 1
            continue
        i += 1
        if i >= n:
            return None
        e = body[i]
        if e in _ESCAPES:
            out.append(_ESCAPES[e])
            i += 1
        elif e.isdigit():
            j = i
            while j < n and j < i + 3 and body[j].isdigit():
                j += 1
            out.append(chr(int(body[i:j])))
            i = j
        elif e == "x":
            hexpart = body[i + 1:i + 3]
            if len(hexpart) != 2:
                return None
            out.append(chr(int(hexpart, 16)))
            i += 3
        else:
            return None
    return "".join(out)


def _names(count, used):
    out = []
    while len(out) < count:
        cand = "_" + "".join(random.choices("Il1O0_", k=random.randint(6, 10)))
        if cand not in used:
            used.add(cand)
            out.append(cand)
    return out


def _encrypt_strings(tokens):
    new_tokens = []
    for kind, text in tokens:
        if kind != "STRING":
            new_tokens.append((kind, text))
            continue
        quote = text[0]
        body = text[1:-1]
        value = _unescape_lua_string(body)
        if value is None:
            new_tokens.append((kind, text))
            continue
        data = value.encode("utf-8")
        key = random.randint(1, 250)
        enc = [b ^ key for b in data]
        table_src = "{" + ",".join(str(b) for b in enc) + "}"
        replacement = f"(_D({table_src},{key}))"
        new_tokens.append(("CODE", replacement))
    return new_tokens


# --------------------------------------------------------------------------
# 2) Penyamaran angka literal (hanya CODE token, integer desimal sederhana)
# --------------------------------------------------------------------------

_NUMBER_RE = re.compile(r"(?<![\w.])\d+(?![\w.eExX])")


def _obfuscate_numbers(tokens):
    def repl(m):
        v = int(m.group(0))
        if v == 0 or v > 10 ** 9:
            return m.group(0)
        r = random.randint(0, v)
        a, b = r, v - r
        if random.random() < 0.5:
            return f"({a}+{b})"
        pad = random.randint(1, 1000)
        return f"({v + pad}-{pad})"

    new_tokens = []
    for kind, text in tokens:
        if kind == "CODE":
            text = _NUMBER_RE.sub(repl, text)
        new_tokens.append((kind, text))
    return new_tokens


# --------------------------------------------------------------------------
# 3) Control-flow flattening
# --------------------------------------------------------------------------

_KEYWORD_RE = re.compile(r"\b(function|if|for|while|do|repeat|end|until)\b")
_FOR_WHILE_DO_RE = re.compile(r"\b(for|while)\b.*?\bdo\b", re.DOTALL)


def _blank(text):
    return "".join(ch if ch == "\n" else " " for ch in text)


def _mask_non_code(tokens):
    """Untuk analisis depth SAJA: isi STRING/LONGSTRING/COMMENT/LONGCOMMENT
    diganti spasi (newline dipertahankan) supaya aman dipindai kata kunci."""
    out = []
    for kind, text in tokens:
        out.append(text if kind == "CODE" else _blank(text))
    return "".join(out)


def _strip_comments(tokens):
    """Untuk OUTPUT akhir: hanya COMMENT/LONGCOMMENT yang dikosongkan
    (dibuang dari hasil). CODE dan LONGSTRING (data string asli) tetap utuh,
    supaya tidak merusak isi string literal panjang."""
    out = []
    for kind, text in tokens:
        if kind in ("COMMENT", "LONGCOMMENT"):
            out.append(_blank(text))
        else:
            out.append(text)
    return "".join(out)


def _blank_for_while_do(masked):
    def repl(m):
        whole = m.group(0)
        # kosongkan 3 char terakhir ('do') saja, sisanya dipertahankan
        return whole[:-2] + "  "
    return _FOR_WHILE_DO_RE.sub(repl, masked)


_OPEN_BRACKETS = "([{"
_CLOSE_BRACKETS = ")]}"


def _line_depths(depth_source):
    """Kembalikan (depth_keyword, depth_bracket) KUMULATIF di akhir tiap baris.
    depth_bracket melacak (){}[] supaya table constructor / argumen pemanggilan
    fungsi yang menyambung beberapa baris tidak ikut terpotong jadi beberapa
    state yang terpisah (itu akan merusak sintaksnya)."""
    kw_depths = []
    br_depths = []
    kw_depth = 0
    br_depth = 0
    for line in depth_source.splitlines(keepends=True):
        for kw in _KEYWORD_RE.findall(line):
            if kw in ("end", "until"):
                kw_depth -= 1
            else:
                kw_depth += 1
        for ch in line:
            if ch in _OPEN_BRACKETS:
                br_depth += 1
            elif ch in _CLOSE_BRACKETS:
                br_depth -= 1
        kw_depths.append(kw_depth)
        br_depths.append(br_depth)
    return kw_depths, br_depths


def _no_split_lines(tokens):
    """Indeks baris yang TIDAK BOLEH jadi akhir chunk karena berada di
    tengah token multi-baris (long string [[ ]]) yang belum selesai —
    memotongnya akan merusak literal tersebut."""
    forbidden = set()
    line_no = 0
    for kind, text in tokens:
        n_newlines = text.count("\n")
        if kind == "LONGSTRING" and n_newlines > 0:
            # semua baris SEBELUM baris penutup ']]' dilarang jadi batas chunk
            for ln in range(line_no, line_no + n_newlines):
                forbidden.add(ln)
        line_no += n_newlines
    return forbidden


def _chunk_statements(full_source):
    tokens = tokenize(full_source)
    depth_mask = _mask_non_code(tokens)
    depth_source = _blank_for_while_do(depth_mask)
    kw_depths, br_depths = _line_depths(depth_source)
    no_split = _no_split_lines(tokens)

    # komentar dibuang dari output, tapi long-string (data asli) dipertahankan
    output_source = _strip_comments(tokens)
    lines = output_source.splitlines(keepends=True)
    chunks = []
    cur = []
    for idx, (line, kd, bd) in enumerate(zip(lines, kw_depths, br_depths)):
        cur.append(line)
        if kd <= 0 and bd <= 0 and idx not in no_split:
            text = "".join(cur)
            if text.strip() and not all(
                ln.strip() == "" or ln.strip().startswith("--")
                for ln in text.splitlines()
            ):
                chunks.append(text)
            cur = []
    if cur:
        text = "".join(cur)
        if text.strip():
            chunks.append(text)
    return chunks


_JUNK_SNIPPETS = [
    "local {a}={n1} local {b}={n2} {a}={a}+{b}",
    "local {a}={n1} if {a}>{n2} then {a}={a}-1 end",
    "local {a}={{{n1},{n2}}} local {b}=#{a}",
    "local {a}=({n1}+{n2})*1",
]


def _make_junk():
    a, b = _names(2, set())
    n1, n2 = random.randint(1, 999), random.randint(1, 999)
    tpl = random.choice(_JUNK_SNIPPETS)
    return tpl.format(a=a, b=b, n1=n1, n2=n2)


def _flatten(chunks):
    used_names = set()
    sv = _names(1, used_names)[0]

    n_real = len(chunks)
    n_junk = random.randint(max(1, n_real // 2), n_real + 2)
    total = n_real + n_junk

    ids = list(range(1001, 1001 + total * 7, 7))
    random.shuffle(ids)
    ids = ids[:total]

    sequence = []
    real_iter = list(chunks)
    junk_left = n_junk
    for idx, chunk in enumerate(real_iter):
        sequence.append(("real", chunk))
        if junk_left > 0 and random.random() < 0.6:
            sequence.append(("junk", _make_junk()))
            junk_left -= 1
    while junk_left > 0:
        sequence.append(("junk", _make_junk()))
        junk_left -= 1

    state_ids = ids[: len(sequence)]

    out = []
    for i, ((kind, code), sid) in enumerate(zip(sequence, state_ids)):
        is_last = i == len(sequence) - 1
        next_sid = 0 if is_last else state_ids[i + 1]

        stripped_lines = [ln.strip() for ln in code.splitlines() if ln.strip()]
        ends_with_return = bool(stripped_lines) and re.match(
            r"^return(\s|$)", stripped_lines[-1]
        )

        body = code if ends_with_return else code.rstrip() + f"\n{sv}={next_sid}\n"
        kw = "if" if i == 0 else "elseif"
        out.append(f"{kw} {sv}=={sid} then\n{body}\n")

    first_sid = state_ids[0] if state_ids else 0
    dispatcher_body = "".join(out)

    return (
        f"local {sv}={first_sid}\n"
        f"while {sv}~=0 do\n"
        f"{dispatcher_body}"
        f"end\n"
        f"end\n"
    )


# --------------------------------------------------------------------------
# Pipeline utama
# --------------------------------------------------------------------------

def obfuscate(source: str) -> str:
    tokens = tokenize(source)
    tokens = _encrypt_strings(tokens)
    tokens = _obfuscate_numbers(tokens)
    transformed = "".join(t[1] for t in tokens)

    chunks = _chunk_statements(transformed)
    if not chunks:
        chunks = [transformed]

    flattened = _flatten(chunks)

    decoder = (
        "local bit32=bit32\n"
        "local function _D(t,k) local r={} for i=1,#t do "
        "r[i]=string.char(bit32.bxor(t[i],k)) end return table.concat(r) end\n"
    )

    result = "-- obfuscated\n" + decoder + flattened
    return result


if __name__ == "__main__":
    import sys

    src = open(sys.argv[1], encoding="utf-8").read()
    print(obfuscate(src))
