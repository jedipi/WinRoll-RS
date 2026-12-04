const assert = require('node:assert/strict');
const fs = require('node:fs');
const path = require('node:path');

const css = fs.readFileSync(`${__dirname}/styles.css`, 'utf8');
const pages = [['index.html', 'en', 'README.md'], ['index-HANT.html', 'zh-Hant', 'README-HANT.md'], ['index-HANS.html', 'zh-Hans', 'README-HANS.md']];
const timings = fs.readFileSync(`${__dirname}/assets/winroll-promo.vtt`, 'utf8').match(/^.* --> .*$/gm);
for (const [file, language, guide] of pages) {
  const html = fs.readFileSync(path.join(__dirname, file), 'utf8');
  assert(html.includes(`<html lang="${language}">`), `Wrong page language: ${file}`);
  assert(html.includes(`/blob/main/${guide}`), `Wrong usage guide: ${file}`);
  const switcher = html.match(/<nav class="languages"[^>]*>(.*?)<\/nav>/s)?.[1];
  assert(switcher, `Missing language navigation: ${file}`);
  assert.equal([...switcher.matchAll(/aria-current="page"/g)].length, 1, 'One current language required');
  for (const [target, locale] of pages) {
    assert(switcher.includes(`href="${target}" lang="${locale}" hreflang="${locale}"${locale === language ? ' aria-current="page"' : ''}`), `Missing language link: ${file} → ${locale}`);
  }
  const tracks = [...html.matchAll(/<track\b[^>]*>/g)].map(match => match[0]);
  assert.equal(tracks.length, pages.length, 'All caption languages required');
  const defaults = tracks.filter(track => /\bdefault\b/.test(track));
  assert.equal(defaults.length, 1, 'One default caption track required');
  assert(defaults[0].includes(`srclang="${language}"`), `Wrong default captions: ${file}`);
  for (const [, src] of html.matchAll(/<track\b[^>]*src="([^"]+)"/g)) {
    const captions = fs.readFileSync(path.join(__dirname, src), 'utf8');
    assert(captions.startsWith('WEBVTT\n') || captions.startsWith('WEBVTT\r\n'), `Invalid captions: ${src}`);
    assert.deepEqual(captions.match(/^.* --> .*$/gm), timings, `Caption timing mismatch: ${src}`);
  }
  const ids = [...html.matchAll(/\bid="([^"]+)"/g)].map(match => match[1]);
  assert.equal(new Set(ids).size, ids.length, 'HTML IDs must be unique');
  for (const [, id] of html.matchAll(/href="#([^"]+)"/g)) {
    assert(ids.includes(id), `Missing anchor: ${id}`);
  }

  for (const [, src] of html.matchAll(/<(?:img|source|track)\b[^>]*src="([^"]+)"/g)) {
    assert(fs.existsSync(path.join(__dirname, src)), `Missing media: ${src}`);
  }
  for (const [, poster] of html.matchAll(/\bposter="([^"]+)"/g)) {
    assert(fs.existsSync(path.join(__dirname, poster)), `Missing poster: ${poster}`);
  }
  for (const [, href] of html.matchAll(/<link\b[^>]*href="([^"]+)"/g)) {
    assert(fs.existsSync(path.join(__dirname, href)), `Missing linked asset: ${href}`);
  }
  for (const [, refs] of html.matchAll(/aria-labelledby="([^"]+)"/g)) {
    for (const id of refs.split(' ')) assert(ids.includes(id), `Missing accessible label: ${id}`);
  }
  for (const [, href] of html.matchAll(/<a\b[^>]*href="([^"]+)"/g)) {
    if (!href.startsWith('#') && !href.startsWith('https://')) {
      assert(fs.existsSync(path.join(__dirname, href)), `Missing local link: ${href}`);
    }
  }
}
for (const [, asset] of css.matchAll(/url\("([^"]+)"\)/g)) {
  assert(fs.existsSync(path.join(__dirname, asset)), `Missing CSS asset: ${asset}`);
}
console.log('Passed: all three languages, language links, usage guides, caption defaults/timing, unique IDs, accessible labels, and local assets.');
