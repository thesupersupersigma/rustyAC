// Task W3: the render scale, changed mid-drive to 50 % (the graphics page's Render scale) when it is
// not that yet, then 3 s more. Task K1: the app bar's red arrow (scale_check.py) looked for in 20
// drawn frames: a GUI laid out at another size shows it in every second one, so a screenshot alone
// misses it half the time.
const canvas = document.getElementById('view');
const before = (await window.rustyac.graphics()).SCALE;
if (before !== '50') {
  await window.rustyac.graphics({ SCALE: '50' });
  await new Promise((resolve) => setTimeout(resolve, 3000));
}
const strip = document.createElement('canvas');
const g = strip.getContext('2d', { willReadFrequently: true });
const frames = [];
while (frames.length < 20) {
  await new Promise((resolve) => requestAnimationFrame(resolve));
  [strip.width, strip.height] = [canvas.width, 26];
  g.drawImage(canvas, 0, 0);
  const px = g.getImageData(0, 0, strip.width - 80, strip.height).data;
  let red = 0;
  for (let i = 0; i < px.length; i += 4) if (px[i] > 180 && px[i + 1] < 40 && px[i + 2] < 40) red += 1;
  frames.push(red);
}
return { before, after: (await window.rustyac.graphics()).SCALE, canvas: [canvas.width, canvas.height], frames: frames.length, bad: frames.filter((red) => red > 100).length };
