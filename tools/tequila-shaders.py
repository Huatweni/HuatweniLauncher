"""Makes the engine's fast programs out of Tequila's own (shaders/tequila, GPL-3.0-or-later, unchanged).

Tequila binds what such a program reads as root views (the .cbvs, .srvs, .tsrvs and .tuavs files beside a source).
This engine names the same entries through its table lists: this script swaps the declarations alone, compiles with the
Windows SDK's dxc and writes them all, with what each binds, into
crates/larp-gpu/src/shader_replace/builtin/tequila.bin (read by shader_replace/fast.rs).

    python tools/tequila-shaders.py [folder for the swapped sources]
"""
import concurrent.futures, glob, os, re, struct, subprocess, sys, tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, 'shaders', 'tequila')
OUT = os.path.join(ROOT, 'crates', 'larp-gpu', 'src', 'shader_replace', 'builtin', 'tequila.bin')
DXC = os.environ.get('DXC', r'C:\Program Files (x86)\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe')
PROFILE = {'compute': 'cs_6_6', 'pixel': 'ps_6_6'}
STAGE = {'compute': 0, 'pixel': 1}


def rows(stem, kind):
    path = os.path.join(SRC, f'{stem}.{kind}')
    shift, out = None, []
    if os.path.exists(path):
        for line in open(path, encoding='utf8'):
            w = line.split('#')[0].split()
            if w and w[0] == 'shift':
                shift = int(w[1])
            elif w:
                out.append((int(w[0]), int(w[1]), int(w[2]), w[3] if len(w) > 3 else ''))
    return shift, out


def run(*args):
    p = subprocess.run([DXC, '-nologo', *args], capture_output=True, text=True, encoding='utf8', errors='replace')
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:] or p.stdout[-3000:])
    if 'error:' in p.stderr:
        raise RuntimeError(p.stderr[-3000:])
    return p.stdout


def cbuffer_bytes(body, stem):
    """The size of a constant buffer's fields by HLSL's packing, in whole rows."""
    at = end = 0
    for field in filter(None, (f.strip() for f in body.split(';'))):
        m = re.fullmatch(r'(?:float|uint|int)([1-4]?)\s+\w+\s*(?:\[\s*(\d+)u?\s*\])?\s*(?::\s*packoffset\(c(\d+)(?:\.([xyzw]))?\))?', field)
        assert m, (stem, field)
        size, count = 4 * int(m[1] or 1), int(m[2]) if m[2] else 0
        if m[3]:
            at = 16 * int(m[3]) + 4 * 'xyzw'.index(m[4] or 'x')
        elif count or at % 16 + size > 16:
            at = (at + 15) // 16 * 16
        at += 16 * (count - 1) + size if count else size
        end = max(end, at)
    # At most PROMO_CBV_MAX_BYTES: some sources declare the whole 64 KiB.
    return min((end + 15) // 16 * 16, 65280)


def convert(stem, heap, work):
    hash_, stage = stem.split('.')
    (_, cbvs), (s1, srvs), (s2, tsrvs), (s3, tuavs) = (rows(stem, k) for k in ('cbvs', 'srvs', 'tsrvs', 'tuavs'))
    shift = next((s for s in (s1, s2, s3) if s is not None), None)
    source = os.path.join(SRC, stem + '.hlsl')
    flat = os.path.join(work, f'{stem}.{heap}.i')
    run('-T', PROFILE[stage], '-E', 'main', '-HV', '2021', '-D', f'LARP_VIEW_HEAP_SIZE={heap}u', '-I', SRC, '-P', '-Fi', flat, source)
    text = open(flat, encoding='utf8').read()
    text = re.sub(r'(?m)^#line.*$', '', text)
    text = re.sub(r'//[^\n]*', '', text)
    code = text
    if hash_ in ('7c649c422f6208e4', '6318f669e4f17d65'):
        # The strength of the vignette, as the launcher and the menu set it (the layer's constants, `hdr_vignette`).
        names = {'vigWeight = r260.w * falloff;': 'vigWeight = hw_vignette(r260.w * falloff);',
                 'float vigW = r220.w * vigTex.Sample(s1, rad).w;': 'float vigW = hw_vignette(r220.w * vigTex.Sample(s1, rad).w);'}
        if hash_[0] == '6':
            names = {'return c[38].w * ramp;': 'return hw_vignette(c[38].w * ramp);',
                     'float weight = c[34].w * vignette.Sample(s1, r).w;': 'float weight = hw_vignette(c[34].w * vignette.Sample(s1, r).w);'}
        for old, new in names.items():
            assert text.count(old) == 1, (stem, old)
            text = text.replace(old, new)
        text = ('cbuffer HwLayer : register(b13, space50) { uint4 hw_layer[8]; };\n'
                'float hw_vignette(float w) { return asfloat(hw_layer[6].y) > 0.5f ? w * asfloat(hw_layer[3].z) : w; }\n') + text
    entries, shifts, sizes = [], [], {}

    def swap(kind, reg, space, table, entry):
        nonlocal text
        at = re.search(rf'\b(\w+)\s*:\s*register\(\s*{kind}{reg}\s*,\s*space{space}\s*\)\s*;', text)
        if not at:
            return False
        start = max(text.rfind(c, 0, at.start()) for c in ';}') + 1
        start += len(text[start:at.start()]) - len(text[start:at.start()].lstrip())
        text = (f'{text[:start]}static {text[start:at.start()].strip()} {at[1]} = '
                f'ResourceDescriptorHeap[hw_slot(hw_t{table}[{entry >> 2}u][{entry & 3}u])];{text[at.end():]}')
        entries.append((table, entry))
        return True

    for reg, table, entry, shape in srvs:
        if swap('t', reg, 1, table, entry):
            shifts.append((table, entry, reg - 128))
    raw_base = max([r + 1 for r, _, _, s in tsrvs if s == 'raw'], default=0)
    for reg, table, entry, shape in tsrvs:
        if swap('t', reg, 2, table, entry) and shape == 'raw':
            shifts.append((table, entry, 15 - reg))
    for reg, table, entry, shape in tuavs:
        if swap('u', reg, 2, table, entry) and shape == 'raw':
            shifts.append((table, entry, 15 - raw_base - reg))
    promo = []
    for reg, table, entry, _ in cbvs:
        text, n = re.subn(rf'register\(\s*b{reg}\s*,\s*space1\s*\)', f'register(b{reg - 128}, space2)', text)
        if n:
            promo.append((reg - 128, table, entry))
    # Raw views that begin early (`shift` bits the host fills in at the dword the program reads them from).
    tables = {}
    for table, entry in entries:
        tables[table] = max(tables.get(table, 0), entry + 1)
    head = ''.join(f'cbuffer HwTable{t} : register(b{t}, space3) {{ uint4 hw_t{t}[{(n + 3) // 4}]; }};\n' for t, n in sorted(tables.items()))
    head += 'uint hw_slot(uint word) { return word & 0x1fffffffu; }\n'
    left = re.findall(r'register\([^)]*space2[^)]*\)', text)
    assert all(re.match(r'register\(b\d, space2\)', r) for r in left), (stem, left)
    # A program may still read a table's list itself (t252, plain slots only).
    lists = int(bool(re.search(r'register\(\s*t252\s*,', code)))
    if not any(s for _, s in (rows(stem, k) for k in ('cbvs', 'srvs', 'tsrvs', 'tuavs'))):
        # Bound as the translation binds it (fast.rs `PLAIN`); one that counts the view heap itself gets this one's size.
        lists = 2
        text = text.replace('999999u', f'{heap - 1}u').replace('606783u', f'{heap - 1 - (1 << 17) - (1 << 18)}u')
    path = os.path.join(work, f'{stem}.{heap}.hlsl')
    done = os.path.exists(path) and open(path, encoding='utf8').read() == head + text
    open(path, 'w', encoding='utf8', newline='\n').write(head + text)
    out = os.path.join(work, f'{stem}.{heap}.dxil')
    first = os.path.join(work, f'{stem}.1000000')
    if heap != 1000000 and open(first + '.hlsl', encoding='utf8').read() == head + text:
        out = first + '.dxil'
    elif not (done and os.path.exists(out)):
        run('-T', PROFILE[stage], '-E', 'main', '-HV', '2021', '-O3', '-Qstrip_debug', '-Fo', out + '.part', path)
        os.replace(out + '.part', out)
    for reg, _, _ in promo:
        body = re.search(rf'register\(b{reg}, space2\)\s*\{{([^}}]*)\}}', text)[1]
        sizes[reg] = cbuffer_bytes(body, stem)
    promo = [(r, t, e, sizes[r]) for r, t, e in promo if r in sizes]
    return dict(hash=int(hash_, 16), stage=STAGE[stage], lists=lists, shift=shift, tables=sorted(tables.items()), promo=promo,
                entries=sorted(set(entries)), shifts=shifts, dxil=open(out, 'rb').read())


def pack(p, wide):
    b = struct.pack('<QBBH', p['hash'], p['stage'], p['lists'], 0xffff if p['shift'] is None else p['shift'])
    b += struct.pack('<B', len(p['tables'])) + b''.join(struct.pack('<BI', *t) for t in p['tables'])
    b += struct.pack('<B', len(p['promo'])) + b''.join(struct.pack('<BBHI', *c) for c in p['promo'])
    b += struct.pack('<H', len(p['entries'])) + b''.join(struct.pack('<BI', *e) for e in p['entries'])
    b += struct.pack('<B', len(p['shifts'])) + b''.join(struct.pack('<BIB', *s) for s in p['shifts'])
    same = wide['dxil'] == p['dxil']
    b += struct.pack('<II', len(p['dxil']), 0 if same else len(wide['dxil'])) + p['dxil']
    return b + (b'' if same else wide['dxil'])


def main():
    work = sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp()
    os.makedirs(work, exist_ok=True)
    stems = sorted(os.path.basename(p)[:-5] for p in glob.glob(os.path.join(SRC, '*.*.hlsl')))
    # A pixel stage has room for four promoted constant buffers (`stage_max_promo`).
    over = [s for s in stems if s.endswith('.pixel') and max((r for r, *_ in rows(s, 'cbvs')[1]), default=0) > 131]
    print('left to the translation:', *over)
    stems = [s for s in stems if s not in over]

    def one(stem):
        try:
            return stem, convert(stem, 1000000, work), convert(stem, 2097152, work)
        except Exception as e:  # noqa: BLE001 - every failure is listed at the end
            return stem, e, None
    with concurrent.futures.ThreadPoolExecutor(max(1, os.cpu_count() * 3 // 4)) as pool:
        made = list(pool.map(one, stems))
    bad = [(s, e) for s, e, w in made if w is None]
    for s, e in bad:
        print('FAILED', s, str(e)[:900])
    if bad:
        sys.exit(1)
    data = b'HWFP0001' + struct.pack('<I', len(made)) + b''.join(pack(p, w) for _, p, w in made)
    open(OUT, 'wb').write(data)
    print(len(made), 'programs,', len(data), 'bytes')


main()
