// Display formatting for playtime, dates and paths.

/** "1,931 h", "3 h 7 m", "12 m", "Not played". */
export function formatPlaytime(secs: number): string {
	if (!secs || secs <= 0) return 'Not played';
	const totalMin = Math.floor(secs / 60);
	if (totalMin < 1) return '< 1 m';
	const h = Math.floor(totalMin / 60);
	const m = totalMin % 60;
	if (h === 0) return `${m} m`;
	if (h >= 100) return `${Math.round(secs / 3600).toLocaleString()} h`;
	return m ? `${h} h ${m} m` : `${h} h`;
}

function startOfDay(d: Date): number {
	return new Date(d.getFullYear(), d.getMonth(), d.getDate()).getTime();
}

export function formatDate(unixSecs: number, now = Date.now()): string {
	const d = new Date(unixSecs * 1000);
	const sameYear = d.getFullYear() === new Date(now).getFullYear();
	return d.toLocaleDateString(undefined, {
		day: 'numeric',
		month: 'short',
		year: sameYear ? undefined : 'numeric'
	});
}

export function formatLastPlayed(unixSecs: number | null, now = Date.now()): string {
	if (unixSecs == null) return 'Never';
	const days = Math.round((startOfDay(new Date(now)) - startOfDay(new Date(unixSecs * 1000))) / 86_400_000);
	if (days <= 0) return 'Today';
	if (days === 1) return 'Yesterday';
	if (days < 7) return `${days} days ago`;
	return formatDate(unixSecs, now);
}

/** "Last played yesterday", "Last played 20 Oct 2023", "Never played". */
export function lastPlayedPhrase(unixSecs: number | null, now = Date.now()): string {
	if (unixSecs == null) return 'Never played';
	const s = formatLastPlayed(unixSecs, now);
	const lower = s === 'Today' || s === 'Yesterday' || s.endsWith('days ago') ? s.toLowerCase() : s;
	return `Last played ${lower}`;
}

export function fileName(path: string): string {
	const parts = path.split(/[\\/]/).filter(Boolean);
	return parts[parts.length - 1] ?? path;
}

export function plural(n: number, one: string, many = `${one}s`): string {
	return `${n} ${n === 1 ? one : many}`;
}

/** Rejections from the backend are plain strings; normalise anything else. */
export function errorText(e: unknown): string {
	if (typeof e === 'string') return e;
	if (e instanceof Error) return e.message;
	try {
		return JSON.stringify(e);
	} catch {
		return 'Something went wrong';
	}
}
