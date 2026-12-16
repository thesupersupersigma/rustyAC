# Speed ideas for later

One line each: where, why it is slow, the idea, a rough gain if measured, and **same bits** or **changes bits**.

- `crates/rustyac-web` + `rustyac-game/src/audio.rs` (`GameAudio::frame`), the page's sound: FMOD's HTML5 build mixes every car's sounds on the page's one thread, a car for every entry-list slot taken or not, 4.2 ms + 0.67 ms per car a frame (W8 Part 3: 20 traffic slots, 25 fps with sound, 46 without); idea: run FMOD in an AudioWorklet or a worker, or leave out the sounds of slots nobody is in; about 2x the frame rate with 20 traffic cars on a mid-range PC; **same bits** (the physics and picture are untouched; the sound would be the game's, mixed elsewhere).
