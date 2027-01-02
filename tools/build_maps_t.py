"""Restore the native CN100 map cards and the five-map 95 Anton Awakening route via AradForge."""
import argparse
from pathlib import Path
import hashlib
import xml.etree.ElementTree as ET

import build_items_q as q
from maps_r import NATIVE

SOURCE = '88c6b9dd0e685e7bd564265483230d98c2dd210f5798244660085d418d6ea8f3'
# 95 JP 2.2.7 worldmap/antonawakening.wdm and the matching CN100 scripts.
# 5096 is the separate DPL 2017 time trial. Do not expose it as a hunt.
HUNTS = {
    243: 'dungeon/anton_awakening/phase1/close_blacksmoke.dgn',
    244: 'dungeon/anton_awakening/phase1/strongleg_high.dgn',
    245: 'dungeon/anton_awakening/phase1/strongleg_lower.dgn',
    246: 'dungeon/anton_awakening/phase2/energycut.dgn',
    247: 'dungeon/anton_awakening/phase2/blackvolcano.dgn',
}
ROOMS = {
    58436: 'map/243_close_blacksmoke/(0,0)58436_start.map',
    58437: 'map/243_close_blacksmoke/(1,0)58437_normal.map',
    58438: 'map/243_close_blacksmoke/(2,0)58438_normal.map',
    58439: 'map/243_close_blacksmoke/(3,0)58439_boss.map',
    58440: 'map/244_strongleg_high/(1,1)58440_start.map',
    58441: 'map/244_strongleg_high/(0,1)58441_normal.map',
    58442: 'map/244_strongleg_high/(2,1)58442_normal.map',
    58443: 'map/244_strongleg_high/(1,0)58443_boss.map',
    58444: 'map/245_strongleg_lower/(0,4)58444_start.map',
    58445: 'map/245_strongleg_lower/(0,3)58445_normal.map',
    58446: 'map/245_strongleg_lower/(0,2)58446_normal.map',
    58447: 'map/245_strongleg_lower/(0,1)58447_normal.map',
    58448: 'map/245_strongleg_lower/(0,0)58448_boss.map',
    58449: 'map/246_energycut/58449(0,0)n.map',
    58450: 'map/246_energycut/58450(1,0)n.map',
    58451: 'map/246_energycut/58451(2,0)n.map',
    58452: 'map/246_energycut/58452(3,0)n.map',
    58453: 'map/246_energycut/58453(0,1)n.map',
    58454: 'map/246_energycut/58454(1,1)n.map',
    58455: 'map/246_energycut/58455(2,1)n.map',
    58456: 'map/246_energycut/58456(3,1)n.map',
    58457: 'map/246_energycut/58457(0,2)b.map',
    58458: 'map/246_energycut/58458(2,2)n.map',
    58459: 'map/246_energycut/58459(1,2)n.map',
    58460: 'map/246_energycut/58460(3,2)s.map',
    58461: 'map/247_blackvolcano/58461(0,1)s.map',
    58462: 'map/247_blackvolcano/58462(1,1)n.map',
    58463: 'map/247_blackvolcano/58463(1,0)n.map',
    58464: 'map/247_blackvolcano/58464(2,0)n.map',
    58465: 'map/247_blackvolcano/58465(3,0)n.map',
    58466: 'map/247_blackvolcano/58466(3,1)n.map',
    58467: 'map/247_blackvolcano/58467(4,1)b.map',
}
WDM = 'worldmap/antonawakening.wdm'
FLEET = 'town/battleship_normal.twn'


def panel(key, source):
    # CN100 XUI needs native CR CR LF framing, including EOF. Names are
    # already part of the original sprite_worldmap_selectdungeonslot.NPK.
    xml = source.replace('\r', '').strip()
    if hashlib.sha256(xml.encode()).hexdigest() != NATIVE[key][1]:
        raise ValueError(key)
    ET.fromstring(xml)
    return (xml+'\n').replace('\n', '\r\r\n')


def replace_once(s, before, after):
    if s.count(before) != 1:
        raise ValueError(before)
    return s.replace(before, after)


def append_list(path, entries):
    body = q.read(path)
    for code, file in entries.items():
        if f'\n0\t{code}\n' in body or file.lower() in body.lower():
            raise ValueError((code, file))
        body += f'\n0\t{code}\n6\t"{file}"'
    return body


def patch():
    changes = {}
    for key in NATIVE:
        path = f'worldmap/ui/{key}.xui'
        changes[path] = panel(key, q.read(path, False))
    changes[WDM] = replace_once(q.read(WDM), '0\t5096\n0\t-1\n', '')
    path = 'worldmap/ui/antonawakening.xui'
    xml = q.read(path, False).replace('\r', '')
    xml = '\n'.join(line for line in xml.splitlines() if 'dungeonIndex="NUM:5096"' not in line)
    ids = {int(c.get('dungeonIndex')[4:]) for c in ET.fromstring(xml).iter('CNUIControlWorldmapBalloonForRDAR')}
    if ids != set(HUNTS):
        raise ValueError('awakening cards')
    changes[path] = (xml+'\n').replace('\n','\r\r\n')
    changes['list/dungeon.lst'] = append_list('list/dungeon.lst', HUNTS)
    changes['list/map.lst'] = append_list('list/map.lst', ROOMS)
    # The second original deck keeps gate 28. Use the lower edge of the
    # main deck for 41, leaving the town transitions and NPCs untouched.
    changes[FLEET] = replace_once(q.read(FLEET), '6\t11062\t// "[normal]"',
                                  '6\t326858408\t// "[dungeon gate]"\n0\t41')
    for tail in ('main', 'main_hide'):
        path = f'map/town/battleship2/battleship_{tail}.map'
        body = q.read(path)
        for tag, addition in [('221582514', '0\t1190\n0\t461\n0\t220\n0\t50\n0\t-1\n0\t-1'),
                              ('221585626', '0\t0\n0\t0\n0\t30\n6\t"暴走安徒恩"')]:
            needle = f'3\t{tag}\t// '
            body = replace_once(body, needle, addition+'\n'+needle)
        # Every rectangle has exactly three numeric label fields and one name.
        for field, width in [('town movable area', 6), ('town movable area name', 4)]:
            rows = body.split(f'"[{field}]"\n')[1].split(f'"[/{field}]"')[0].splitlines()[:-1]
            if len(rows) != width * 3 or any(not row.startswith('0\t') for row in rows[-width:-1]):
                raise ValueError((path, field))
        changes[path] = body
    # CN100 Black Fog has a default 70x70 empty tile grid. Reuse its
    # exact token block for retired maps with no tile data.
    base = q.read('map/anton_ordinary/close_blacksmoke/(0,0)310353_start.map')
    grid = base[base.index('3\t222479904\t// "[map tile]"'):]
    if len(grid.splitlines()) != 4904 or not grid.endswith('"[/map tile]"'):
        raise ValueError('tile template')
    for num, path in ROOMS.items():
        s = q.read(path)
        if num == 58461:
            # The 95 starter also has a companion team. CN100 retained the
            # team slots but dropped the APC section. Match the four real spawns.
            start = s.index('3\t221608428\t// "[monster team]"')
            end = s.index('3\t221603928\t// "[/monster specific AI]"')
            if s[start:end].count('"[normal]"') != 8 or s[:start].count('"[fixed]"') != 4:
                raise ValueError('unexpected volcano team')
            s = s[:start] + '3\t221603884\t// "[monster specific AI]"\n' + '6\t11062\t// "[normal]"\n'*4 + s[end:]
            normal = q.read('map/anton_ordinary/blackvolcano/9603_310394(0,1)s.map')
            event = normal[normal.index('3\t221577518\t'):normal.index('3\t221577620\t')]
            if '"[/event monster position]"' not in event:
                raise ValueError('missing volcano event positions')
            s = replace_once(s, '3\t221577620\t', event + '3\t221577620\t')
        if '"[map tile]"' not in s:
            s += '\n'+grid
        changes[path] = s
    path = 'etc/sequential_dungeon_info.etc'
    seq = q.read(path)
    # Use the original linear sequence syntax, retaining the branched gate 28.
    opening = seq.split('\n0\t109\n')[0].splitlines()[-1]
    closing = '3\t305568342\t// "[/sequential dungeon]"'
    template = '\n'.join([opening, '0\t109', '3\t28110410\t// "[dungeon index check]"',
                          '0\t4124', '0\t4125', '0\t4126',
                          '3\t28110454\t// "[/dungeon index check]"', closing])
    if template not in seq or '"[sequential dungeon]"' not in opening or '\n0\t41\n' in seq:
        raise ValueError('unexpected sequence gates')
    awakening = replace_once(template, '0\t109\n', '0\t41\n')
    changes[path] = seq + '\n' + replace_once(
        awakening, '0\t4124\n0\t4125\n0\t4126', '\n'.join(f'0\t{i}' for i in HUNTS))
    return [dict(path=k, content=v) for k,v in changes.items()]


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
    if q.call(op='edit',batch=batch,reason='修复能源中心、安徒恩选图卡片和暴走安徒恩入口').get('count')!=len(batch):
        raise ValueError('incomplete')
    q.close()
    q.proc = q.open_pvf(args.output)
    for item in batch:
        p=item['path']
        if p.endswith('.xui'):
            if q.read(p,False).replace('\r','').strip()!=item['content'].replace('\r','').strip():
                raise ValueError(p)
        elif p in (WDM, FLEET, 'etc/sequential_dungeon_info.etc') and q.read(p)!=item['content']:
            raise ValueError(p)
        elif p in ROOMS.values() and '"[map tile]"' not in q.read(p):
            raise ValueError(p)
    q.close()
    print('verified',hashlib.sha256(args.output.read_bytes()).hexdigest())
