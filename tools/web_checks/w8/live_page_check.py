# SPDX-License-Identifier: GPL-3.0-or-later
"""Task W8 Part 4: the browser's live drive leaves out sound work (`--audio-live-page`,
docs/platform_differences.md). Given the FMOD call logs of one sound tape heard as the game and as the
live page (`rustyac.exe --sound-tape <tape> --audio-wav <wav> --audio-log <log> [--audio-live-page]`),
this checks that the live log is the game's log with only calls that change nothing left out:
  - questions (FMOD's `get` calls: an event's or the listener's 3D attributes, the occlusion ...);
  - a stop of an event that is stopped (never started, or stopped since its last start);
  - a volume an event already has (FMOD's starts at 1, 0x3f800000);
  - the 3D attributes of an event that is stopped (Part 6) and its parameters (Part 7): the newest attributes
    and the newest value of each parameter must then be set in the live log before the event's next start
    (`event_set_timeline_position`, `event_start` or `event_set_paused`).
Every other line, answers included, must be the same and in the same order. And every answer the game got
about an event's or the listener's 3D attributes must be what was last set (the live drive answers such
questions itself).
  python tools/web_checks/w8/live_page_check.py <game.log> <live.log> [<frames>]
<frames>: only the first that many frames of each log (FMOD 1.08's offline writer crashes near the end of
most such runs, docs/port/leftovers.md: the logs are then cut off in different frames).
"""
import sys


STARTS = ('event_set_timeline_position', 'event_start', 'event_set_paused')


def check(game, live):
    """(lines left out by kind, None) or (counts so far, the first line that may not be left out)."""
    volume, playing, held, last3d = {}, set(), {}, {}
    # held: handle -> what was left out while it is stopped ('3d' or a parameter's name -> the newest line)
    left = {'question': 0, 'stop of a stopped event': 0, 'volume it has': 0, '3D attributes of a stopped event': 0, 'parameter of a stopped event': 0}
    j = 0
    for i, line in enumerate(game):
        words = line.split(' ')
        call, handle = words[0], words[1] if len(words) > 1 else ''
        # the live drive sets the newest it held back, right before the event starts again
        if call in STARTS:
            back = held.get(handle, {})
            while j < len(live) and live[j] != line and live[j] in back.values():
                del back[next(k for k, v in back.items() if v == live[j])]
                j += 1
        same = j < len(live) and live[j] == line
        # what FMOD answers about 3D attributes is what it last took
        if call == 'event_set_3d_attributes' and line.endswith('-> 0'):
            last3d[handle] = words[2]
        elif call == 'studio_set_listener_attributes' and line.endswith('-> 0'):
            last3d['listener ' + words[2]] = words[3]
        elif call in ('event_get_3d_attributes', 'studio_get_listener_attributes') and ' -> 0 ' in line:
            key = handle if call[0] == 'e' else 'listener ' + words[2]
            if key in last3d and last3d[key] != words[-1]:
                return left, f'game line {i + 1}: FMOD answers {words[-1]}, not the {last3d[key]} last set: {line[:120]}'
        if same:
            j += 1
            if call == 'event_set_3d_attributes':
                held.get(handle, {}).pop('3d', None)
            elif call == 'event_set_parameter_value':
                held.get(handle, {}).pop(words[2], None)
            elif call == 'event_start' and held.get(handle):
                return left, f'game line {i + 1}: {handle} starts in the live log without what was held back ({list(held[handle].values())[0][:100]})'
        elif '_get_' in call:
            left['question'] += 1
        elif call == 'event_stop' and handle not in playing:
            left['stop of a stopped event'] += 1
        elif call == 'event_set_volume' and volume.get(handle, '3f800000') == words[2]:
            left['volume it has'] += 1
        elif call == 'event_set_3d_attributes' and handle not in playing:
            left['3D attributes of a stopped event'] += 1
            held.setdefault(handle, {})['3d'] = line
        elif call == 'event_set_parameter_value' and handle not in playing:
            left['parameter of a stopped event'] += 1
            held.setdefault(handle, {})[words[2]] = line
        else:
            return left, f'game line {i + 1} is left out but changes something: {line[:160]} (live line {j + 1}: {live[j][:160] if j < len(live) else "<end>"})'
        # FMOD's state after the game's call (the live drive's is the same: it left out only no-ops)
        if line.endswith('-> 0') or ' -> 0 ' in line:
            if call == 'event_set_volume':
                volume[handle] = words[2]
            elif call == 'event_start':
                playing.add(handle)
            elif call == 'event_stop':
                playing.discard(handle)
    if j != len(live):
        return left, f'the live log has {len(live) - j} more lines from line {j + 1}: {live[j][:160]}'
    return left, None


def selftest():
    game = ['# frame 0', 'event_start h5 -> 0', 'event_set_volume h5 3f000000 -> 0', 'event_stop h6 0 -> 0',
            'event_get_3d_attributes h5 -> 0 x', 'event_set_volume h5 3f000000 -> 0', 'event_set_volume h7 3f800000 -> 0']
    live = ['# frame 0', 'event_start h5 -> 0', 'event_set_volume h5 3f000000 -> 0']
    assert check(game, live) == ({'question': 1, 'stop of a stopped event': 1, 'volume it has': 2, '3D attributes of a stopped event': 0, 'parameter of a stopped event': 0}, None)
    assert check(game[:3] + ['event_stop h5 0 -> 0'], game[:3])[1] is not None  # a stop of a playing event
    assert check(game[:3] + ['event_set_volume h5 3f800000 -> 0'], game[:3])[1] is not None  # a new volume
    # 3D attributes held back while stopped: the newest come before the next start, or it is caught
    at = lambda h, w: f'event_set_3d_attributes {h} {w} -> 0'
    game = ['event_start h5 -> 0', at('h5', 'a'), 'event_stop h5 0 -> 0', at('h5', 'b'), at('h5', 'c'), 'event_get_3d_attributes h5 -> 0 c',
            'event_set_timeline_position h5 0 -> 0', 'event_start h5 -> 0', at('h5', 'd')]
    live = game[:3] + [at('h5', 'c')] + game[6:]
    assert check(game, live) == ({'question': 1, 'stop of a stopped event': 0, 'volume it has': 0, '3D attributes of a stopped event': 1, 'parameter of a stopped event': 0}, None)
    assert 'held back' in check(game, game[:3] + game[6:])[1]  # started where it was two sets ago
    assert check(game, game[:3] + [at('h5', 'b')] + game[6:])[1] is not None  # not the newest
    assert check(game[:1] + [at('h5', 'b')], game[:1])[1] is not None  # a playing event's attributes
    assert 'answers' in check(game[:5] + ['event_get_3d_attributes h5 -> 0 b'], game[:3])[1]
    # parameters held back while stopped: the newest of each, with the attributes, before the next start
    par = lambda h, n, w: f'event_set_parameter_value {h} {n} {w} -> 0'
    game = ['event_start h5 -> 0', 'event_stop h5 0 -> 0', par('h5', 'rpms', '1'), at('h5', 'b'), par('h5', 'gas', '2'), par('h5', 'rpms', '3'),
            'event_set_timeline_position h5 0 -> 0', 'event_start h5 -> 0', par('h5', 'rpms', '4')]
    live = game[:2] + [at('h5', 'b'), par('h5', 'rpms', '3'), par('h5', 'gas', '2')] + game[6:]
    # (the attributes and the last `rpms` stand where the game's do: only two parameter lines count as left out)
    assert check(game, live) == ({'question': 0, 'stop of a stopped event': 0, 'volume it has': 0, '3D attributes of a stopped event': 0, 'parameter of a stopped event': 2}, None)
    assert 'held back' in check(game, game[:2] + [at('h5', 'b'), par('h5', 'rpms', '3')] + game[6:])[1]  # a parameter never set
    assert check(game, game[:2] + [at('h5', 'b'), par('h5', 'rpms', '1'), par('h5', 'gas', '2')] + game[6:])[1] is not None  # not the newest
    assert check(game[:1] + [par('h5', 'rpms', '1')], game[:1])[1] is not None  # a playing event's parameter


if __name__ == '__main__':
    selftest()
    read = lambda p: open(p, encoding='utf-8', errors='replace').read().split('\n')
    game, live = read(sys.argv[1]), read(sys.argv[2])
    if len(sys.argv) > 3:
        def cut(lines):
            marks = [i for i, line in enumerate(lines) if line.startswith('# frame')]
            assert len(marks) > int(sys.argv[3]), f'a log holds only {len(marks)} frames'
            return lines[:marks[int(sys.argv[3])]]
        game, live = cut(game), cut(live)
        print(f'the first {sys.argv[3]} frames of each log')
    left, error = check(game, live)
    print(f'game {len(game)} lines, live {len(live)}; left out: ' + ', '.join(f'{v} {k}' for k, v in left.items()))
    print(f'DIFFERENT: {error}' if error else 'IDENTICAL apart from calls that change nothing')
    sys.exit(1 if error else 0)
