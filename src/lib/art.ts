// Deterministic colour and pattern choices derived from a game's name, used
// for generated backdrops and letter avatars when real art is missing.

export function hashString(s: string): number {
	let h = 0x811c9dc5;
	for (let i = 0; i < s.length; i++) {
		h ^= s.charCodeAt(i);
		h = Math.imul(h, 0x01000193);
	}
	return h >>> 0;
}

/** Small seeded PRNG returning floats in [0, 1). */
export function seeded(seed: number): () => number {
	let a = seed >>> 0;
	return () => {
		a = (a + 0x6d2b79f5) >>> 0;
		let t = a;
		t = Math.imul(t ^ (t >>> 15), t | 1);
		t ^= t + Math.imul(t ^ (t >>> 7), t | 61);
		return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
	};
}

export interface NamePalette {
	seed: number;
	hue: number;
	hue2: number;
}

export function paletteFor(name: string): NamePalette {
	const seed = hashString(name.trim().toLowerCase());
	const hue = seed % 360;
	const hue2 = (hue + 35 + ((seed >>> 9) % 85)) % 360;
	return { seed, hue, hue2 };
}

export function initialOf(name: string): string {
	const m = name.match(/[\p{L}\p{N}]/u);
	return m ? m[0].toUpperCase() : '?';
}
