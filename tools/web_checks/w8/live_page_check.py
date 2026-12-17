# SPDX-License-Identifier: GPL-3.0-or-later
"""Task W8 Part 4: the browser's live drive leaves out sound work (`--audio-live-page`,
docs/platform_differences.md). Given the FMOD call logs of one sound tape heard as the game and as the
live page (`rustyac.exe --sound-tape <tape> --audio-wav <wav> --audio-log <log> [--audio-live-page]`),
this checks that the live log is the game's log with only calls that change nothing left out:
  - questions (FMOD's `get` calls: an event's or the listener's 3D attributes, the occlusion ...);
  - a stop of an event that is stopped (never started, or stopped since its last start);
  - a volume an event already has (FMOD's starts at 1, 0x3f800000).
Every other line, answers included, must be the same and in the same order.
  python tools/web_checks/w8/live_page_check.py <game.log> <live.log>
"""
import sys


def check(game, live):
    """(lines left out by kind, None) or (counts so far, the first line that may not be left out)."""
    volume, playing = {}, set()
    left = {'question': 0, 'stop of a stopped event': 0, 'volume it has': 0}
    j = 0
    for i, line in enumerate(game):
        words = line.split(' ')
        call, handle = words[0], words[1] if len(words) > 1 else ''
        same = j < len(live) and live[j] == line
        if same:
            j += 1
        elif '_get_' in call:
            left['question'] += 1
        elif call == 'event_stop' and handle not in playing:
            left['stop of a stopped event'] += 1
        elif call == 'event_set_volume' and volume.get(handle, '3f800000') == words[2]:
            left['volume it has'] += 1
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
    assert check(game, live) == ({'question': 1, 'stop of a stopped event': 1, 'volume it has': 2}, None)
    assert check(game[:3] + ['event_stop h5 0 -> 0'], game[:3])[1] is not None  # a stop of a playing event
    assert check(game[:3] + ['event_set_volume h5 3f800000 -> 0'], game[:3])[1] is not None  # a new volume


if __name__ == '__main__':
    selftest()
    read = lambda p: open(p, encoding='utf-8', errors='replace').read().split('\n')
    game, live = read(sys.argv[1]), read(sys.argv[2])
    left, error = check(game, live)
    print(f'game {len(game)} lines, live {len(live)}; left out: ' + ', '.join(f'{v} {k}' for k, v in left.items()))
    print(f'DIFFERENT: {error}' if error else 'IDENTICAL apart from calls that change nothing')
    sys.exit(1 if error else 0)
