#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Traffic lanes for the traffic server (Task W8 Part 5, docs/port/traffic_web.md), made from a
layout's Kunos AI line. A Kunos line is one lane, one way, on the racing line; its points also
carry the room to the track's left and right edge. From those this makes the road's centre line
and lanes side by side, each a file the server reads as one more lane.

  python tools/traffic/make_lanes.py <fast_lane.ai> <out folder> --lanes N [--two-way] [--drive-left]
                                     [--lane-width 3.0] [--margin 0.5]
  python tools/traffic/make_lanes.py --widths <content/tracks> [track[/layout] ...]   # the width table
  python tools/traffic/make_lanes.py --test                                           # its own check

--lanes N: lanes each way. One-way: N lanes in the line's direction, centred on the road. --two-way:
N more against it, on the left of the centre (on the right with --drive-left).
The out folder is the layout's `ai/` folder IN THE SERVER'S PACK and must hold no other fast_lane*.ai:
the server takes every such file as a lane (Kunos' racing line would cross ours). The output is made
from Kunos' file: never commit it, never put it in the web pack.
Server settings to match (extra_cfg.yml, AiParams): LaneWidthMeters = --lane-width, TwoWayTraffic.

"The room to the edge" is where the surface stops being valid track: on a layout whose shoulders
count as track (Black Cat County's OFF) the road is narrower than the file says. Check the lanes with
`track_info <track> <layout> --points <out folder>/lanes.csv` (the surface under every point).
"""
import argparse, glob, json, os, struct, sys
import numpy as np

SPACE = 1.5  # roughly a Kunos line's metres a point (the windows below are in points)


def read_line(path):
    """A Kunos line (version 7): positions, radius, room left and right, camber, the road's normal."""
    f = open(path, 'rb').read()
    ver, n = struct.unpack_from('<2i', f, 0)
    if ver != 7:
        raise ValueError(f'{path}: version {ver}, not a Kunos line (7)')
    p = np.frombuffer(f, '<f4', n * 5, 16).reshape(n, 5)[:, :3].astype(float)
    at = 16 + 20 * n
    (extra,) = struct.unpack_from('<i', f, at)
    if extra != n:
        raise ValueError(f'{path}: {extra} extra points for {n} points')
    e = np.frombuffer(f, '<f4', n * 18, at + 4).reshape(n, 18).astype(float)
    if not e[0, 5] + e[0, 6]:
        e[0, 5:7] = e[1, 5:7]  # the game measures no room at the first point of a line that is not a loop
    return {'p': p, 'radius': e[:, 4], 'left': e[:, 5], 'right': e[:, 6], 'camber': e[:, 7] * e[:, 8], 'normal': e[:, 9:12]}


def closed(p):
    return np.linalg.norm(p[0] - p[-1]) < 50  # the server's own rule for a loop


def window(a, k, loop, f):
    """f over each point's 2k+1 neighbours (wrapping on a loop, the end values repeated otherwise)."""
    pad = np.pad(a, [(k, k)] + [(0, 0)] * (a.ndim - 1), mode='wrap' if loop else 'edge')
    return f(np.lib.stride_tricks.sliding_window_view(pad, 2 * k + 1, axis=0), axis=-1)


def left_of(p, loop):
    """Unit vectors to the left of a line's direction, level. The game's AISpline::buildSides
    (0x1402a5630) walks to (-dz, 0, dx) for the right side, so left is (dz, 0, -dx)."""
    d = np.roll(p, -1, 0) - p
    if not loop:
        d[-1] = d[-2]
    d = window(d, 2, loop, np.mean)  # the direction over about 7 m
    left = np.stack([d[:, 2], np.zeros(len(d)), -d[:, 0]], 1)
    return left / np.linalg.norm(left, axis=1)[:, None]


def road(line):
    """The road's centre line and its width at each point. Where the track is over a metre wider
    than its 120 m running median (a pit exit or a run-off opens one side for 10 to 40 m) each
    side's own running median stands in, so the lanes do not swerve into the opening."""
    loop = closed(line['p'])
    l, r = line['left'], line['right']
    opening = l + r > window(l + r, 40, loop, np.median) + 1
    l, r = (np.where(opening, window(s, 40, loop, np.median), s) for s in (l, r))
    centre = line['p'] + left_of(line['p'], loop) * ((l - r) / 2)[:, None]
    centre = window(centre, 3, loop, np.mean)  # 10 m (more cuts tight corners): the sides' 5 cm steps, the ends of an opening
    return centre, l + r, loop


def radius(p, loop, k=6):
    """The radius of the circle through each point and its neighbours 9 m either side, 1 to 10000 m."""
    a, b = np.roll(p, k, 0), np.roll(p, -k, 0)
    if not loop:
        a[:k], b[-k:] = p[0], p[-1]
    ab, bc, ca = (np.linalg.norm(x, axis=1) for x in (p - a, b - p, a - b))
    area = np.linalg.norm(np.cross(p - a, b - p), axis=1) / 2
    with np.errstate(divide='ignore', invalid='ignore'):
        return np.clip(np.nan_to_num(ab * bc * ca / (4 * area), nan=10000, posinf=10000), 1, 10000)


def lanes(line, each_way, two_way, drive_left, lane_width):
    """The lanes as (name, points, radius, camber) and the road's width at each point."""
    centre, width, loop = road(line)
    left = left_of(centre, loop)
    count = each_way * (2 if two_way else 1)
    # offsets to the left of the centre, leftmost lane first; with two-way the half on the oncoming side is reversed
    offsets = [((count - 1) / 2 - i) * lane_width for i in range(count)]
    out = []
    for i, off in enumerate(offsets):
        against = two_way and ((i >= each_way) if drive_left else (i < each_way))
        q = centre + left * off
        move = q - line['p']  # level; the height follows the road's plane at the line's point
        q[:, 1] = line['p'][:, 1] - (line['normal'][:, 0] * move[:, 0] + line['normal'][:, 2] * move[:, 2]) / line['normal'][:, 1]
        camber = line['camber']
        if against:
            q, camber = q[::-1], -camber[::-1]
        out.append((f"fast_lane_{'r' if against else 'f'}{i + 1}.ai", q, radius(q, loop), camber))
    return out, width


def write(folder, made):
    os.makedirs(folder, exist_ok=True)
    for old in glob.glob(os.path.join(folder, 'fast_lane_[fr][0-9]*.ai')):
        os.remove(old)  # ours, from an earlier run
    others = glob.glob(os.path.join(folder, 'fast_lane*.ai*'))
    if others:
        sys.exit(f'{folder} holds {", ".join(map(os.path.basename, others))}: the server would take it as one more lane. Use a folder of its own.')
    for name, q, rad, camber in made:
        with open(os.path.join(folder, name), 'wb') as f:
            # the server's own compact lane format, version -1: x y z radius camber
            f.write(struct.pack('<2i', -1, len(q)) + np.column_stack([q, rad, camber]).astype('<f4').tobytes())
    with open(os.path.join(folder, 'lanes.csv'), 'w') as f:  # for track_info --points
        for name, q, _, _ in made:
            f.writelines(f'{name},{x:.3f},{y:.3f},{z:.3f}\n' for x, y, z in q)


def fits(width, lane_width, margin):
    """How many lanes fit in a width with the margin kept at both edges."""
    return max(0, int((width - 2 * margin) // lane_width))


def widths(tracks, names, lane_width, margin):
    """One markdown row a layout with a Kunos line."""
    found = sorted(glob.glob(os.path.join(tracks, '*', 'ai', 'fast_lane.ai')) + glob.glob(os.path.join(tracks, '*', '*', 'ai', 'fast_lane.ai')))
    print('| track / layout | length | narrowest | median | lanes one-way | lanes each way | loop | DLC |')
    print('|---|---|---|---|---|---|---|---|')
    for path in found:
        name = os.path.relpath(os.path.dirname(os.path.dirname(path)), tracks).replace(os.sep, '/')
        if names and name not in names and name.split('/')[0] not in names:
            continue
        try:
            line = read_line(path)
        except ValueError as e:
            print(f'| `{name}` | {str(e).split(": ")[-1]} | | | | | | |')
            continue
        _, width, loop = road(line)
        p = line['p']
        length = np.linalg.norm(np.diff(p, axis=0), axis=1).sum()
        ui = os.path.join(tracks, name.split('/')[0], 'ui', *name.split('/')[1:])
        dlc = 'yes' if glob.glob(os.path.join(tracks, name.split('/')[0], 'ui', '**', 'dlc_ui_track.json'), recursive=True) else 'no'
        try:
            title = json.load(open(os.path.join(ui, 'ui_track.json'), encoding='utf-8', errors='replace'), strict=False).get('name', '')
        except (OSError, ValueError):
            title = ''
        n = fits(width.min(), lane_width, margin)
        print(f'| `{name}` {title} | {length / 1000:.1f} km | {width.min():.1f} m | {np.median(width):.1f} m | {n} | {n // 2} | {"yes" if loop else "no"} | {dlc} |')


def test():
    """A 12 m road round a 200 m circle, the line swaying 3 m either side of its middle."""
    n = 840
    t = np.arange(n) * 2 * np.pi / n
    sway = 3 * np.sin(5 * t)  # the line's place to the left of the road's middle
    mid = np.stack([np.cos(t), 0 * t, np.sin(t)], 1)  # going round with +t, left is outwards: (dz, 0, -dx) of (-sin, 0, cos)
    p = mid * (200 + sway)[:, None]
    line = {'p': p, 'left': 6 - sway, 'right': 6 + sway, 'camber': np.full(n, 0.02), 'normal': np.tile([0.0, 1, 0], (n, 1)), 'radius': np.full(n, 200.0)}
    made, width = lanes(line, 2, True, False, 3.0)
    assert [m[0] for m in made] == ['fast_lane_r1.ai', 'fast_lane_r2.ai', 'fast_lane_f3.ai', 'fast_lane_f4.ai'], [m[0] for m in made]
    assert abs(width - 12).max() < 0.01
    for (name, q, rad, camber), want in zip(made, (204.5, 201.5, 198.5, 195.5)):
        r = np.hypot(q[:, 0], q[:, 2])
        assert abs(r - want).max() < 0.05, (name, abs(r - want).max())  # the lanes follow the road, not the line
        assert abs(rad - want).max() < 1, (name, rad.min(), rad.max())
        turn = np.cross(q, np.roll(q, -1, 0))[:, 1]  # -y of p x next: the way round
        assert (turn < 0).all() if 'f' in name[-6:] else (turn > 0).all(), name
        assert (camber == (0.02 if 'f' in name[-6:] else -0.02)).all()
    # the server's neighbour rule: a lane width to the side of a point, a point of the next lane within 2 m
    for (_, a, _, _), (_, b, _, _) in zip(made, made[1:]):
        side = a + left_of(a, True) * 3.0
        far = np.array([np.linalg.norm(b - s, axis=1).min() for s in side])
        back = a - left_of(a, True) * 3.0
        far = np.minimum(far, [np.linalg.norm(b - s, axis=1).min() for s in back])
        assert far.max() < 1.0, far.max()
    assert fits(13.0, 3.0, 0.5) == 4 and fits(6.9, 3.0, 0.5) == 1
    print('ok')


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument('line', nargs='?'), ap.add_argument('out', nargs='?'), ap.add_argument('names', nargs='*')
    ap.add_argument('--lanes', type=int, default=1), ap.add_argument('--two-way', action='store_true')
    ap.add_argument('--drive-left', action='store_true'), ap.add_argument('--lane-width', type=float, default=3.0)
    ap.add_argument('--margin', type=float, default=0.5), ap.add_argument('--widths'), ap.add_argument('--test', action='store_true')
    a = ap.parse_args()
    if a.test:
        return test()
    if a.widths:
        return widths(a.widths, [x for x in (a.line, a.out, *a.names) if x], a.lane_width, a.margin)
    if not a.line or not a.out or a.names:
        ap.error('<fast_lane.ai> <out folder>')
    if a.lane_width < 2.1:
        ap.error('the server refuses lanes narrower than 2.1 m')
    try:
        line = read_line(a.line)
    except ValueError as e:
        sys.exit(str(e))
    made, width = lanes(line, a.lanes, a.two_way, a.drive_left, a.lane_width)
    write(a.out, made)
    count = len(made)
    need = count * a.lane_width + 2 * a.margin
    length = np.linalg.norm(np.diff(made[0][1], axis=0), axis=1).sum()
    print(f'{count} lanes of {len(made[0][1])} points, {length:.0f} m, {length / (len(made[0][1]) - 1):.2f} m a point: {" ".join(m[0] for m in made)}')
    print(f'the track by the line: narrowest {width.min():.1f} m, median {np.median(width):.1f} m; the lanes and margins need {need:.1f} m')
    short = int((width < need).sum())
    if short:
        print(f'WARNING: narrower than that at {short} of {len(width)} points (the outer lanes leave the track there)')
    print(f'extra_cfg.yml: LaneWidthMeters: {a.lane_width:g}, TwoWayTraffic: {str(a.two_way).lower()}; LaneCountSpecificOverrides key: {count}')


if __name__ == '__main__':
    main()
