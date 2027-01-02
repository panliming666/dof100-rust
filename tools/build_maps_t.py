"""Build native ordinary and annihilation Anton maps with AradForge."""
import argparse
from pathlib import Path
import hashlib
import xml.etree.ElementTree as ET

import build_items_q as q
from build_anton_challenge import registry
from maps_r import NATIVE

SOURCE = '88c6b9dd0e685e7bd564265483230d98c2dd210f5798244660085d418d6ea8f3'
WDM = 'worldmap/antonnormal.wdm'
CHALLENGE = 'dungeon/progression_86_100/challenges/anton.dgn'
ORDINARY = ['phase1/close_blacksmoke', 'phase1/strongleg_high', 'phase1/strongleg_lower',
            *(f'phase2/energycut_{i}' for i in range(1, 5)),
            *(f'phase2/blackvolcano_{i}' for i in range(1, 5)), 'phase2/antonheart']


def replace_once(s, before, after):
    if s.count(before) != 1:
        raise ValueError(before)
    return s.replace(before, after)


def panel(key, source):
    xml = source.replace('\r', '').strip()
    if hashlib.sha256(xml.encode()).hexdigest() != NATIVE[key][1]:
        raise ValueError(key)
    if key == 'antonnormal':
        # Native RDAR balloon. The regular six stages retain their original artwork.
        template, = [line for line in xml.splitlines() if 'dungeonIndex="NUM:9595"' in line]
        new = template.replace('NUM:9595"', 'NUM:61086"').replace('VECTOR:233, 430','VECTOR:180, 154')
        new = new.replace('IDC_WORLDMAP_BUTTON1"', 'IDC_WORLDMAP_BUTTON17"')
        xml = replace_once(xml, template, template+'\n'+new)
    ET.fromstring(xml)
    return (xml+'\n').replace('\n','\r\r\n')


def patch():
    changes = {}
    for key in NATIVE:
        path = f'worldmap/ui/{key}.xui'
        changes[path] = panel(key, q.read(path, False))
    changes[WDM] = replace_once(q.read(WDM), '0\t9607\n0\t-1\n3\t77275990',
                               '0\t9607\n0\t-1\n0\t61086\n0\t-1\n3\t77275990')
    # Move the existing shortcut off Underfoot. Keep Luke and the shrine.
    path = 'worldmap/underfoot.wdm'
    changes[path] = replace_once(q.read(path), '0\t61086\n0\t-1\n0\t61090', '0\t61090')
    path = 'worldmap/ui/underfoot.xui'
    old = q.read(path, False).replace('\r', '').strip()
    shortcut, = [line for line in old.splitlines() if 'dungeonIndex="NUM:61086"' in line]
    changes[path] = replace_once(old, shortcut+'\n', '').replace('\n', '\r\r\n')+'\r\r\n'
    path = 'etc/dungeonetc/antievilinfo.etc'
    rules = q.read(path)
    start = '3\t242862178\t// "[specific info]"'
    groups = rules.split(start)
    count = 0
    for i, group in enumerate(groups):
        if '"[wolrdmap index]"\n0\t28\n' in group and '"[dungeon index]"' in group:
            groups[i] = replace_once(group, '0\t3778\n', '0\t0\n')
            count += 1
    if count != len(ORDINARY):
        raise ValueError('ordinary fame')
    changes[path] = start.join(groups)
    path = 'etc/sequential_dungeon_info.etc'
    # CN100 only draws native gate 28 slots on the selected branch. Slot
    # zero stays open independently of the ordinary six stages (N589).
    seq = q.read(path)
    head, tail = seq.split('3\t305567544\t// "[sequential dungeon]"\n0\t42', 1)
    head = replace_once(head, '0\t6\n0\t1\n0\t9595','0\t7\n0\t1\n0\t9595')
    for route in range(1, 5):
        head = replace_once(head, f'0\t{route}\n0\t9595\n0\t9596',
                            f'0\t{route}\n0\t61086\n0\t9595\n0\t9596')
    head = replace_once(head, '0\t9607\n3\t305568048', '0\t9607\n0\t61086\n3\t305568048')
    i, j = head.index('"[disable by cleared sequence]"'), head.index('"[/disable by cleared sequence]"')
    rules = head[i:j].replace('0\t3\n0\t5\n','0\t4\n0\t6\n').replace('0\t1\n0\t5\n','0\t1\n0\t6\n')
    changes[path] = head[:i]+rules+head[j:]+'3\t305567544\t// "[sequential dungeon]"\n0\t42'+tail
    # Copy the two original phase-specific balance references. Keep the CN100
    # rooms, mechanics, map art, ordinary admission price and sequential gate.
    for name in ORDINARY:
        path = f'dungeon/anton_ordinary/{name}.dgn'
        src = q.read(path)
        ref = 'phase1/close_blacksmoke' if 'phase1/' in name else 'phase2/blackvolcano'
        guide = q.read(f'dungeon/anton_awakening/{ref}.dgn')
        table = '3\t48052692\t// "[monsterapc diff table]"'
        def block(raw, n):
            return '\n'.join(raw[raw.index(table):].splitlines()[:n])
        if 'Anton_2017.tbl' not in block(guide, 4) or 'Anton_Ordinary/' not in block(src,2):
            raise ValueError(name)
        src = replace_once(src, block(src,2), block(guide,4))
        changes[path] = replace_once(src, '"[minimum required level]"\n0\t85',
                                     '"[minimum required level]"\n0\t86')
    src = q.read(CHALLENGE)
    # Use the original non-guild Tomb card. Frame 1 is the guild variant.
    src = replace_once(src, 'chn_kronos.img"\n0\t1\n', 'chn_kronos.img"\n0\t0\n')
    changes[CHALLENGE] = replace_once(src, src.splitlines()[6],
        '6\t"86级开放，1至4人。入场消耗50个魔刹石和10万金币。每账号每周前2次通关有奖励。"')
    base = q.read('map/anton_ordinary/close_blacksmoke/(0,0)310353_start.map')
    grid = base[base.index('3\t222479904\t// "[map tile]"'):]
    if len(grid.splitlines()) != 4904 or not grid.endswith('"[/map tile]"'):
        raise ValueError('tile template')
    maps = registry('map',960000,960017)
    codes = ['BB'] + ['FF'] * 7 + ['MM','GG'] + ['FF'] * 7 + ['BB']
    for i, code in enumerate(codes):
        path = maps[960000+i]
        lines = q.read(path).splitlines()
        j = lines.index('3\t48052208\t// "[greed]"')+1
        lines[j] = f'6\t"{code} {code}"'
        body = '\n'.join(lines)
        if '"[map tile]"' not in body:
            body += '\n'+grid
        changes[path] = body
    return [dict(path=k,content=v) for k,v in changes.items()]


if __name__ == '__main__':
    ap = argparse.ArgumentParser()
    for arg in ('pvf','forge','output'):
        ap.add_argument('--'+arg, type=Path, required=True)
    args = q.args = ap.parse_args()
    if args.output.exists() or hashlib.sha256(args.pvf.read_bytes()).hexdigest()!=SOURCE:
        raise ValueError('expected growth S and a fresh destination')
    q.proc = q.open_pvf(args.pvf)
    if not q.call(op='status')['can_edit']:
        raise ValueError('read only')
    batch = patch()
    if not q.call(op='edit',batch=batch,dry_run=True).get('passed'):
        raise ValueError('preflight')
    q.close()
    q.proc = q.open_pvf(args.pvf,args.output)
    if q.call(op='edit',batch=batch,reason='保留原版安徒恩选图及能源中心，整合湮灭18房与暴走难度').get('count')!=len(batch):
        raise ValueError('incomplete')
    q.close()
    q.proc = q.open_pvf(args.output)
    for item in batch:
        p=item['path']
        if p.endswith('.xui'):
            if q.read(p,False).replace('\r','').strip()!=item['content'].replace('\r','').strip():
                raise ValueError(p)
        elif p.endswith(('.wdm', '.etc')) and q.read(p) != item['content']:
            raise ValueError(p)
        elif p.endswith('.map') and '"[map tile]"' not in q.read(p):
            raise ValueError(p)
        elif p == CHALLENGE and '50个魔刹石' not in q.read(p,False):
            raise ValueError(p)
        elif 'anton_ordinary/' in p and 'Anton_2017.tbl' not in q.read(p):
            raise ValueError(p)
    q.close()
    print('verified',hashlib.sha256(args.output.read_bytes()).hexdigest())
