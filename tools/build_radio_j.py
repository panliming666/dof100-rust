"""Build a private radio J profile via AradForge. Without --output, preflight only."""
import argparse, json, subprocess, pathlib, re, hashlib
from build_collection95 import I_SHA, J_SHA

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--forge', type=pathlib.Path, required=True)
    parser.add_argument('--pvf', type=pathlib.Path, required=True)
    parser.add_argument('--output', type=pathlib.Path)
    args = parser.parse_args()
    src, dest, forge = (args.pvf, args.output, args.forge)
    if hashlib.sha256(src.read_bytes()).hexdigest() != I_SHA:
        raise ValueError('expected radio I')
    if dest and dest.resolve().parent != src.resolve().parent:
        raise ValueError('keep output beside the input for AradForge readback')
    if dest and (dest.exists() or dest.is_symlink()):
        raise FileExistsError(dest)

    def start(s=src, out=None):
        return subprocess.Popen([forge, 'run', str(s), '--jsonl', '--quiet'] + (['-o', str(out)] if out else []), stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding='utf8')

    def do(**kw):
        proc.stdin.write(json.dumps(kw, ensure_ascii=False) + '\n')
        proc.stdin.flush()
        reply = json.loads(proc.stdout.readline())
        if not reply['ok']:
            raise RuntimeError(str(reply)[:300])
        return reply['result']

    def read(path, tok=True):
        chunks = []
        i = 1
        while True:
            o = do(op='read', path=path, start_line=i, max_lines=1000, **{'decompile_mode': 'nkpi_tokens'} if tok else {})
            chunks.append(o['content'])
            if not o.get('truncated'):
                return '\n'.join(chunks)
            if o['end_line'] < i:
                raise ValueError('inconsistent radio I tokens')
            i = o['end_line'] + 1

    def paths(cat):
        return {int(k): v for k, v in re.findall('(\\d+)\\s+\\x60([^\\x60]+)\\x60', read('list/' + cat + '.lst', False))}

    def stop():
        proc.stdin.close()
        if proc.wait():
            raise RuntimeError('AradForge failed')
    root = pathlib.Path(__file__).resolve().parents[1] / 'apps/native-host/resources/native-entry'
    rows = json.loads((root / 'hope-gear86.json').read_text('utf8'))
    ids = sorted({item[0] for row in rows for item in row[2]})
    if len(ids) != 1152:
        raise ValueError('unexpected equipment pool')
    proc = start()
    ep = paths('equipment')
    d = paths('dungeon')
    q = paths('quest')
    files = {i: ep[i] for i in ids}
    files.update({i: d[i] for i in [101, 102, 103, 104, 190, 191, 192, 193, 194, 8523]})
    files.update({i: q[i] for i in [6880, 4391, 4539, 2002, 2900, 6080, 6170]})
    files[54] = 'Town/BlackMarket.twn'
    files['dock'] = 'etc/dock/docksysteminfo.etc'
    files[490986850] = 'stackable/aradforge_economy/490986850.stk'
    files = {str(k): v for k, v in files.items()}
    ts = {k: read(path) for k, path in files.items()}
    stop()
    changed = {}

    def change(i, tag, *nums):
        t = changed.get(i, ts[i])
        pattern = '(\\t// "\\[' + re.escape(tag) + '\\]")' + '\\n0\\t-?\\d+' * len(nums)
        s, num = re.subn(pattern, lambda m: m[1] + ''.join(('\n0\t' + str(n) for n in nums)), t)
        if num != 1:
            raise ValueError((i, tag, num))
        changed[i] = s
    for i in ids:
        change(str(i), 'minimum level', 86)
    for k, x, y in [(101, 0, 0), (102, 0, 0), (103, 0, 0), (104, 0, 0), (190, 2, 0), (191, 3, 0), (192, 0, 0), (193, 1, 2), (194, 3, 0)]:
        i = str(k)
        if not f'[start map]"\n0\t{x}\n0\t{y}' in ts[i]:
            raise ValueError('inconsistent radio I tokens')
        change(i, 'seal door pos', x, y)
    change('490986850', 'rarity', 4)
    for k in [6880, 4391, 4539, 2002, 2900, 6080, 6170]:
        i = str(k)
        new = ts[i].replace('6\t66773498\t// "[meet npc]"', '6\t66804444\t// "[seeking]"')
        new = re.sub('(\\[pre required quest\\]")\\n0\\t6045\\n', '\\1\\n', new)
        changed[i] = new
        change(i, 'sub type', -1)
        change(i, 'int data', '3037\n0\t1')
        if k == 6170:
            change(i, 'level', 86)
    for tag in ('minimum required level', 'basis level'):
        change('8523', tag, 86)
    # Keep the other Harlem exits and both phase switches at native levels.
    area = '3\t44365434\t// "[area]"\n0\t'
    town = ts['54'].split(area)
    if len(town) != 6 or [t.split('\n')[0] for t in town[1:]] != list('01234'):
        raise ValueError('BlackMarket areas changed')
    for number in (1, 4):
        old = 90 if number == 1 else 95
        level = '3\t305308072\t// "[need level]"\n0\t'
        key = '3\t326904712\t// "[need quest]"\n0\t'
        block = town[number+1]
        if level + str(old) not in block or key + ('5936' if number == 1 else '6170') not in block:
            raise ValueError('BlackMarket permissions changed')
        town[number+1] = block.replace(level + str(old), level + '86').replace(key + '5936', key + '3427')
    changed['54'] = area.join(town)
    # Retain the common dock quest. Do not mark any Harlem story as cleared.
    rule = '0\t5936\n3\t238329276\t// "[open level condition]"\n0\t90\n'
    if ts['dock'].count(rule) != 1:
        raise ValueError('dock destinations changed')
    changed['dock'] = ts['dock'].replace(rule, rule.replace('5936', '3427').replace('\t90\n', '\t86\n'))
    if changed.keys() != files.keys() or not all(ts[k] != v for k, v in changed.items()):
        raise ValueError('inconsistent radio I tokens')
    batch = [dict(path=files[k], content=s) for k, s in changed.items()]
    proc = start()
    if not do(op='edit', batch=batch, dry_run=True).get('passed'):
        raise ValueError('preflight failed')
    stop()
    print('preflight', len(batch))
    if not dest:
        return
    proc = start(out=dest)
    if do(op='edit', batch=batch, reason='86 首房深渊、战利品、1无色前置、代号希望').get('count') != len(batch):
        raise ValueError('edit incomplete')
    stop()
    proc = start(dest)
    for i, s in changed.items():
        if read(files[i]).strip() != s.strip():
            raise ValueError(files[i])
    stop()
    digest = hashlib.sha256(dest.read_bytes()).hexdigest()
    print('verified', len(changed), digest)
    if digest != J_SHA:
        raise ValueError('different digest, do not pair with J server')
if __name__ == '__main__':
    main()
