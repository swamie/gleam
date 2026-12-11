// Procedural stand-in artwork for the browser mock. Everything here is
// generated SVG; no real game art is used.

import { seeded } from './art';

function dataUrl(svg: string): string {
	return `data:image/svg+xml;charset=utf-8,${encodeURIComponent(svg)}`;
}

function ridge(rand: () => number, baseY: number, amp: number, w: number, h: number): string {
	const pts: string[] = [`0,${h}`];
	const steps = 14 + Math.floor(rand() * 10);
	for (let i = 0; i <= steps; i++) {
		const x = (i / steps) * w;
		const y = baseY - rand() * amp - Math.sin(i / 2.3 + rand()) * amp * 0.25;
		pts.push(`${x.toFixed(0)},${y.toFixed(0)}`);
	}
	pts.push(`${w},${h}`);
	return pts.join(' ');
}

/** A game title as a see-through 640x360 image, like a launcher's logo file. */
export function mockLogo(name: string): string {
	const words = name.toUpperCase().split(/\s+/);
	const lines: string[] = [];
	for (const word of words) {
		const last = lines[lines.length - 1];
		if (last !== undefined && (last + ' ' + word).length <= 14) lines[lines.length - 1] = `${last} ${word}`;
		else lines.push(word);
	}
	const shown = lines.slice(0, 3);
	const longest = Math.max(...shown.map((l) => l.length));
	const size = Math.min(96, Math.floor(760 / Math.max(longest, 6)), Math.floor(300 / shown.length));
	const top = 180 - ((shown.length - 1) * size) / 2;
	const text = shown
		.map((l, i) => `<text x="320" y="${(top + i * size).toFixed(0)}" dominant-baseline="central">${l.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</text>`)
		.join('');
	return dataUrl(
		`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 640 360" width="640" height="360"><g font-family="Segoe UI, Arial, sans-serif" font-weight="900" font-size="${size}" text-anchor="middle" fill="#fff" stroke="#16122b" stroke-width="5" paint-order="stroke" letter-spacing="2">${text}</g></svg>`
	);
}

/** A layered dusk landscape, 16:9. */
export function mockHero(seed: number): string {
	const rand = seeded(seed);
	const w = 1920;
	const h = 1080;
	const hue = Math.floor(rand() * 360);
	const sky1 = `hsl(${hue} 55% ${18 + rand() * 10}%)`;
	const sky2 = `hsl(${(hue + 40) % 360} 70% ${55 + rand() * 12}%)`;
	const sunX = 300 + rand() * 1300;
	const sunY = 260 + rand() * 260;
	const sunR = 70 + rand() * 110;
	let stars = '';
	for (let i = 0; i < 60; i++) {
		stars += `<circle cx="${(rand() * w).toFixed(0)}" cy="${(rand() * h * 0.45).toFixed(0)}" r="${(rand() * 1.8 + 0.4).toFixed(1)}" fill="#fff" opacity="${(rand() * 0.6 + 0.2).toFixed(2)}"/>`;
	}
	let layers = '';
	const n = 4;
	for (let i = 0; i < n; i++) {
		const t = i / (n - 1);
		const light = 42 - t * 34;
		const sat = 35 + t * 15;
		const lh = (hue + 200 + i * 12) % 360;
		layers += `<polygon points="${ridge(rand, 560 + i * 140, 260 - i * 40, w, h)}" fill="hsl(${lh} ${sat}% ${light}%)"/>`;
	}
	return dataUrl(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" preserveAspectRatio="xMidYMid slice">
<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${sky1}"/><stop offset="0.75" stop-color="${sky2}"/></linearGradient>
<radialGradient id="g"><stop offset="0" stop-color="#fff6dc" stop-opacity="0.9"/><stop offset="1" stop-color="#fff6dc" stop-opacity="0"/></radialGradient></defs>
<rect width="${w}" height="${h}" fill="url(#s)"/>${stars}
<circle cx="${sunX}" cy="${sunY}" r="${sunR * 3}" fill="url(#g)" opacity="0.5"/>
<circle cx="${sunX}" cy="${sunY}" r="${sunR}" fill="#fff1d0" opacity="0.92"/>${layers}</svg>`);
}

function esc(s: string): string {
	return s.replace(/[&<>"']/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' })[c] ?? c);
}

/** Splits a title into at most three lines of roughly `max` characters. */
function titleLines(name: string, max: number): string[] {
	const words = name.toUpperCase().split(/\s+/);
	const lines: string[] = [];
	let cur = '';
	for (const w of words) {
		if (cur && (cur + ' ' + w).length > max) {
			lines.push(cur);
			cur = w;
		} else cur = cur ? `${cur} ${w}` : w;
	}
	if (cur) lines.push(cur);
	return lines.slice(0, 3);
}

/** A portrait (2:3) poster: a landscape with the title set in bold. */
export function mockCover(seed: number, name: string): string {
	const rand = seeded(seed ^ 0x51ed270b);
	const w = 600;
	const h = 900;
	const hue = Math.floor(rand() * 360);
	const sky1 = `hsl(${hue} 50% ${14 + rand() * 10}%)`;
	const sky2 = `hsl(${(hue + 30) % 360} 65% ${48 + rand() * 14}%)`;
	const sunX = 120 + rand() * 360;
	const sunY = 250 + rand() * 200;
	const sunR = 50 + rand() * 70;
	let layers = '';
	for (let i = 0; i < 4; i++) {
		const t = i / 3;
		const lh = (hue + 200 + i * 14) % 360;
		layers += `<polygon points="${ridge(rand, 560 + i * 90, 170 - i * 25, w, h)}" fill="hsl(${lh} ${35 + t * 15}% ${40 - t * 32}%)"/>`;
	}
	const lines = titleLines(name, 13);
	const size = lines.some((l) => l.length > 10) ? 50 : 62;
	const text = lines
		.map(
			(l, i) =>
				`<text x="300" y="${110 + i * (size + 6)}" text-anchor="middle" font-family="Segoe UI, sans-serif" font-weight="800" font-size="${size}" letter-spacing="2" fill="#fff8ea">${esc(l)}</text>`
		)
		.join('');
	return dataUrl(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" preserveAspectRatio="xMidYMid slice">
<defs><linearGradient id="s" x1="0" y1="0" x2="0" y2="1"><stop offset="0" stop-color="${sky1}"/><stop offset="0.7" stop-color="${sky2}"/></linearGradient></defs>
<rect width="${w}" height="${h}" fill="url(#s)"/>
<circle cx="${sunX}" cy="${sunY}" r="${sunR}" fill="#fff1d0" opacity="0.9"/>${layers}
<rect width="${w}" height="${h * 0.32}" fill="#000" fill-opacity="0.18"/>${text}</svg>`);
}

/** A small round emblem. */
export function mockIcon(seed: number): string {
	const rand = seeded(seed ^ 0x9e3779b9);
	const hue = Math.floor(rand() * 360);
	const shape = Math.floor(rand() * 3);
	const fg = `hsl(${(hue + 160) % 360} 90% 80%)`;
	const glyph =
		shape === 0
			? `<polygon points="32,14 50,46 14,46" fill="${fg}"/>`
			: shape === 1
				? `<rect x="20" y="20" width="24" height="24" transform="rotate(45 32 32)" fill="${fg}"/>`
				: `<circle cx="32" cy="32" r="13" fill="none" stroke="${fg}" stroke-width="6"/>`;
	return dataUrl(`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 64">
<defs><linearGradient id="b" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="hsl(${hue} 60% 45%)"/><stop offset="1" stop-color="hsl(${(hue + 50) % 360} 65% 22%)"/></linearGradient></defs>
<rect width="64" height="64" fill="url(#b)"/>${glyph}</svg>`);
}
