"""Build and verify the S growth-client corrections with AradForge JSONL."""
import argparse
import hashlib
import json
from pathlib import Path
import re

import build_items_q as q
from build_items_r import mapping, verify

R = "ae338435fd91b680173369a5b8fa8786e2510d3d4cee78852ac2f6eaed23794f"
WINDOW = "ui/raid/shop/raidshopwindow.xui"
LEVELS = {**dict.fromkeys([*range(2680814, 2680819), 2749508, 2749643], 70),
          10005523: 86, 490000091: 86, 2683249: 99, 10002842: 90, 10002843: 90}


def replace_field(s, field, value):
    pattern = r'(3\t\d+\t// "\[' + re.escape(field) + r'\]"\n)[568]\t[^\n]+'
    result, n = re.subn(pattern, lambda m: m[1]+'6\t'+json.dumps(value, ensure_ascii=False), s)
    if n != 1:
        raise ValueError((field, n))
    return result


def patch(original):
    config = json.loads(Path(__file__).with_name('growth_s_labels.json').read_bytes())
    stk, eq = mapping('list/stackable.lst'), mapping('list/equipment.lst')
    ids = {**stk, **eq}
    edits = {}

    def get(i):
        return edits[ids[i]] if ids[i] in edits else q.read(ids[i])

    for code, label in config['labels'].items():
        i = int(code)
        edits[ids[i]] = replace_field(get(i), 'name', label)
    for category, items in config['fields'].items():
        for code, fields in items.items():
            i = int(code)
            assert ids[i].startswith(category+'/')
            s = get(i)
            for tag in fields:
                if tag == 'field image':
                    s = replace_field(s, tag, 'Item/FieldImage.img')
                else:
                    # Remove untranslated optional tags, never fabricate stats or effects.
                    pattern = r'3\t\d+\t// "\['+re.escape(tag)+r'\]"\n[568]\t[^\n]+\n?'
                    s, n = re.subn(pattern, '', s)
                    if n != 1:
                        raise ValueError((i, tag, n))
            edits[ids[i]] = s.strip()

    for i, old in LEVELS.items():
        pattern = r'(3\t\d+\t// "\[charactor\]"\n[56]\t[^\n]+\n0\t\d+\n0\t)'+str(old)+r'(?=\n)'
        s, n = re.subn(pattern, r'\g<1>100', get(i))
        if not n:
            raise ValueError((i, old))
        edits[stk[i]] = s
    glasses = iter(config['glasses'])
    def select(m):
        return m[1]+str(next(glasses))
    s, n = re.subn(r'(3\t\d+\t// "\[avatar\]"\n0\t)\d+', select, get(10310195))
    assert n == 14
    edits[stk[10310195]] = s
    edits[stk[495000887]] = get(495000887).replace(
        '318547360\t// "[package data selection]"', '82817758\t// "[package data]"').replace(
        '318547410\t// "[/package data selection]"', '82817788\t// "[/package data]"')
    template = get(3209)
    marker = '3\t82817680\t// "[stackable type]"'
    suffix = template[template.index(marker):].replace(
        '0\t3332\n0\t1000\n0\t10', '0\t2600014\n0\t100000\n0\t2').replace(
        '0\t3033\n0\t1000\n0\t30', '0\t490711015\n0\t100000\n0\t1')
    assert suffix.count('\n0\t100000\n') == 2
    old = get(497000068)
    edits[stk[497000068]] = replace_field(old[:old.index(marker)], 'explain',
        '开启后，获得2个瞬间移动药剂和1个土罐的袖珍罐。') + suffix
    path = 'etc/(r)cerashop.etc'
    s, n = re.subn(r'(0\t1504253\n0\t495001948\n0\t0\n0\t0\n0\t1031\n6\t[^\n]+\n0\t1\n0\t)70289\n',
                   r'\g<1>0\n', q.read(path))
    assert n == 1
    edits[path] = s
    if q.read(WINDOW) != original:
        edits[WINDOW] = original
    path = 'etc/additionalraidreward.etc'
    s = q.read(path)
    rows = re.findall(r'3\t88393732\t.*?3\t88394116[^\n]*\n', s, re.S)
    orphan, = [r for r in rows if re.findall(r'^0\t(\d+)$', r, re.M) == ['3','101298','20315']]
    assert len(rows) == 7 and 101298 not in mapping('list/itemshop.lst') and 20315 not in mapping('list/npc.lst')
    edits[path] = s.replace(orphan, '')
    return [dict(path=k, content=v) for k, v in sorted(edits.items())]


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    for arg in ('forge', 'base', 'pvf', 'output'):
        parser.add_argument('--'+arg, type=Path, required=True)
    a = q.args = parser.parse_args()
    if a.output.exists() or hashlib.sha256(a.pvf.read_bytes()).hexdigest() != R:
        raise ValueError('expected a fresh destination and R input')
    q.proc = q.open_pvf(a.base)
    window = q.read(WINDOW)
    q.close()
    q.proc = q.open_pvf(a.pvf)
    if not q.call(op='status')['can_edit']:
        raise ValueError('read only')
    batch = patch(window)
    if not q.call(op='edit', batch=batch, dry_run=True).get('passed'):
        raise ValueError('preflight')
    q.close()
    print('preflight', len(batch), flush=True)
    q.proc = q.open_pvf(a.pvf, a.output)
    if q.call(op='edit', batch=batch, reason='成长服道具本地化、礼盒、等级及攻坚商店配置').get('count') != len(batch):
        raise ValueError('incomplete transaction')
    q.close()
    q.proc = q.open_pvf(a.output)
    verify(batch)
    q.close()
    print('verified',len(batch),hashlib.sha256(a.output.read_bytes()).hexdigest())


if __name__ == '__main__':
    main()
