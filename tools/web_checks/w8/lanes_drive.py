#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-or-later
"""Task W8 Part 5: what the traffic did during a drive on made lanes, from the desktop's session tape
(`rustyac.exe --join ... --net-tape <file>`) and the lanes of tools/traffic/make_lanes.py.

  python tools/web_checks/w8/lanes_drive.py <tape> <the server's ai folder> [points.csv]

Prints: how far the traffic cars' states are from their lane's centre line, each lane's cars, speed and
direction, lane changes, the nearest two traffic cars ever were to each other, and how many traffic cars
were within 100 m and 300 m of the player over the drive. With a third argument, also writes the states
as `slot,x,y,z` for `track_info <track> <layout> --points` (the surface under each).
The tape's clock is the physics step (333 a second). A state is 0x46 (one car) or a record of 0x48.
"""
import glob, os, struct, sys
import numpy as np


def tape(path):
    """(own, others): own as rows tick,x,y,z; others as rows tick,slot,x,y,z,vx,vy,vz,datagram."""
    f = open(path, 'rb').read()
    assert f[:8] == b'RYNTAPE1', 'not a rustyAC network tape'
    (count,) = struct.unpack_from('<I', f, 8)
    at, own, others = 12, [], []
    for n in range(count):
        tick, lane, size = struct.unpack_from('<QBI', f, at)
        d = f[at + 13:at + 13 + size]
        at += 13 + size
        if lane == 2 and d[:1] == b'\x46' and size >= 18:
            own.append((tick, *struct.unpack_from('<3f', d, 6)))
        elif lane == 3 and d[:1] == b'\x46':
            for o in range(1, size - 59, 60):  # slot, sequence, time, ping, position, rotation, velocity ...
                others.append((tick, d[o], *struct.unpack_from('<3f', d, o + 8), *struct.unpack_from('<3f', d, o + 32), n))
        elif lane == 3 and d[:1] == b'\x48' and size >= 8:
            for o in range(8, 8 + d[7] * 57, 57):
                others.append((tick, d[o], *struct.unpack_from('<3f', d, o + 8), *struct.unpack_from('<3f', d, o + 32), n))
    return np.array(own, float), np.array(others, float)


def lanes(folder):
    """[(name, points)] of a folder's lanes (the server's compact format, version -1)."""
    out = []
    for path in sorted(glob.glob(os.path.join(folder, 'fast_lane*.ai'))):
        f = open(path, 'rb').read()
        ver, n = struct.unpack_from('<2i', f, 0)
        assert ver == -1, f'{path}: version {ver}, not a made lane'
        out.append((os.path.basename(path), np.frombuffer(f, '<f4', n * 5, 8).reshape(n, 5)[:, :3].astype(float)))
    return out


def nearest(points, lane_points):
    """For each point: its lane (index), the level distance to that lane's centre line, and the
    direction of the lane's segment there. Only the segments starting within 40 m are looked at."""
    a = np.concatenate([p for _, p in lane_points])[:, [0, 2]]
    ab = np.concatenate([np.roll(p, -1, 0) for _, p in lane_points])[:, [0, 2]] - a  # each point to its next (the lanes are loops)
    which = np.concatenate([np.full(len(p), i) for i, (_, p) in enumerate(lane_points)])
    cells = {}
    for i, key in enumerate(map(tuple, np.floor(a / 40).astype(int))):
        cells.setdefault(key, []).append(i)
    around = {}
    lane, dist, way = np.full(len(points), -1), np.full(len(points), 1e9), np.zeros((len(points), 2))
    for n, q in enumerate(points[:, [0, 2]]):
        key = (int(q[0] // 40), int(q[1] // 40))
        if key not in around:
            around[key] = np.array([i for dx in (-1, 0, 1) for dz in (-1, 0, 1) for i in cells.get((key[0] + dx, key[1] + dz), [])], int)
        c = around[key]
        if len(c):
            t = np.clip(((q - a[c]) * ab[c]).sum(1) / np.maximum((ab[c] * ab[c]).sum(1), 1e-9), 0, 1)
            dd = np.linalg.norm(q - (a[c] + ab[c] * t[:, None]), axis=1)
            i = dd.argmin()
            lane[n], dist[n], way[n] = which[c[i]], dd[i], ab[c[i]]
    return lane, dist, way


def main():
    own, others = tape(sys.argv[1])
    made = lanes(sys.argv[2])
    secs = (own[-1, 0] - own[0, 0]) / 333
    print(f'{len(own)} states of the player over {secs:.0f} s, {len(others)} states of {len(set(others[:, 1]))} other cars')
    lane, dist, way = nearest(others[:, 2:5], made)
    speed = np.linalg.norm(others[:, 5:8], axis=1) * 3.6
    moving = speed > 5
    along = (others[:, [5, 7]] * way).sum(1)
    print(f'from the lane\'s centre line: half within {np.median(dist):.2f} m, 99 % within {np.percentile(dist, 99):.2f} m, largest {dist.max():.2f} m; '
          f'{(dist > 1.0).sum()} states over 1 m ({(dist > 1.0).mean() * 100:.2f} %)')
    for i, (name, _) in enumerate(made):
        m = lane == i
        if m.any():
            print(f'  {name}: {m.sum()} states of {len(set(others[m, 1]))} cars, {np.median(speed[m & moving]) if (m & moving).any() else 0:.0f} km/h (median, moving), '
                  f'{(along[m & moving] < 0).sum()} states against the lane\'s direction, {(~moving & m).sum()} standing')
    # a respawn: a car's state farther from its last one than it could drive (twice its speed for the time between, and 1 m);
    # a lane change: in another lane than at its last state without a respawn
    changes = respawns = 0
    for slot in set(others[:, 1]):
        m = np.flatnonzero(others[:, 1] == slot)
        step = np.linalg.norm(np.diff(others[m, 2:5], axis=0), axis=1)
        jump = step > np.maximum(speed[m][:-1], speed[m][1:]) / 3.6 * 2 * np.diff(others[m, 0]) / 333 + 1
        respawns += jump.sum()
        changes += ((np.diff(lane[m]) != 0) & ~jump).sum()
    print(f'lane changes (a car in another lane than at its last state, no respawn between): {changes}; respawns: {respawns}')
    # two traffic cars at the same moment (one datagram): the nearest any two ever were, level
    closest, pairs_near = 1e9, 0
    order = np.argsort(others[:, 8], kind='stable')
    for group in np.split(order, np.flatnonzero(np.diff(others[order, 8])) + 1):
        if len(group) > 1:
            p = others[group][:, [2, 4]]
            dd = np.linalg.norm(p[:, None] - p[None], axis=-1)[np.triu_indices(len(p), 1)]
            closest, pairs_near = min(closest, dd.min()), pairs_near + (dd < 2.5).sum()
    print(f'two traffic cars in one datagram: never nearer than {closest:.2f} m (centre to centre, level); pairs under 2.5 m: {pairs_near}')
    # the traffic round the player: each car's last state, if under 1.5 s old, at each of the player's states
    last, at, near100, near300 = {}, 0, [], []
    for tick, x, y, z in own:
        while at < len(others) and others[at, 0] <= tick:
            last[others[at, 1]] = others[at]
            at += 1
        d = [np.hypot(o[2] - x, o[4] - z) for o in last.values() if tick - o[0] < 500]
        near100.append(sum(v < 100 for v in d)), near300.append(sum(v < 300 for v in d))
    skip = len(own) // 10  # the first tenth: the server fills the road
    for name, n in (('100 m', near100[skip:]), ('300 m', near300[skip:])):
        print(f'traffic cars within {name} of the player (after the first tenth of the drive): mean {np.mean(n):.1f}, least {min(n)}, most {max(n)}')
    if len(sys.argv) > 3:
        with open(sys.argv[3], 'w') as f:
            f.writelines(f'slot {int(o[1])},{o[2]:.3f},{o[3]:.3f},{o[4]:.3f}\n' for o in others[::5])


if __name__ == '__main__':
    main()
