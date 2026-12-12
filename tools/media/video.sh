#!/usr/bin/env bash
# SPDX-License-Identifier: GPL-3.0-or-later
#
# A session drawn into a video file, not in real time: rustyac.exe --video draws every frame off
# screen with AC's renderer (1/60 s of the game a frame, however long it takes), --audio-wav writes
# the same frames' sound through FMOD's non-real-time writer, and ffmpeg joins them into an H.264
# (yuv420p) + AAC MP4.
#
#   tools/media/video.sh <out.mp4> [--fps <n>] [--crf <n>] [--max-mb <n>] -- <rustyac options>
#
# rustyac options start from --width 1920 --height 1080 --graphics max --no-esc-start --no-shm
# --no-steam (--graphics max left out when they give --video-ini); anything given after -- comes
# later and wins. A session is what rustyac.exe drives
# anyway: an AI race (--ai-cars 9 --ai-drive), an AC replay (--replay x.acreplay), an input tape
# (--replay x.ryin). --duration <s> ends the video (seconds of the session); --at <s> starts the file
# later, the frames before drawn but not written (the picture and the apps settle). The view: --camera <name>, and a timed
# list with --focus-script (chase@0,cockpit@6,track@12,next@15).
#   --fps <n>      another frame rate for the file (frames are dropped from the 60 drawn)
#   --crf <n>      re-encode the picture with x264 slow at this quality (lower is better: 18 is about
#                  12 to 16 Mbit/s for a race at 1080p60, 14 about twice that)
#   --max-mb <n>   re-encode the picture to fit in about n MB (two-pass bitrate)
# The file is BT.709 (converted and tagged so) and starts playing before it has loaded (+faststart).
# The parts (the picture alone, the WAV, the game's log) stay in <out>.parts/.
set -euo pipefail

out=${1:?usage: tools/media/video.sh <out.mp4> [--fps n] [--crf n] [--max-mb n] -- <rustyac options>}
shift
fps=60
max_mb=
crf=16
recode=
while [ $# -gt 0 ] && [ "$1" != "--" ]; do
    case $1 in
        --fps) fps=$2; shift 2 ;;
        --max-mb) max_mb=$2; shift 2 ;;
        --crf) crf=$2; recode=1; shift 2 ;;
        *) echo "unknown option $1 (rustyac's options go after --)" >&2; exit 2 ;;
    esac
done
[ "${1:-}" = "--" ] && shift
command -v ffmpeg >/dev/null || { echo "ffmpeg is not on the PATH: scoop install ffmpeg" >&2; exit 3; }

here=$(cd "$(dirname "$0")/../.." && pwd)
exe=${RUSTYAC_EXE:-$here/target/release/rustyac.exe}
parts="$out.parts"
mkdir -p "$parts"
rm -f "$parts/picture.mp4" "$parts/sound.wav"
started=$(date +%s)
# --graphics max unless the run brings its own video.ini (a preset wins over --video-ini)
graphics=(--graphics max)
case " $* " in *" --video-ini "*) graphics=() ;; esac
"$exe" --width 1920 --height 1080 "${graphics[@]}" --no-esc-start --no-shm --no-steam "$@" \
    --video "$parts/picture.mp4" --audio-wav "$parts/sound.wav" > "$parts/game.log" 2>&1 && code=0 || code=$?
frames=$(sed -n 's/^video: \([0-9]*\) frames.*/\1/p' "$parts/game.log")
start=$(sed -n 's/^video sound: WAV bytes \([0-9]*\) to.*/\1/p' "$parts/game.log")
[ -n "$frames" ] && [ -n "$start" ] || { tail -20 "$parts/game.log" >&2; echo "no video lines in $parts/game.log (exit $code)" >&2; exit 1; }
# the two lines come once every frame and the WAV's bytes are on disk; FMOD 1.08.12 can still crash
# in its release after them (Task B5, docs/port/leftovers.md), and ffmpeg reads a WAV without its header
[ "$code" = 0 ] || { tail -5 "$parts/game.log" >&2; echo "WARNING: rustyac.exe exited with $code after the video lines; joining the file anyway" >&2; }
# the WAV's size moves in 4096-byte writes: its first frame's block is known to one block (1/60 s)
# shortcut: the sound may start up to 1/60 s early, upgrade with FMOD's DSP clock if that is ever seen
block=$(( (start - 44 + 3199) / 3200 ))
seconds=$(awk -v f="$frames" 'BEGIN { printf "%.6f", f / 60 }')
offset=$(awk -v b="$block" 'BEGIN { printf "%.6f", b / 60 }')
video=(-c:v copy)
if [ "$fps" != 60 ] || [ -n "$max_mb" ] || [ -n "$recode" ]; then
    video=(-c:v libx264 -preset slow -pix_fmt yuv420p -r "$fps" -vf setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv)
    if [ -n "$max_mb" ]; then
        # whole file about max_mb MB: 192 kbit/s of sound, the rest for the picture, 4 % spare
        kbit=$(awk -v mb="$max_mb" -v s="$seconds" 'BEGIN { printf "%d", mb * 8388.608 * 0.96 / s - 192 }')
        ffmpeg -loglevel error -y -i "$parts/picture.mp4" "${video[@]}" -b:v "${kbit}k" -pass 1 -passlogfile "$parts/pass" -an -f mp4 NUL
        video+=(-b:v "${kbit}k" -pass 2 -passlogfile "$parts/pass")
    else
        video+=(-crf "$crf")
    fi
fi
ffmpeg -loglevel error -y -i "$parts/picture.mp4" -ss "$offset" -t "$seconds" -i "$parts/sound.wav" \
    -map 0:v -map 1:a "${video[@]}" -c:a aac -b:a 192k -movflags +faststart "$out"
echo "$out: $frames frames ($seconds s), sound from WAV block $block, $(( $(stat -c %s "$out") / 1024 )) KB, made in $(( $(date +%s) - started )) s"
